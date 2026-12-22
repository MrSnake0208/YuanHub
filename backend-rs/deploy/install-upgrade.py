#!/usr/bin/python3 -I
"""One-time migration from the offline cutover units. Never starts or stops a backend."""
import grp
import hashlib
import os
from pathlib import Path
import re
import runpy
import shlex
import stat
import subprocess
import sys
from types import SimpleNamespace
from urllib.parse import urlsplit

SRC = Path(__file__).resolve().parent
u = SimpleNamespace(**runpy.run_path(str(SRC / "upgrade.py")))
require, run, write = u.require, u.run, u.write
ETC = Path("/etc/systemd/system")
RUN = Path("/run/systemd/system")
BLUE, GREEN = map(u.unit, u.GUARD.SLOTS)
BACKUP = u.HOME / "backup.json"
BOOT = "yuanhub-upgrade-boot.service"
DEPENDENCIES = ETC / "yuanhub-rust@.service.d/40-dependencies.conf"
FILES = {
    ETC / BOOT: BOOT,
    DEPENDENCIES: None,
    ETC / "yuanhub-rust@.service.d/50-selected.conf": "rust-selected.conf",
    ETC / "yuanhub-backend@.service.d/50-selected.conf": "kotlin-selected.conf",
    Path("/etc/nginx/conf.d/yuanhub-maintenance.conf"): "upgrade-maintenance.conf",
    u.LIB / "upgrade.py": "upgrade.py",
    u.LIB / "feature-guard.py": "feature-guard.py",
}


def trusted(path):
    require(path.resolve() == path and path.is_file() and path.stat().st_uid == 0
            and not path.stat().st_mode & 0o022 and path.stat().st_nlink == 1, "安装文件权限或路径异常")
    return dict(data=path.read_bytes().decode(), mode=stat.S_IMODE(path.stat().st_mode), gid=path.stat().st_gid)


def dependencies(root, lines):
    require(len(lines) == 4 and lines[0] == "[Unit]", "旧槽依赖段不符")
    result = {}
    for key, line in zip(("After", "Wants", "RequiresMountsFor"), lines[1:]):
        name, _, value = line.partition("=")
        items = value.split()
        require(name == key and len(items) == len(set(items)) == 2, "旧槽依赖项不符")
        result[key] = items
    require(set(result["After"]) == set(result["Wants"]) and
            all(len(name) <= 255 and re.fullmatch(r"[A-Za-z0-9:_.-]+(?:@[A-Za-z0-9:_.-]+)?\.service", name)
                for name in result["After"]), "旧槽服务名不符")
    mounts = result["RequiresMountsFor"]
    require(str(root) in mounts and all(re.fullmatch(r"/[a-zA-Z0-9_./-]+", path)
            and Path(path).is_dir() and str(Path(path).resolve()) == path for path in mounts), "旧槽挂载目录不符")
    return result


def legacy(app, old):
    files = {}
    deps = {}
    for kind in ("rust", "backend"):
        path = ETC / f"yuanhub-{kind}@.service.d/10-offline-freeze.conf"
        files[path] = trusted(path)
        lines = directives(files[path])
        require(len(lines) == 2 and lines[0] == "[Unit]" and
                re.fullmatch(r"ConditionPathExists=/[a-zA-Z0-9_./-]+", lines[1])
                and not os.path.lexists(lines[1].split("=", 1)[1]), "冻结条件不符")
    for base, slot in ((ETC, "blue"), (RUN, "blue"), (RUN, "green")):
        folder = base / (u.unit(slot) + ".d")
        entries = list(folder.glob("80-*.conf"))
        require(len(entries) == 1, "缺少或重复的槽位限制")
        path = entries[0]
        files[path] = trusted(path)
        lines = directives(files[path])
        if len(lines) > 2:
            if base == ETC:
                deps = dependencies(app.root, lines[:4])
                lines = lines[4:]
            require(lines[:3] == ["[Unit]", "ConditionPathExists=", f"ConditionPathExists={app.selected}"],
                    "旧槽选中条件不符")
            lines = lines[3:]
        require(len(lines) == 2 and lines[0] == "[Service]" and lines[1].startswith("ExecCondition="),
                "旧槽规则不符")
        cmd = shlex.split(lines[1].split("=", 1)[1])
        require(len(cmd) == 4 and cmd[0] == "/usr/bin/grep" and cmd[1] in ("-qx", "-Fxq", "-Fqx", "-qFx")
                and cmd[2].replace("%i", slot) == u.selection(slot, old["manifest"])
                and cmd[3] in ("state/rust-selected", str(app.selected)), "旧槽摘要条件不符")
    candidate = RUN / (GREEN + ".d/90-yuanhub-candidate.conf")
    files[candidate] = trusted(candidate)
    require(directives(files[candidate]) == ["[Service]", "Restart=no"], "候选重启限制不符")
    require(dropins() == set(files), "发现未识别的 systemd 规则")
    return files, deps


def directives(file):
    return [line.strip() for line in file["data"].splitlines() if line.strip() and not line.lstrip().startswith(("#", ";"))]


def dropins():
    return {path for base in (ETC, RUN) for kind in ("backend", "rust") for slot in ("", "blue", "green")
            for path in (base / f"yuanhub-{kind}@{slot}.service.d").glob("*.conf")}


def check(app):
    require(app.root.is_absolute() and app.root.resolve() == app.root and re.fullmatch("/[A-Za-z0-9_./-]+", str(app.root))
            and app.user.pw_uid != app.deploy.pw_uid and min(app.user.pw_uid, app.deploy.pw_uid) > 0,
            "部署路径或账号不符")
    url = urlsplit(app.url)
    require(url.scheme == "https" and url.hostname and not (url.username or url.password or url.query or url.fragment)
            and u.GUARD.loopback() == "127.0.0.1", "须指定受信 HTTPS 入口和本地回环地址")
    for name in (".", "shared", "shared/bin", "state", "history", "rust-releases", "rust-slots", "nginx"):
        path = app.root / name
        require(path.resolve() == path and path.is_dir() and not path.stat().st_mode & 0o022
                and path.stat().st_uid in (0, app.deploy.pw_uid)
                and subprocess.run(["test", "-w", path], user=app.user.pw_uid, group=app.user.pw_gid,
                                   extra_groups=os.getgrouplist(app.user.pw_name, app.user.pw_gid)).returncode == 1,
                "运行账号或目录权限异常")
    require(app.root.stat().st_uid == app.deploy.pw_uid and
            all(stat.S_IMODE((app.root / d).stat().st_mode) == 0o2750
                and (app.root / d).stat().st_gid == app.user.pw_gid
                for d in (".", "state", "history", "rust-releases", "rust-slots")), "部署目录属主或模式不符")
    app.lock()
    u.exclusive(BLUE)
    pid = u.running(BLUE)
    old = app.current()
    require(old["slot"] == "blue" and (app.root / "state/active-slot").read_text().strip() == "blue"
            and u.process(BLUE)["Restart"] == "on-failure" and u.process(GREEN)["ActiveState"] == "inactive"
            and run("systemctl", "is-enabled", BLUE) == "enabled", "服务状态不符")
    link = app.root / "shared/features.env"
    require(Path(os.path.normpath(link.parent / os.readlink(link))) == app.managed / "features.env",
            "配置未通过受管指针引用")
    for slot in u.GUARD.SLOTS:
        env = app.slots / (slot + ".env")
        features = app.slots / (slot + ".features.env")
        require(all(p.resolve() == p and stat.S_IMODE(p.stat().st_mode) == 0o440
                    for p in (app.selected, env, features)), "槽位文件权限异常")
        require(u.GUARD.read_env(env, "slot") == u.GUARD.slot_env(app.root, slot,
                u.read(app.releases / old["version"] / "build-manifest.json"), old["manifest"])
                and u.GUARD.read_env(features, "features") == u.GUARD.approved(app.root)[0], "槽位内容异常")
        for kind in ("backend", "rust"):
            service = f"yuanhub-{kind}@{slot}.service"
            s = u.show(service, "User Group WorkingDirectory FragmentPath")
            require(s["User"] == app.user.pw_name and s["Group"] == grp.getgrgid(app.user.pw_gid).gr_name
                    and s["WorkingDirectory"] == str(app.root)
                    and s["FragmentPath"] == str(ETC / f"yuanhub-{kind}@.service"), "服务模板不符")
    template = trusted(ETC / "yuanhub-rust@.service")["data"]
    expected = (SRC / "yuanhub-backend@.service").read_text()
    for k, v in dict(RUN_USER=app.user.pw_name, RUN_GROUP=grp.getgrgid(app.user.pw_gid).gr_name,
                     BACKEND_PATH=str(app.root), PYTHON_EXECUTABLE="/usr/bin/python3", ENV_EXECUTABLE="/usr/bin/env").items():
        expected = expected.replace("__" + k + "__", v)
    require(directives(dict(data=template)) == directives(dict(data=expected)), "Rust 模板不符")
    run("nginx", "-t", "-q")
    app.verify(old)
    app.verify(old, True)
    return old, pid


def restore(backup):
    run("systemctl", "disable", GREEN, BOOT)
    for name, file in backup["original"].items():
        path = Path(name)
        path.parent.mkdir(exist_ok=True)
        write(path, file["data"], file["mode"])
        os.chown(path, 0, file["gid"])
    for path in FILES:
        if str(path) in backup["installed"]:
            path.unlink(missing_ok=True)
    require(all(Path(name).read_bytes() == file["data"].encode() for name, file in backup["original"].items())
            and not os.path.lexists(DEPENDENCIES), "旧文件还原不完整")
    run("systemctl", "daemon-reload")
    run("nginx", "-t", "-q")
    run("systemctl", "reload", "nginx")
    u.LIB.rmdir()
    u.HOME.rename(u.HOME.with_name("yuanhub-upgrade.restored-" + os.urandom(6).hex()))


def main(action):
    require(os.getuid() == 0 and action in ("install", "restore"), "使用 root 执行 install 或 restore")
    guard = "shared/bin/rust-feature-guard.py"
    settings = u.HOME / "settings.json"
    if action == "restore":
        app = u.Upgrade(u.read(settings))
        backup = u.read(BACKUP)
        old, pid = check(app)
        expected = {p for p in FILES if p.is_relative_to(ETC) and p.suffix == ".conf" and str(p) in backup["installed"]}
        require(backup["old"] == old and dropins() == expected
                and not u.GUARD.PERMIT.exists() and run("systemctl", "is-enabled", BOOT) == "enabled"
                and run("systemctl", "is-enabled", GREEN) == "enabled"
                and all(u.GUARD.sha(Path(p)) == digest for p, digest in backup["installed"].items()),
                "现场已变化，禁止覆盖")
        restore(backup)
    else:
        require(not os.path.lexists(u.HOME) and not os.path.lexists(u.LIB) and not os.path.lexists(u.GUARD.PERMIT)
                and not any(os.path.lexists(path) for path in FILES), "发现已有安装")
        cfg = dict(root=os.environ["BACKEND_ROOT"], deploy=os.environ["DEPLOY_USER"],
                   user=os.environ["RUN_USER"], url=os.environ["BACKEND_URL"])
        app = u.Upgrade(cfg)
        old, pid = check(app)
        require(u.show(GREEN, "UnitFileState")["UnitFileState"] == "disabled"
                and u.process(GREEN)["Restart"] == "no", "备用槽启动策略不符")
        original, deps = legacy(app, old)
        target = app.root / guard
        original[target] = trusted(target)
        files = {path: (SRC / name).read_bytes() for path, name in FILES.items() if name}
        files[target] = files[u.LIB / "feature-guard.py"]
        if deps:
            files[DEPENDENCIES] = ("[Unit]\n" + "".join(f"{k}={' '.join(v)}\n" for k, v in deps.items())).encode()
        backup = dict(old=old, original={str(p): v for p, v in original.items()},
                      installed={str(p): hashlib.sha256(data).hexdigest() for p, data in files.items()})
        u.HOME.mkdir(mode=0o700)
        write(BACKUP, backup, 0o600)
        write(settings, cfg, 0o600)
        u.LIB.mkdir(mode=0o755)
        try:
            for path, data in files.items():
                path.parent.mkdir(exist_ok=True)
                write(path, data, 0o755 if path == u.LIB / "upgrade.py" else 0o644)
            for path in original:
                if path != target:
                    path.unlink()
            run("nginx", "-t", "-q")
            run("systemctl", "reload", "nginx")
            run("systemctl", "daemon-reload")
            run("systemctl", "enable", GREEN, BOOT)
            if deps:
                for service in (BLUE, GREEN):
                    effective = u.show(service, " ".join(deps))
                    require(all(set(values) <= set(effective[key].split()) for key, values in deps.items()),
                            service + " 启动或挂载依赖未生效")
            require(u.process(GREEN)["Restart"] == "on-failure" and u.running(BLUE) == pid,
                    "启动策略或运行进程已变化")
            u.wait_for(lambda: u.request("http://127.0.0.1:18089", "/version")[:2] == (503, "3"), 4, "维护入口异常")
        except (Exception, SystemExit):
            restore(backup)
            raise
    require(u.running(BLUE) == pid, "活动进程发生变化")
    print(action, "完成，活动 PID 未变")


if __name__ == "__main__":
    os.umask(0o022)
    main(*sys.argv[1:])

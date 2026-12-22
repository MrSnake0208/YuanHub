#!/usr/bin/python3 -I
"""Rolling Rust upgrades with an explicit offline path. Install with install-upgrade.py."""
import argparse
from contextlib import contextmanager
import fcntl
import http.client
import json
import os
from pathlib import Path
import platform
import pwd
import re
import runpy
import shutil
import socket
import subprocess
import sys
import tarfile
import tempfile
import time
from types import SimpleNamespace
from urllib.parse import urlsplit

HOME = Path("/var/lib/yuanhub-upgrade")
LIB = Path("/usr/local/lib/yuanhub-upgrade")
JOB = "yuanhub-upgrade.service"
STATE = HOME / "transaction.json"
PREVIEW = HOME / "preview.json"
ATTEMPT = HOME / "last-operation.json"
MODEL = "portrait-normalizer/models/anime-face-v1.4-s.onnx"
VERSION = r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.]+)?"
SHA = "[a-f0-9]{64}"
RUNTIME = "glibc>=2.34, OpenSSL 3"
GUARD = SimpleNamespace(**runpy.run_path(str(Path(__file__).with_name("feature-guard.py"))))
require = GUARD.require
os.environ["PATH"] = "/usr/sbin:/usr/bin:/sbin:/bin"


def write(path, data, mode=0o440):
    if isinstance(data, dict):
        data = json.dumps(data, sort_keys=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as file:
        file.write(data.encode() if isinstance(data, str) else data)
        os.fchmod(file.fileno(), mode)
        file.flush()
        os.fsync(file.fileno())
    os.replace(file.name, path)
    sync_dir(path.parent)


def sync_dir(folder):
    fd = os.open(folder, os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=GUARD.unique)


def run(*args, **opts):
    return subprocess.run(args, check=True, stdout=subprocess.PIPE, text=True, **opts).stdout.strip()


def unit(slot):
    return f"yuanhub-rust@{slot}.service"


def show(service, fields):
    result = run("systemctl", "show", service, "--property=" + ",".join(fields.split()))
    return dict(line.split("=", 1) for line in result.splitlines())


def process(service):
    return show(service, "LoadState MainPID ControlPID ActiveState ControlGroup Result ExecMainCode ExecMainStatus Restart")


def empty(group):
    if group:
        require(group.startswith("/") and group != "/" and Path("/sys/fs/cgroup/cgroup.controllers").is_file(),
                "需要 cgroup v2")
        path = Path("/sys/fs/cgroup" + group)
        require(not path.exists() or "populated 0" in (path / "cgroup.events").read_text().splitlines(),
                "控制组仍有进程")


def exclusive(allowed=None):
    for name in ["yuanhub-backend.service", *(f"yuanhub-{kind}@{slot}.service"
                 for kind in ("backend", "rust") for slot in GUARD.SLOTS)]:
        if name == allowed:
            continue
        s = process(name)
        if name == "yuanhub-backend.service" and s["LoadState"] == "not-found":
            continue
        require(s["LoadState"] == "loaded" and s["ActiveState"] in ("inactive", "failed")
                and s["MainPID"] == s["ControlPID"] == "0", name + " 未停机")
        empty(s["ControlGroup"])


def running(service):
    s = process(service)
    group = s["ControlGroup"]
    require(s["ActiveState"] == "active" and int(s["MainPID"]) > 0 and group.startswith("/")
            and "populated 1" in Path(f"/sys/fs/cgroup{group}/cgroup.events").read_text().splitlines(),
            service + " 进程异常")
    return s["MainPID"]


def upstream(port):
    return f"server {GUARD.loopback()}:{port} max_fails=1 fail_timeout=3s;\n"


def selection(slot, digest):
    return f"rust-{slot} {digest}"


def unpack(folder, args, current):
    archive = folder / "archive"
    with archive.open("xb") as out:
        while chunk := sys.stdin.buffer.read(1024**2):
            require(out.tell() + len(chunk) <= 512 * 1024**2, "归档过大")
            out.write(chunk)
    require(GUARD.sha(archive) == args.archive, "包摘要不符")
    paths = set()
    total = 0
    with tarfile.open(archive, "r:gz") as tar:
        for entry in tar:
            name = Path(entry.name)
            require(not name.is_absolute() and ".." not in name.parts and name.parts[:1] == ("yuanhub-rust",)
                    and (entry.isdir() or entry.isfile()) and len(name.parts) <= 8, "非法归档项")
            target = folder / name
            if entry.isdir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            total += entry.size
            require(total <= 512 * 1024**2 and len(paths) < 512, "包超出限制")
            target.parent.mkdir(parents=True, exist_ok=True)
            with tar.extractfile(entry) as src, target.open("xb") as out:
                shutil.copyfileobj(src, out)
            paths.add(str(name.relative_to("yuanhub-rust")))
    stage = folder / "yuanhub-rust"
    manifest = stage / "build-manifest.json"
    require(GUARD.sha(manifest) == args.manifest, "清单摘要不符")
    doc = read(manifest)
    require(type(doc["dataCompatible"]) is bool and not doc.get("deploymentFiles"), "日常包须声明数据兼容性且不含安装文件")
    if args.data_compatible:
        require(doc["dataCompatible"] == (args.data_compatible == "true"), "请求与清单数据兼容性不符")
    for item in doc["resources"]:
        if "source" in item:
            require(item["path"] == MODEL and item["source"] == "installed" and MODEL not in paths,
                    "仅允许按摘要引用已安装模型")
            GUARD.verify_file(current / MODEL, item)
            (stage / MODEL).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(current / MODEL, stage / MODEL)
            paths.add(MODEL)
    _, _, files = GUARD.manifest(stage, args.manifest)
    require(files == paths, "包内存在未登记文件")
    return stage


def request(base, path, token=None):
    url = urlsplit(base)
    cls = http.client.HTTPSConnection if url.scheme == "https" else http.client.HTTPConnection
    conn = cls(url.hostname, url.port, timeout=4)
    try:
        headers = {"Cache-Control": "no-cache"}
        if token:
            headers["X-Release-Metadata"] = token
        conn.request("GET", url.path.rstrip("/") + path, headers=headers)
        res = conn.getresponse()
        body = res.read(1024**2)
        return res.status, res.getheader("Retry-After"), body
    finally:
        conn.close()


def wait_for(check, seconds, reason):
    end = time.monotonic() + seconds
    while True:
        try:
            if check():
                return
        except (OSError, http.client.HTTPException):
            pass
        require(time.monotonic() < end, reason)
        time.sleep(0.1)


class Upgrade:
    def __init__(self, settings):
        self.root = Path(settings["root"])
        self.deploy = pwd.getpwnam(settings["deploy"])
        self.user = pwd.getpwnam(settings["user"])
        self.url = settings["url"]
        self.selected = self.root / "state/rust-selected"
        self.managed = self.root / "state/features-managed"
        self.nginx = self.root / "nginx/active.conf"
        self.releases = self.root / "rust-releases"
        self.slots = self.root / "rust-slots"
        self.tx = read(STATE) if STATE.exists() else {}

    @contextmanager
    def owner(self, account=None):
        os.setegid(self.user.pw_gid)
        os.seteuid((account or self.deploy).pw_uid)
        try:
            yield
        finally:
            os.seteuid(0)
            os.setegid(0)

    def lock(self):
        self.fd = (self.root / "state/feature-deploy.lock").open("rb")
        fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        self.tx = read(STATE) if STATE.exists() else {}

    def current(self):
        match = re.fullmatch(r"rust-(blue|green) (" + SHA + ")", self.selected.read_text().strip())
        require(match, "当前选择不是 Rust 槽")
        slot, digest = match.groups()
        inputs, info, registry = GUARD.approved(self.root)
        env = GUARD.read_env(self.slots / f"{slot}.env", "slot")
        directory = self.releases / env["YUANHUB_BACKEND_VERSION"]
        doc = GUARD.release(self.root, directory, digest, registry)
        require(env == GUARD.slot_env(self.root, slot, doc, digest)
                and GUARD.read_env(self.slots / f"{slot}.features.env", "features") == inputs
                and self.nginx.read_text() == upstream(env["SERVER_PORT"])
                and not (self.root / "state/drain.pid").exists(), "槽、代理或排空状态不符")
        return dict(slot=slot, version=doc["version"], manifest=digest, snapshot=self.managed.resolve().name,
                    fingerprint=info["feature_config"]["input_fingerprint"], commit=doc["commit"])

    def runtime(self, directory):
        run(directory / "portrait-normalizer/.venv/bin/python", "-I", "-B", "-c",
            "import PIL, numpy, onnxruntime", user=self.user.pw_uid, group=self.user.pw_gid,
            extra_groups=[], env={"PATH": os.environ["PATH"]}, timeout=30)

    def check_slot(self, target):
        slot = target["slot"]
        directory = self.releases / target["version"]
        with self.owner(self.user):
            inputs, _, registry = GUARD.slot_approval(self.root, target)
            doc = GUARD.release(self.root, directory, target["manifest"], registry)
            env = GUARD.slot_env(self.root, slot, doc, target["manifest"])
            require(doc["commit"] == target["commit"]
                    and os.access(directory / "yuanhub-server", os.X_OK, effective_ids=True)
                    and GUARD.read_env(self.slots / f"{slot}.env", "slot") == env
                    and GUARD.read_env(self.slots / f"{slot}.features.env", "features") == inputs,
                    "槽位或批准快照发生变化")

    def prepare(self, args, old):
        with self.owner(), tempfile.TemporaryDirectory(dir=self.releases) as tmp:
            stage = unpack(Path(tmp), args, self.releases / old["version"])
            os.environ.update(RELEASE_COMMIT=args.commit, RELEASE_VERSION=args.version, PRODUCT_VERSION=args.product,
                              BUILD_RUN_ID=args.run, BUILD_ATTEMPT=args.attempt,
                              EXPECTED_TARGET=platform.machine() + "-unknown-linux-gnu", EXPECTED_RUNTIME=RUNTIME)
            doc = GUARD.release(self.root, stage, args.manifest, GUARD.approved(self.root)[2], install=True)
        self.runtime(self.releases / args.version)
        write(HOME / ("prepared-" + args.version), dict(manifest=args.manifest, archive=args.archive))
        print(json.dumps(dict(version=args.version, manifest=args.manifest, dataCompatible=doc["dataCompatible"])))

    def candidate(self, inputs):
        current, info, registry = GUARD.approved(self.root)
        profile = GUARD.read_env(self.root / "shared/backend.env", "backend").get(GUARD.PROFILE)
        config = GUARD.resolve(profile, inputs)
        for key in ("onlineShare", *GUARD.VIEWS.values()):
            name = GUARD.FEATURES[key][0]
            require(current.get(name) == inputs.get(name)
                    and info["feature_config"]["items"][key] == config["items"][key], "日常发布禁止改变分享设置")
        GUARD.validate_share(info["share_state"], config)
        return dict(manifest=registry, config=config, share_state=info["share_state"])

    def preview(self, old, changes):
        raw = sys.stdin.buffer.read(65537)
        require(len(raw) <= 65536, "配置过大")
        with tempfile.TemporaryDirectory(dir=HOME) as tmp:
            path = Path(tmp) / "features.env"
            path.write_bytes(raw)
            inputs = GUARD.read_env(path, "features")
        current, info, _ = GUARD.approved(self.root)
        if changes:
            inputs = {**current, **{k: str(v).lower() for k, v in json.loads(changes).items()}}
        config = self.candidate(inputs)["config"]
        fp = config["input_fingerprint"]
        require(fp and inputs != current, "无配置变化或缺少指纹")
        write(PREVIEW, dict(base=old, inputs=inputs))
        changes = {k: [current.get(k), inputs.get(k)] for k in sorted(inputs.keys() | current.keys())
                   if current.get(k) != inputs.get(k)}
        items = {k: [info["feature_config"]["items"][k], value] for k, value in config["items"].items()
                 if info["feature_config"]["items"][k] != value}
        print(json.dumps(dict(inputs=changes, effective=items, fingerprint=fp)))

    def stage(self, old, args):
        slot = "green" if old["slot"] == "blue" else "blue"
        version = args.version or old["version"]
        digest = args.manifest or old["manifest"]
        if args.version:
            require(read(HOME / ("prepared-" + version))["manifest"] == digest, "请先 prepare 同一交付物")
        doc = GUARD.release(self.root, self.releases / version, digest, GUARD.approved(self.root)[2])
        compatible = doc["dataCompatible"] if args.version else True
        require(type(compatible) is bool and compatible != args.confirm_incompatible, "不兼容数据变更须单独确认")
        if args.data_compatible:
            require(compatible == (args.data_compatible == "true"), "发布与清单数据兼容性不符")
        self.runtime(self.releases / version)
        env = GUARD.slot_env(self.root, slot, doc, digest)
        for port in ("SERVER_PORT", "MANAGEMENT_SERVER_PORT"):
            with socket.socket() as sock:
                sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                sock.bind((env["SERVER_ADDRESS"], int(env[port])))
        snapshot = self.managed.resolve()
        if args.fingerprint:
            preview = read(PREVIEW)
            require(preview["base"] == old, "预览基线已变化")
            inputs = preview["inputs"]
            record = self.candidate(inputs)
            require(record["config"]["input_fingerprint"] == args.fingerprint, "批准指纹不符")
            with self.owner():
                history = self.root / "history"
                snapshot = history / ("upgrade-" + os.urandom(12).hex())
                with tempfile.TemporaryDirectory(dir=history) as tmp:
                    folder = Path(tmp)
                    write(folder / "features.env", "".join(f"{k}={v}\n" for k, v in inputs.items()))
                    write(folder / "feature-config.json", record)
                    folder.chmod(0o2750)
                    folder.rename(snapshot)
                    sync_dir(history)
        new = dict(slot=slot, version=version, manifest=digest, snapshot=snapshot.name,
                   fingerprint=args.fingerprint or old["fingerprint"], commit=doc["commit"])
        self.tx = dict(old=old, new=new, compatible=compatible)
        self.phase("staging")
        try:
            with self.owner():
                write(self.slots / f"{slot}.env", "".join(f"{k}={v}\n" for k, v in env.items()))
                write(self.slots / f"{slot}.features.env", (snapshot / "features.env").read_bytes())
            self.check_slot(new)
        except (Exception, SystemExit):
            self.phase("rolled-back", failedAt="staging")
            raise
        return new, compatible

    def phase(self, step, **fields):
        now = time.time()
        self.tx.update(step=step, **fields)
        self.tx.setdefault("steps", []).append([step, now])
        write(STATE, self.tx, 0o600)

    def policy(self, hold):
        for slot in GUARD.SLOTS:
            path = Path("/run/systemd/system") / (unit(slot) + ".d/95-upgrade.conf")
            if hold:
                path.parent.mkdir(exist_ok=True)
                write(path, "[Service]\nRestart=no\n", 0o644)
            else:
                path.unlink(missing_ok=True)
        run("systemctl", "daemon-reload")
        for slot in GUARD.SLOTS:
            require(process(unit(slot))["Restart"] == ("no" if hold else "on-failure"), "重启策略异常")

    def route(self, port):
        with self.owner():
            write(self.nginx, upstream(port), 0o644)
        run("nginx", "-t", "-q")
        run("systemctl", "reload", "nginx")

    def maintenance(self):
        self.route(18089)
        wait_for(lambda: request(self.url, "/version")[:2] == (503, "3"), 5, "维护响应未生效")

    def stop(self, slot, keep=None, strict=False):
        service = unit(slot)
        before = process(service)
        if not keep:
            with self.owner():
                write(self.selected, f"stopping-{slot}\n")
        run("systemctl", "stop", service)
        after = process(service)
        empty(before["ControlGroup"])
        exclusive(unit(keep) if keep else None)
        if strict:
            require(before["ActiveState"] == "active" and after["Result"] == "success"
                    and after["ExecMainCode"] == "1" and after["ExecMainStatus"] == "0",
                    "旧进程未正常排空")

    def verify(self, target, public=False):
        env = GUARD.read_env(self.slots / (target["slot"] + ".env"), "slot")
        token = GUARD.read_env(self.root / "shared/backend.env", "backend")["YUANHUB_RELEASE_METADATA_TOKEN"]
        info = GUARD.slot_approval(self.root, target)[1]
        base = self.url if public else "http://" + env["SERVER_ADDRESS"] + ":" + env["SERVER_PORT"]

        def matches():
            code, _, body = request(base, "/version", token)
            if public and code == 503:
                return False
            require(code == 200 and body, "版本请求失败")
            payload = json.loads(body)
            # A reload completes asynchronously. Old workers can still answer the first probe.
            if public and (payload["data"]["backend_version"] != target["version"]
                           or payload["data"].get("feature_config") != info["feature_config"]):
                return False
            GUARD.version(info, env, target["commit"], payload)
            return True

        wait_for(matches, 5, "无法核对版本")

    def permit(self):
        pid = os.getpid()
        slots = {t["slot"]: t for t in (self.tx["old"], self.tx["new"])}
        write(GUARD.PERMIT, dict(root=str(self.root), pid=pid, start=GUARD.worker_start(pid), slots=slots), 0o644)

    def select(self, target):
        with self.owner():
            link = self.managed.with_name(".features-" + os.urandom(8).hex())
            link.symlink_to(self.root / "history" / target["snapshot"])
            link.replace(self.managed)
            sync_dir(self.managed.parent)
            write(self.selected, selection(target["slot"], target["manifest"]) + "\n")

    def warm(self, target, prefix):
        service = unit(target["slot"])
        self.phase(prefix + "start")
        if process(service)["ActiveState"] != "active":
            run("systemctl", "reset-failed", service)
            run("systemctl", "start", service)
        pid = running(service)
        self.phase(prefix + "ready")
        port = 8080 + GUARD.SLOTS.index(target["slot"])

        def ready():
            require(running(service) == pid, "进程已改变")
            code, _, body = request(f"http://{GUARD.loopback()}:{port + 10000}", "/actuator/health/readiness")
            return code == 200 and json.loads(body).get("status") == "UP"

        wait_for(ready, 120, "就绪超时")
        self.phase(prefix + "version")
        self.verify(target)
        require(running(service) == pid, "切换前进程已改变")
        return pid

    def switch(self, target, other, prefix):
        service = unit(target["slot"])
        port = 8080 + GUARD.SLOTS.index(target["slot"])
        if self.tx["compatible"]:
            self.phase(prefix + "permit")
            self.permit()
        else:
            self.phase(prefix + "select")
            self.select(target)
        pid = self.warm(target, prefix)
        if self.nginx.read_text() != upstream(port) or prefix == "recover-":
            self.phase(prefix + "nginx")
            self.route(port)
        self.phase(prefix + "public")
        try:
            self.verify(target, True)
        except (Exception, SystemExit):
            # The old process passed local checks. A public outage must not keep the rejected slot alive.
            if prefix == "rollback-" and self.tx["compatible"] and running(service) == pid:
                self.select(target)
                self.stop(other["slot"], keep=target["slot"])
                GUARD.PERMIT.unlink(missing_ok=True)
            raise
        require(running(service) == pid, "验收时进程已改变")
        if self.tx["compatible"]:
            self.phase(prefix + "select")
            self.select(target)
            self.phase(prefix + "drain")
            try:
                self.stop(other["slot"], keep=target["slot"], strict=not prefix)
            except (Exception, SystemExit):
                if prefix:
                    raise
                # The public check and selection already committed the new slot.
                self.tx["warning"] = "旧槽排空异常（超时、非零退出或停止失败），保留已验收新版"
                try:
                    exclusive(service)
                except (Exception, SystemExit):
                    self.tx["residual"] = other["slot"]
                    self.tx["warning"] += "，旧槽可能仍有残留进程，下次变更前必须停止并核实"

            GUARD.PERMIT.unlink(missing_ok=True)
        else:
            exclusive(service)
            self.policy(False)
        require(running(service) == pid, "排空后进程已改变")

    def chosen(self):
        selected = self.selected.read_text().strip()
        for key in ("old", "new"):
            target = self.tx[key]
            if selected == selection(target["slot"], target["manifest"]):
                return key
        raise SystemExit("当前选择与切换记录不符")

    def pending(self):
        return self.tx and self.tx["compatible"] and self.tx["step"] not in ("complete", "rolled-back")

    def recover(self, boot=False):
        if self.tx.get("step") == "staging":
            self.phase("rolled-back", failedAt="staging")
            return
        if not self.pending():
            return
        key = self.chosen()
        target = self.tx[key]
        self.check_slot(target)
        if boot:
            # /run is empty. Restore the selected snapshot and include before either service starts.
            self.select(target)
            with self.owner():
                write(self.nginx, upstream(8080 + GUARD.SLOTS.index(target["slot"])), 0o644)
        else:
            self.switch(target, self.tx["new" if key == "old" else "old"], "recover-")
        self.phase("complete" if key == "new" else "rolled-back", recovered=True)

    def restore(self, reconciled=False, automatic=False):
        old, new = self.tx["old"], self.tx["new"]
        try:
            self.phase("rollback-check")
            if (automatic and self.tx["compatible"] and self.tx["failedAt"] in ("permit", "start", "ready", "version")
                    and process(unit(old["slot"]))["ActiveState"] == "active"):
                self.phase("rollback-stop")
                self.stop(new["slot"], keep=old["slot"])
                GUARD.PERMIT.unlink(missing_ok=True)
                self.verify(old)
                self.phase("rolled-back")
                return
            if not self.tx["compatible"]:
                if not automatic:
                    self.policy(True)
                if self.selected.read_text().strip() == selection(old["slot"], old["manifest"]) and \
                        process(unit(old["slot"]))["ActiveState"] == "active":
                    self.route(8080 + GUARD.SLOTS.index(old["slot"]))
                    self.verify(old, True)
                    self.policy(False)
                    self.phase("rolled-back")
                    return
                self.phase("rollback-maintenance")
                if self.nginx.read_text() != upstream(18089):
                    self.route(18089)
                self.phase("rollback-stop")
                self.stop(new["slot"])
                if not reconciled:
                    self.phase("data-recovery-required")
                    return
            self.switch(old, new, "rollback-")
            self.phase("rolled-back")
        except (Exception, SystemExit):
            self.phase("rollback-failed", rollbackFailedAt=self.tx["step"])
            raise

    def activate(self, old, args):
        service = unit(old["slot"])
        exclusive(service)
        pid = running(service)
        self.check_slot(old)
        self.verify(old)
        self.verify(old, True)
        self.runtime(self.releases / old["version"])
        run("nginx", "-t", "-q")
        if args.confirm_incompatible:
            require(request("http://" + GUARD.loopback() + ":18089", "/version")[:2] == (503, "3"),
                    "维护入口不可用")
        new, compatible = self.stage(old, args)
        self.phase("staged", pid=pid)
        try:
            require(running(service) == pid, "旧进程已改变")
            if not compatible:
                self.phase("hold")
                self.policy(True)
                self.phase("maintenance")
                self.maintenance()
                self.phase("stop")
                self.stop(old["slot"], strict=True)
            self.switch(new, old, "")
            self.phase("complete")
        except (Exception, SystemExit):
            self.phase("failed", failedAt=self.tx["step"])
            self.restore(automatic=True)
            raise
        if self.tx.get("residual"):
            return
        try:
            self.cleanup({old["version"], new["version"]})
        except (Exception, SystemExit):
            print("历史清理失败，保留其余目录", file=sys.stderr)

    def cleanup(self, protected):
        candidates = []
        for path in self.releases.iterdir():
            receipt = HOME / ("prepared-" + path.name)
            if (path.name not in protected and re.fullmatch(VERSION, path.name) and path.is_dir()
                    and not path.is_symlink() and receipt.is_file()):
                candidates.append((path.stat().st_mtime_ns, path, receipt))
        for _, path, receipt in sorted(candidates, reverse=True)[3:]:
            digest = read(receipt)["manifest"]
            with self.owner():
                GUARD.release(self.root, path, digest, GUARD.approved(self.root)[2])
                shutil.rmtree(path)
            receipt.unlink()

    def execute(self, args):
        if args.command == "status":
            grant = read(GUARD.PERMIT) if GUARD.PERMIT.exists() else None
            print(json.dumps(dict(permit=grant, stalePermit=bool(grant and GUARD.worker_start(grant["pid"]) != grant["start"]),
                                  transaction=self.tx, selected=self.selected.read_text().strip(),
                                  lastOperation=read(ATTEMPT) if ATTEMPT.exists() else None,
                                  worker=show(JOB, "ActiveState")["ActiveState"],
                                  snapshot=self.managed.resolve().name, upstream=self.nginx.read_text().strip(),
                                  services={s: process(unit(s))["ActiveState"] for s in GUARD.SLOTS})))
            return
        self.lock()
        if args.command == "_boot":
            self.recover(boot=True)
            if ATTEMPT.exists() and (attempt := read(ATTEMPT))["result"] == "running":
                write(ATTEMPT, dict(attempt, result="interrupted"), 0o600)
            return
        attempt = dict(command=args.command, started=time.time(), result="running")
        if args.command == "probe":
            print(json.dumps(self.current()))
            return
        write(ATTEMPT, attempt, 0o600)
        try:
            self.perform(args)
        except (Exception, SystemExit):
            write(ATTEMPT, dict(attempt, result="failed"), 0o600)
            raise
        write(ATTEMPT, dict(attempt, result="success"), 0o600)

    def perform(self, args):
        if self.tx.get("residual"):
            require(self.chosen() == "new", "残留进程与选中槽不符")
            running(unit(self.tx["new"]["slot"]))
            self.stop(self.tx["residual"], keep=self.tx["new"]["slot"])
            self.tx.pop("residual")
            self.phase(self.tx["step"], residualCleared=True)
        if getattr(args, "base", None):
            current = self.current()
            require((current["manifest"], current["fingerprint"]) == (args.base, args.current), "线上基线已变化")
        if args.command == "rollback":
            require(self.tx and self.tx["step"] != "rolled-back", "无待回退批次")
            require(self.tx["compatible"] or args.data_restored, "先核清数据并确认已恢复")
            if self.tx["step"] == "complete":
                require(self.current() == self.tx["new"], "当前版本与回退记录不符")
            self.check_slot(self.tx["old"])
            self.runtime(self.releases / self.tx["old"]["version"])
            self.restore(args.data_restored)
            return
        self.recover()
        require(not self.tx or self.tx["step"] in ("complete", "rolled-back"), "上次发布未完成，请查询 status 并回退")
        old = self.current()
        if args.command == "prepare":
            self.prepare(args, old)
        elif args.command == "config":
            self.preview(old, args.changes)
        elif args.command == "activate":
            self.activate(old, args)


def main(argv):
    require(os.getuid() == 0, "须通过固定 root 入口执行")
    if argv == ["_request"]:
        entry = runpy.run_path("/usr/local/lib/yuanhub-backend-entry/backend_entry.py")
        req, argv = entry["read_request"](sys.stdin.buffer)
        require("source" not in req, "下载须在提权前完成")
    parser = argparse.ArgumentParser(allow_abbrev=False)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("config", allow_abbrev=False).add_argument("--changes")
    for name in ("probe", "status", "_boot"):
        sub.add_parser(name, allow_abbrev=False)
    prepare = sub.add_parser("prepare", allow_abbrev=False)
    activate = sub.add_parser("activate", allow_abbrev=False)
    for command in (prepare, activate):
        command.add_argument("--data-compatible", choices=("true", "false"))
        command.add_argument("--version", required=command == prepare)
        command.add_argument("--manifest", required=command == prepare)
    for key in ("commit", "product", "run", "attempt", "archive"):
        prepare.add_argument("--" + key, required=True)
    activate.add_argument("--fingerprint")
    activate.add_argument("--confirm-incompatible", action="store_true")
    rollback = sub.add_parser("rollback", allow_abbrev=False)
    rollback.add_argument("--data-restored", action="store_true")
    for command in (activate, rollback):
        command.add_argument("--base")
        command.add_argument("--current")
    worker = argv[:1] == ["_worker"]
    args = parser.parse_args(argv[1:] if worker else argv)
    for name, pattern in dict(version=VERSION, manifest=SHA, commit="[a-f0-9]{40}", product="[a-zA-Z0-9._+-]+",
                              run="[1-9][0-9]*", attempt="[1-9][0-9]*", archive=SHA, fingerprint="sha256:" + SHA).items():
        value = getattr(args, name, None)
        require(value is None or (len(value) <= 128 and re.fullmatch(pattern, value)), "非法参数 " + name)
    if args.command == "activate":
        require(bool(args.version) == bool(args.manifest) and (args.version or args.fingerprint), "缺少版本、摘要或指纹")
    if args.command in ("activate", "rollback") and not worker:
        result = subprocess.call(["systemd-run", "--quiet", "--wait", "--collect", "--unit=" + JOB,
                                "--service-type=exec", "/usr/bin/python3", "-I", str(LIB / "upgrade.py"),
                                "_worker", *argv])
        if STATE.exists():
            tx = read(STATE)
            if tx.get("warning") and tx["step"] == "complete":
                print("WARNING " + tx["warning"], file=sys.stderr)
        return result
    Upgrade(read(HOME / "settings.json")).execute(args)


if __name__ == "__main__":
    os.umask(0o027)
    try:
        sys.exit(main(sys.argv[1:]))
    except BlockingIOError:
        sys.exit("已有发布操作")
    except Exception as error:
        sys.exit("操作失败，请核对 status 与日志 " + type(error).__name__)

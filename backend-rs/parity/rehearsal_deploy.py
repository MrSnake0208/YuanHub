"""本机切换。仅子进程管理、控制组、离线图像依赖和代理使用替身。"""
import fcntl
from http.client import HTTPConnection, HTTPException
import json
import os
import runpy
import select
import shutil
import socket
import subprocess
import time
import zipfile

from isolation import HERE, HOST, TARGET, clean_env, documents, launch, stop
from run import check_interrupt

DEPLOY = HERE.parent / "deploy"
GUARD = DEPLOY / "feature-guard.py"
KT = "yuanhub-backend@blue.service"
RS = ("yuanhub-rust@blue.service", "yuanhub-rust@green.service")
PYTHON = "/usr/bin/python3"


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def probe(port, timeout):
    conn = HTTPConnection(HOST, port, timeout=timeout)
    try:
        conn.request("GET", "/actuator/health/readiness")
        reply = conn.getresponse()
        return f'{reply.status} {json.loads(reply.read()).get("status")}'
    except ConnectionRefusedError:
        return "refused"
    except TimeoutError:
        return "timeout"
    except (OSError, HTTPException):
        return "closed"
    finally:
        conn.close()


def executable(path, body):
    path.write_text("#!/bin/bash\nset -eu\n" + body + "\n")
    path.chmod(0o700)


def stubs(root):
    # 只暴露指定工具。即使桩缺失，PATH 也无法解析到主机的服务命令。
    folder = root / "bin"
    folder.mkdir()
    for name in "realpath mktemp chmod cp mv sed grep cat install sleep".split():
        (folder / name).symlink_to(shutil.which(name, path="/bin:/usr/bin"))
    executable(folder / "flock", """exec /usr/bin/python3 -I -c 'import fcntl; fcntl.flock(7, fcntl.LOCK_EX|fcntl.LOCK_NB)'""")
    (root / "cgroup/cgroup.controllers").touch()
    executable(folder / "sudo", '''if [[ $1 == -n && $2 == /usr/local/sbin/yuanhub-candidate ]]; then
  exec "$PATH/systemctl" "$3" "$4"
fi
[[ $1 == -n && ( $2 == "$PATH/systemctl" || $2 == "$PATH/nginx" ) ]]
shift
exec "$@"''')
    executable(folder / "nginx", '''[[ $1 == -t && -s nginx/active.conf ]]''')
    executable(folder / "systemctl", '''exec /usr/bin/python3 -I -c '
import json, os, socket, sys
s = socket.socket(fileno=int(os.environ["CONTROL"]))
s.sendall(json.dumps(sys.argv[1:]).encode()+b"\\n")
print(s.makefile().readline().rstrip().replace("|", "\\n"))
' "$@"''')
    executable(folder / "curl", '''url=${!#}
if [[ $url == "$BACKEND_URL/version" ]]; then
  read -r directive host _ < nginx/active.conf
  [[ $directive == server && $host == "$LOOP:$(<state/proxy)" ]]
  url="http://$host/version"
fi
case "$url" in
  "http://$LOOP:1808"[01]/actuator/health/readiness)
    if [[ $FAULT == readiness ]]; then echo -n 503; exit; fi ;;
  "http://$LOOP:808"[01]/version|"http://$LOOP:808"[01]/v1/beta/status) ;;
  *) exit 2 ;;
esac
exec /usr/bin/curl "${@:1:$#-1}" "$url"''')
    # macOS 没有 cgroup v2。仅替换临时副本中的挂载点，保留全部停机断言。
    script = (DEPLOY / "blue-green-deploy.sh").read_text()
    require("/sys/fs/cgroup" in script, "控制组路径已变")
    (root / "deploy.sh").write_text(script.replace("/sys/fs/cgroup", "./cgroup"))


def package(root, guard, commit, version, registry):
    package = root / "package"
    portrait = package / "portrait-normalizer"
    (portrait / "models").mkdir(parents=True)
    binary = package / "yuanhub-server"
    shutil.copyfile(TARGET / "release/yuanhub-server", binary)
    sha = guard["sha"]
    tsv = package / "feature-settings.tsv"
    tsv.write_text("\n".join(registry) + "\n")
    model = portrait / "models/anime-face-v1.4-s.onnx"
    model.write_bytes(b"offline fixture")
    (portrait / "normalize.py").write_text(f'MODEL_SHA256 = "{sha(model)}"\n')
    (portrait / "config.json").write_text('{"references":[]}')
    (portrait / "requirements.txt").write_text("# offline\n")
    cache = root / "state/portrait-runtime"
    venv = cache / "venv.local"
    (venv / "bin").mkdir(parents=True)
    executable(venv / "bin/python", '''[[ $* == "-I -B -c import PIL, numpy, onnxruntime" ]]''')
    # 与守卫使用同一解释器取得 ABI，避免依赖本机 Python 路径。
    key = subprocess.check_output([PYTHON, "-I", "-c", """
import hashlib, sys, sysconfig
abi = (sys.executable, sys.version, sysconfig.get_platform(), sysconfig.get_config_var("SOABI"))
print(hashlib.sha256(repr(abi).encode()+bytes(1)+sys.stdin.buffer.read()).hexdigest())
"""], input=(portrait / "requirements.txt").read_bytes()).decode().strip()
    (cache / ("env-" + key)).symlink_to(venv)

    def record(path):
        return dict(bytes=path.stat().st_size, sha256=sha(path))

    doc = dict(schemaVersion=1, commit=commit, version=version, productVersion="local",
               build=dict(runId="local", attempt=1, builtAt="2026-12-18T00:00:00Z", cargoFeatures=[]),
               platform=dict(target="local", runtime="local"), features=dict(file=tsv.name, sha256=sha(tsv)),
               binaries=[dict(name=binary.name, **record(binary))],
               resources=[dict(path=str(p.relative_to(package)), **record(p))
                          for p in portrait.rglob("*") if p.is_file()])
    manifest = package / "build-manifest.json"
    manifest.write_text(json.dumps(doc))
    print("Rust", commit, sha(binary)[:16], flush=True)
    return dict(PREBUILT_DIR=str(package), EXPECTED_MANIFEST_SHA256=sha(manifest),
                RELEASE_COMMIT=commit, RELEASE_VERSION=version, PRODUCT_VERSION="local",
                BUILD_RUN_ID="local", BUILD_ATTEMPT="1", EXPECTED_TARGET="local", EXPECTED_RUNTIME="local")


def provision(root, jar, env, commit):
    guard = runpy.run_path(str(GUARD))
    sha = guard["sha"]
    for folder in ("shared/state", "shared/bin", "state", "slots", "rust-slots", "nginx",
                   "history/initial", "releases/local", "rust-releases", "cgroup", "logs"):
        (root / folder).mkdir(parents=True)
    stubs(root)
    shutil.copyfile(GUARD, root / "shared/bin/rust-feature-guard.py")
    (root / "state/active-slot").write_text("blue\n")
    (root / "state/feature-deploy.lock").touch()
    (root / "nginx/active.conf").write_text(f"server {HOST}:8080;\n")
    archive = root / "releases/local/app.jar"
    shutil.copyfile(jar, archive)
    with zipfile.ZipFile(archive) as z:
        props = z.read("BOOT-INF/classes/git.properties").decode().splitlines()
        registry = z.read("BOOT-INF/classes/yuanhub/feature-settings.tsv").decode().splitlines()
    kotlin = next(s.split("=", 1)[1] for s in props if s.startswith("git.commit.id="))
    print("Kotlin", kotlin, sha(archive)[:16], flush=True)
    meta = dict(version="v0.1.0", commit=kotlin, jarSha256=sha(archive))
    archive.with_name("deploy-meta.json").write_text(json.dumps(meta))
    (root / "slots/blue.env").write_text(f"YUANHUB_JAR={archive}\nYUANHUB_BACKEND_VERSION=v0.1.0\nYUANHUB_PRODUCT_VERSION=local\n")
    initial = root / "history/initial"
    state = root / "shared/state"
    share = dict(epoch=1, operator=0, star=0, locked=False, operator_mode="full", star_mode="full")
    (state / "share-content.lock").touch()
    epoch = state / "share-content-epoch"
    epoch.write_text(json.dumps(share, sort_keys=True))
    (state / "share-content.sha256").write_text(sha(epoch))
    env["YUANHUB_DOCUMENTS_SHA256"] = documents(root)
    features = {k: env.pop(k) for k in list(env) if k.startswith(guard["PREFIX"])}
    for file, values in [(initial / "features.env", features), (root / "slots/blue.features.env", features),
                         (root / "shared/backend.env", env)]:
        file.write_text("".join(f"{k}={v}\n" for k,v in values.items()))
    record = dict(manifest=registry, config=guard["resolve"](None, features), share_state=share)
    (initial / "feature-config.json").write_text(json.dumps(record))
    (root / "state/features-managed").symlink_to(initial)
    (root / "shared/features.env").symlink_to(initial / "features.env")
    return package(root, guard, commit, "v0.1.1", registry)


class Deployment:
    def __init__(self, base, run, cache, java, batch):
        self.base, self.root, self.run, self.cache = base, base / "kt", run, cache
        self.java, self.batch = java, batch
        self.child = self.active = self.started = self.down = None
        self.children, self.last, self.samples = [], {}, []
        self.guard = runpy.run_path(str(GUARD))
        self.fault = ""
        self.held = set()

    def start(self, unit):
        require(unit in (KT, *RS) and all(p.poll() is not None for p in self.children), "调度实例重叠")
        kt = unit == KT
        slot = unit.split("@")[1].split(".")[0]
        self.port = 8080 + (slot == "green")
        self.admin = self.port + 10000
        for port in [self.port, self.admin]:
            with socket.socket() as sock:
                sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                sock.bind((HOST, port))
        folder = self.root / ("slots" if kt else "rust-slots")
        read = self.guard["read_env"]
        env = read(self.root / "shared/backend.env", "backend")
        env.update(read(folder / f"{slot}.env", "slot"))
        env.update(read(folder / f"{slot}.features.env", "features"))
        if not kt:
            subprocess.run([PYTHON, "-I", GUARD, "start", self.root, slot], check=True,
                           cwd=self.root, env=dict(clean_env(self.root), **env))
        command = self.java if kt else [env["YUANHUB_BINARY"]]
        if self.fault == "exit1":
            command = [*command, "--spring.lifecycle.timeout-per-shutdown-phase=300ms"]
        self.started, self.active = time.monotonic(), unit
        self.child = launch(self.base, "kt", command, self.run, self.cache, env, self.port, management=self.admin)
        self.children.append(self.child)
        self.events = self.root / "cgroup" / unit / "cgroup.events"
        self.events.parent.mkdir(exist_ok=True)
        self.events.write_text("populated 1\n")

    def observe(self):
        check_interrupt()
        if self.active is None and self.down is not None:
            self.samples.append((time.monotonic(), probe(self.admin, timeout=.2)))
            return
        if self.started is None:
            return
        if self.child.poll() is not None:
            lines = (self.root / "startup.log").read_text(errors="replace").splitlines()
            for line in lines:
                if line.startswith(("Caused by:", "Error:", "Exception in thread")):
                    print(line.split(":", 2)[:2])
            raise RuntimeError("就绪前退出")
        stamp = time.monotonic()
        state = probe(self.admin, timeout=.2)
        self.samples.append((stamp, state))
        if state == "200 UP":
            now = time.monotonic()
            totals = {}
            for (at, name), (end, _) in zip(self.samples, self.samples[1:]):
                totals[name] = totals.get(name, 0) + end - at
            print(self.active, "启动至 UP", round(now-self.started, 3), "管理口采样秒",
                  {k:round(v,3) for k,v in totals.items()}, flush=True)
            self.started = None
            self.down = None
            self.samples.clear()

    def halt(self, unit):
        require(self.active == unit and self.child.poll() is None, "停机实例不符")
        began = time.monotonic()
        self.child.terminate()
        while self.child.poll() is None:
            require(time.monotonic()-began < 65, "停机超时")
            self.samples.append((time.monotonic(), probe(self.admin, timeout=.2)))
            try:
                self.child.wait(timeout=.05)
            except subprocess.TimeoutExpired:
                pass
        rc = self.child.returncode
        self.down = time.monotonic()
        self.samples.append((self.down, probe(self.admin, timeout=.2)))
        self.events.write_text("populated 0\n")
        self.last[unit] = (self.child.pid, rc)
        self.active = None
        print(unit, "TERM 至退出", round(self.down-began,3), "退出码", rc, flush=True)
        require(rc in ((0,143) if unit == KT else (1,) if self.fault == "exit1" else (0,)), "实际退出码异常")

    def control(self, args):
        action, unit, *rest = args
        if action == "hold":
            self.held.add(unit)
        elif action == "resume":
            require(self.active == unit and unit in self.held, "错误恢复重启策略")
            self.held.remove(unit)
        elif action == "start":
            require(unit in self.held, "候选未暂停自动重启")
            self.start(unit)
        elif action == "stop":
            self.halt(unit)
        elif action == "reload" and unit == "nginx":
            require(self.active is not None, "无活动槽")
            (self.root / "state/proxy").write_text(str(self.port))
        else:
            require(action == "show", "不支持的服务命令")
            alive = self.active == unit and self.child.poll() is None
            pid, rc = self.last.get(unit, (0,0))
            fields = dict(LoadState="loaded", ControlGroup="/"+unit, MainPID=self.child.pid if alive else 0,
                          ControlPID=0, ActiveState="active" if alive else "failed" if rc == 1 else "inactive",
                          Result="exit-code" if rc == 1 else "success", ExecMainPID=pid, ExecMainCode=1,
                          ExecMainStatus=rc, SubState="running" if alive else "dead",
                          Restart="no" if unit in self.held else "on-failure", NRestarts=0)
            if "--value" in rest:
                return str(fields[rest[1]])
            return "|".join(f"{key}={fields[key]}" for key in rest[1::2])
        return ""

    def deploy(self, phase, fault=""):
        self.fault = fault
        root = self.root
        before = (root / "nginx/active.conf").read_bytes()
        tick = time.monotonic()
        parent, peer = socket.socketpair()
        with parent, peer, parent.makefile("rb") as reader:
            fd = fcntl.fcntl(peer, fcntl.F_DUPFD, 20)
            env = dict(self.batch, BACKEND_ROOT=str(root), BACKEND_URL="https://"+HOST,
                       PATH=str(root / "bin"), HOME=str(root), TMPDIR=str(root), LOOP=HOST, CONTROL=str(fd),
                       TRAFFIC_FROZEN="yes", RESTORE_POINT_VERIFIED="yes", COS_POLICY_CHECKED="yes",
                       KOTLIN_QUEUE_CHECKED="yes", ROLLBACK_RECONCILED="yes", FAULT=fault)
            try:
                process = subprocess.Popen(["/bin/bash", "deploy.sh", phase], pass_fds=(fd,), env=env,
                                           cwd=root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            finally:
                os.close(fd)
            peer.close()
            try:
                while process.poll() is None:
                    require(time.monotonic()-tick < 220, "部署脚本超时")
                    self.observe()
                    if select.select([parent], [], [], .05)[0]:
                        line = reader.readline()
                        if not line:
                            break
                        reply = self.control(json.loads(line))
                        parent.sendall(reply.encode()+b"\n")
                output = process.communicate(timeout=5)[0].decode()
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
        print(phase, fault, "退出码", process.returncode, "秒", round(time.monotonic()-tick, 3), output.strip(), flush=True)
        marker = root / "state/rust-selected"
        if fault == "readiness" or (phase == "rollback-kotlin" and fault == "exit1"):
            state = marker.read_text().strip()
            require(process.returncode == 1 and self.active is None and (root / "nginx/active.conf").read_bytes() == before,
                    "失败分支误放行")
            if fault == "readiness":
                require("就绪超时" in output and state.startswith("stopped-"), "未按就绪超时停机")
            else:
                require("停止结果异常" in output and state.startswith("stopping-"), "未阻断排空异常")
        else:
            require(process.returncode == 0 and self.started is None, "部署阶段失败")
            if phase in ("release","rollback-kotlin"):
                require(self.active in (RS if phase == "release" else (KT,)), "活动槽错误")

    def cleanup(self):
        for child in self.children:
            stop(child)
        print("已回收", sum(p.poll() is not None for p in self.children), "/", len(self.children), flush=True)

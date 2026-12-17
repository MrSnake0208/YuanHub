"""Local-only database and process isolation. No scan, key reads or global cleanup."""
import base64
import hashlib
import json
import os
import re
from pathlib import Path
import socket
import socketserver
import subprocess
import threading
import time
import zipfile

HERE = Path(__file__).resolve().parent
TARGET = HERE.parent / "target"
BACKEND = HERE.parents[1] / "backend"
RESOURCES = BACKEND / "src/main/resources"
HOST = socket.gethostbyname("localhost")
if not HOST.startswith("127."):
    raise RuntimeError("localhost must resolve to loopback")
SCRIPT = (RESOURCES / "redis-lua/accessLimitIncrementFixedWindow.lua").read_bytes()
DIGEST = hashlib.sha1(SCRIPT).hexdigest().encode()
QUOTA = (RESOURCES / "redis-lua/diagnosticQuota.lua").read_bytes()
QUOTA_DIGEST = hashlib.sha1(QUOTA).hexdigest().encode()
# Synthetic transparent PNG, used for both local files and the binary catalog field.
ICON = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNgYAAAAAMAASsJTYQAAAAASUVORK5CYII=")


def clean_env(directory):
    return dict(PATH=os.environ["PATH"], HOME=str(directory), LANG="en_US.UTF-8",
                TMPDIR=str(directory), MONGOSH_DISABLE_TELEMETRY="1")


def mongo(directory, run, action, share="", auth=None):
    env = dict(clean_env(directory), PARITY_RUN=run, PARITY_ACTION=action, PARITY_SHARE=share,
               PARITY_RESOURCES=str(RESOURCES), PARITY_ICON=base64.b64encode(ICON).decode())
    if auth:
        env["PARITY_AUTH"] = json.dumps(auth)
        if auth.get("inventory") or auth.get("operator"):
            env["PARITY_RESOURCES"] = str(directory / "BOOT-INF/classes")
    result = subprocess.run(["mongosh", "--quiet", "--norc",
                             f"mongodb://{HOST}:27017/admin?directConnection=true&serverSelectionTimeoutMS=4000",
                             "--file", HERE / "fixtures.js"], env=env, capture_output=True,
                            start_new_session=True, timeout=90)
    if result.returncode:
        seed = re.search(rb"Error: seed ([a-z_]+) (\d+)", result.stderr)
        if seed:
            raise RuntimeError(f"Mongo {action} seed {seed[1].decode()} code {seed[2].decode()}")
        raise RuntimeError(f"Mongo {action} failed ({result.stderr.split(b':')[0][:50]!r})")
    return json.loads(result.stdout)


def redis(number, *args):
    if not 1 <= number <= 12:
        raise ValueError("Redis DB out of range")
    return int(subprocess.check_output(["redis-cli", "-h", HOST, "-n", str(number), "--raw", *args],
                                       env={"PATH": os.environ["PATH"]}, timeout=5))


def select_empty():
    chosen = []
    for number in range(12, 0, -1):
        if redis(number, "DBSIZE") == 0:
            chosen.append(number)
            if len(chosen) == 2:
                return chosen
    raise RuntimeError("需要两个空 Redis DB")


def frame(args):
    return b"*%d\r\n" % len(args) + b"".join(b"$%d\r\n" % len(a) + a + b"\r\n" for a in args)


def request(stream):
    size = stream.readline(64)
    if not size:
        return None
    if not size.startswith(b"*") or not 0 < int(size[1:]) <= 32:
        raise ValueError()
    args = []
    for _ in range(int(size[1:])):
        length = stream.readline(64)
        if not length.startswith(b"$") or not 0 <= int(length[1:]) <= 65536:
            raise ValueError()
        args.append(stream.read(int(length[1:])))
        if stream.read(2) != b"\r\n":
            raise ValueError()
    return args


class Relay(socketserver.StreamRequestHandler):
    def handle(self):
        with socket.create_connection((HOST, 6379), timeout=5) as upstream:
            upstream.sendall(frame([b"SELECT", self.server.db]))
            if upstream.recv(5, socket.MSG_WAITALL) != b"+OK\r\n":
                return
            upstream.settimeout(None)

            def replies():
                try:
                    while chunk := upstream.recv(65536):
                        self.request.sendall(chunk)
                except OSError:
                    pass

            worker = threading.Thread(target=replies, daemon=True)
            worker.start()
            try:
                while args := request(self.rfile):
                    self.server.isolate(args)
                    upstream.sendall(frame(args))
            except ValueError:
                self.server.rejected = True
            except OSError:
                pass
            finally:
                upstream.shutdown(socket.SHUT_RDWR)
                worker.join(timeout=1)


class Cache(socketserver.ThreadingTCPServer):
    """Observe only keys supplied by our clients, never enumerate the selected DB."""
    daemon_threads = True

    def __init__(self, run, number):
        if not 1 <= number <= 12 or not re.fullmatch("[0-9a-f]{24}", run):
            raise ValueError("invalid isolated Redis target")
        super().__init__((HOST, 0), Relay)
        self.number = number
        self.db = str(number).encode()
        self.prefix = f"parity:{run}:".encode()
        self.keys = set()
        self.events = []
        self.rejected = False
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def isolate(self, args):
        command = args[0].upper()
        if command in (b"PING", b"HELLO", b"QUIT", b"INFO") or (
            command == b"CLIENT" and len(args) >= 2 and args[1].upper() in (b"SETINFO", b"SETNAME")
        ) or (command == b"SELECT" and args[1:] == [self.db]):
            return
        if command == b"SCRIPT" and len(args) == 3 and args[1].upper() == b"LOAD" and args[2] in (SCRIPT, QUOTA):
            return
        if (command in (b"EVAL", b"EVALSHA") and len(args) == 11 and args[2] == b"2"
                and args[1] == (QUOTA if command == b"EVAL" else QUOTA_DIGEST)):
            first, second = args[3:5]
            now = int(time.time())
            day = time.strftime("%Y-%m-%d", time.gmtime(now)).encode()
            ttl = int(args[10])
            if not 1 <= ttl <= 86400 or abs(ttl - (86400 - now % 86400)) > 2:
                raise ValueError()
            root = b"diag:account:parity:sample:" + day
            if (first, second) == (b"diag:user:parity:minute", b"diag:user:parity:" + day):
                if args[5:10] != [b"6", b"1", b"60", b"100", b"1"]:
                    raise ValueError()
            elif (first, second) == (root + b":packets", root + b":images"):
                if (args[5:9] != [b"30", b"1", args[10], b"20971520"]
                        or not args[9].isdigit() or int(args[9]) > 2 * 1024 * 1024):
                    raise ValueError()
            else:
                raise ValueError()
            self.events.append((command, first, args[9]))
            for index in (3, 4):
                self.keys.add(args[index])
                args[index] = self.prefix + args[index]
            return
        # Sessions and JWT generations live in Mongo. Login uses the same one-key
        # window script for both counters, then TTL on overflow or DEL on success.
        if (command in (b"EVAL", b"EVALSHA") and len(args) == 5 and args[2] == b"1"
                and args[1] == (SCRIPT if command == b"EVAL" else DIGEST)
                and args[4].isdigit()):
            index = 3
        elif command in (b"TTL", b"PTTL", b"DEL") and len(args) == 2:
            index = 1
        else:
            raise ValueError()
        key = args[index]
        if not (index == 3 and key.startswith(b"access-limit:") or
                re.fullmatch(b"auth-attempt:login:[a-f0-9]{64}", key)):
            raise ValueError()
        self.keys.add(key)
        self.events.append((command, key, args[4] if index == 3 else None))
        args[index] = self.prefix + key

    def cleanup(self):
        self.shutdown()
        self.server_close()
        if self.keys:
            redis(self.number, "DEL", *(self.prefix + key for key in self.keys))
        return redis(self.number, "DBSIZE")


def prepare_jar(directory):
    jars = [p for p in (BACKEND / "build/libs").glob("*.jar") if not p.name.endswith("-plain.jar")]
    if len(jars) != 1:
        raise RuntimeError("需要唯一的 bootJar")
    with zipfile.ZipFile(jars[0]) as jar:
        for file in jar.namelist():
            if file.startswith(("BOOT-INF/lib/", "BOOT-INF/classes/")):
                jar.extract(file, directory)
    boot = directory / "BOOT-INF"
    return ["java", "-cp", os.pathsep.join([str(boot / "classes"), str(boot / "lib/*")]),
            str(HERE / "ParityLauncher.java")]


def documents(root):
    at = "2025-01-01T00:00:00Z"
    text = "# 使用说明\n合成文档 & 测试"
    data = dict(approved=True, site="parity", contact="@".join(["parity", "example.com"]),
                required_at=at, documents=[])
    for kind in ("S", "P"):
        row = dict(kind=kind, id="v1", generation=1, published_at=at, effective_at=at,
                   summary="测试值", sha256=hashlib.sha256(text.encode()).hexdigest(), text=text)
        if kind == "P":
            row["purposes"] = dict(sharing=1, tools=1, feedbackDevice=1)
        data["documents"].append(row)
    content = json.dumps(data).encode()
    digest = hashlib.sha256(content).hexdigest()
    folder = root / "shared/documents"
    folder.mkdir(parents=True)
    (folder / f"{digest}.json").write_bytes(content)
    return digest


def launch(root, side, command, run, cache, secrets_env, port):
    work = root / side
    work.mkdir(exist_ok=True)
    for name in ("media", "avatar", "portraits", "xinzhi"):
        file = work / "data" / name / "sample.png"
        file.parent.mkdir(parents=True)
        file.write_bytes(ICON)
        os.utime(file, (1735689600, 1735689600))
    env = dict(clean_env(work), **secrets_env)
    if "YUANHUB_DOCUMENTS_SHA256" not in env:
        env["YUANHUB_DOCUMENTS_SHA256"] = documents(work)
    uri = f"mongodb://{HOST}:27017/parity_{run}_{side}_"
    config = {
        "server.address": HOST, "server.port": port, "management.server.port": port,
        "spring.profiles.active": "local", "spring.data.mongodb.uri": uri + "maa?directConnection=true",
        "share.mongo.hub-uri": uri + "hub?directConnection=true",
        "spring.data.redis.host": HOST, "spring.data.redis.port": cache.server_address[1],
        "spring.data.redis.database": cache.number, "debug.email.no-send": True,
        "share.email.provider": "smtp", "share.media.cos.enabled": False,
        "share.media.cos.contribution-direct-upload": False, "share.scheduling.enabled": False,
        "share.battle-panel.enabled": False, "share.info.public-base-url": "http://localhost",
    }
    if secrets_env.get("PARITY_SUITE") == "sse":
        config["share.scheduling.enabled"] = True
    if secrets_env.get("PARITY_SUITE") in ("beta", "sse"):
        # Cross-reads must observe the exchanged BSON, including negative enrollment lookups.
        config["share.perf.beta-cache-ttl-seconds"] = 0
    if secrets_env.get("PARITY_SUITE") == "drafts":
        enabled = not secrets_env.get("PARITY_PANEL_OFF")
        config["share.battle-panel.enabled"] = enabled
        config["spring.data.mongodb.auto-index-creation"] = enabled
        config["share.battle-panel.rules"] = "absent-rules"
        config["share.battle-panel.engine"] = "absent-engine"
    if secrets_env.get("PARITY_SUITE") == "recruitment":
        config["share.openapi.yuanassist-recruitment-sync-write"] = True
        if secrets_env.get("PARITY_LEGACY"):
            config["share.openapi.yuanassist-recruitment-sync-actions"] = "none"
    if "YUANHUB_JAR" in secrets_env:
        config["share.info.domain"] = "example.com"
    with (work / "startup.log").open("wb") as log:
        return subprocess.Popen([*command, *(f"--{k}={str(v).lower() if isinstance(v, bool) else v}"
                                              for k, v in config.items())],
                                cwd=work, env=env, start_new_session=True, stdout=log, stderr=log)


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=35)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()

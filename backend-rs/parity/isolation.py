"""Local-only isolation. No enumeration, unowned key reads or global cleanup."""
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

    def __init__(self, run, number, handler=Relay):
        if not 1 <= number <= 12 or not re.fullmatch("[0-9a-f]{24}", run):
            raise ValueError("invalid isolated Redis target")
        super().__init__((HOST, 0), handler)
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
            if (first, second) in ((b"diag:user:parity:minute", b"diag:user:parity:" + day),
                                   (b"diag:user:second:minute", b"diag:user:second:" + day)):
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


# X1 uses a synchronous relay so a synthetic failure occupies exactly one reply
# in a pipeline. Never flush the server's shared script cache.
CONSUME = (RESOURCES / "redis-lua/consumeEmailCode.lua").read_bytes()
REMOVE = (RESOURCES / "redis-lua/removeKVIfEquals.lua").read_bytes()
LUA = {hashlib.sha1(s).hexdigest().encode(): s for s in (SCRIPT, QUOTA, CONSUME, REMOVE)}
REMOVE_KEY = b"x1:remove"


def response(stream):
    """Read exactly one RESP2/3 reply, preserving the original wire type."""
    line = stream.readline(65536)
    if not line.endswith(b"\r\n"):
        raise OSError("incomplete Redis response")
    kind = line[:1]
    if kind in (b"$", b"!", b"=") and int(line[1:]) >= 0:
        return line + stream.read(int(line[1:]) + 2)
    if kind in (b"*", b"%", b"~", b">"):
        return line + b"".join(response(stream) for _ in range(int(line[1:]) * (2 if kind == b"%" else 1)))
    return line


class RedisRelay(socketserver.StreamRequestHandler):
    def handle(self):
        cache = self.server
        cmd, args = b"SELECT", []
        try:
            with socket.create_connection((HOST, 6379), timeout=5) as upstream, upstream.makefile("rb") as source:
                upstream.sendall(frame([b"SELECT", cache.db]))
                if response(source) != b"+OK\r\n":
                    raise ValueError()
                while args := request(self.rfile):
                    cmd = args[0].upper()
                    script = args[1] if cmd == b"EVALSHA" else (
                        hashlib.sha1(args[1] if cmd == b"EVAL" else args[2]).hexdigest().encode()
                        if cmd in (b"EVAL", b"SCRIPT") else None)
                    key = args[3] if cmd in (b"EVAL", b"EVALSHA") else args[1] if len(args)>1 else None
                    cache.isolate(args)
                    fault = cache.inject(cmd, key, script, args)
                    if fault == "disconnect":
                        return
                    if fault == "timeout":
                        time.sleep(1.5)
                    if fault:
                        reply = b"-NOSCRIPT missing\r\n" if fault == "miss" else b"-ERR isolated failure\r\n"
                    else:
                        upstream.sendall(frame(args))
                        reply = response(source)
                    if cmd in (b"EXPIRE", b"PEXPIRE") and reply == b":1\r\n":
                        cache.expirations.append(time.monotonic())
                    if key == b"diag:user:x1:minute" and reply == b":0\r\n":
                        cache.created.setdefault(key, time.monotonic())
                        cache.created[args[4].removeprefix(cache.prefix)] = time.monotonic()
                    if script:
                        if cmd == b"SCRIPT" and reply != b"$40\r\n" + script + b"\r\n":
                            raise ValueError()
                        cache.lua.append((script, cmd, reply.strip()))
                    self.request.sendall(reply)
        except (ValueError, IndexError):
            cache.rejected = True
            print("Redis rejected", cmd.decode("ascii","replace")[:16], len(args or ()), flush=True)
        except OSError:
            pass


class RedisCache(Cache):
    def __init__(self, run, number):
        self.lua, self.injected, self.commands = [], [], set()
        self.missing = set(LUA)
        self.fault = None
        self.fail_flush = True
        self.created, self.expirations = {}, []
        super().__init__(run, number, RedisRelay)

    def inject(self, cmd, key, script, args):
        self.commands.add(cmd)
        if self.fault == "health" and cmd in (b"PING", b"INFO"):
            self.injected.append(cmd)
            return "error"
        if cmd == b"EVALSHA" and script in self.missing:
            self.missing.remove(script)
            return "miss"
        if self.fail_flush and ((cmd == b"HINCRBY" and args[2] == b"2.0.0-beta.4")
                                or cmd in (b"EXPIRE", b"PEXPIRE")):
            self.injected.append(cmd)
            return "error"
        if self.fault and (cmd, key) == self.fault[:2]:
            self.injected.append(cmd)
            return self.fault[2]

    def isolate(self, args):
        cmd = args[0].upper()
        if cmd == b"SCRIPT" and len(args) == 3 and args[1].upper() == b"LOAD" and args[2] in LUA.values():
            return
        if (cmd in (b"EVAL", b"EVALSHA") and len(args) == 11 and args[2:4] == [b"2", b"diag:user:x1:minute"]
                and args[1] == (QUOTA if cmd == b"EVAL" else QUOTA_DIGEST)
                and args[5:10] == [b"6", b"1", b"60", b"100", b"1"]
                and (args[4],args[10]) in ((b"diag:user:x1:2026-01-01",b"1"), (b"diag:user:x1:2026-01-02",b"86400"))):
            for index in (3,4):
                self.keys.add(args[index])
                args[index] = self.prefix + args[index]
            return
        if cmd in (b"EVAL", b"EVALSHA") and len(args) == 5 and args[2] == b"1":
            script = args[1] if cmd == b"EVAL" else LUA.get(args[1])
            if script == SCRIPT:
                if re.fullmatch(rb"auth-attempt:code:[a-f0-9]{64}", args[3]) and args[4] == b"120":
                    self.keys.add(args[3])
                    self.events.append((cmd, args[3], args[4]))
                    args[3] = self.prefix + args[3]
                    return
                return super().isolate(args)
            index = 3
            valid = (script == CONSUME and re.fullmatch(rb"email-code:(?:RESET_PASSWORD|REGISTER):[a-f0-9]{64}", args[3])
                     and re.fullmatch(rb"[A-Z0-9]{6}", args[4])) or (
                     script == REMOVE and args[3] == REMOVE_KEY and args[4] in (b'"match"', b'"other"'))
        elif cmd in (b"SET", b"SETEX", b"PSETEX"):
            index = 1
            key = args[1]
            if cmd == b"SET":
                value = args[2]
                options = [a.upper() for a in args[3:]]
                nx = b"NX" in options
                if nx:
                    options.remove(b"NX")
            else:
                _, _, ttl, value = args
                options, nx = [cmd[:-5] + b"EX", ttl], False
            if re.fullmatch(rb"auth-attempt:delivery:(?:RESET_PASSWORD|REGISTER):[a-f0-9]{64}", key):
                valid = nx and value == b"1" and options in ([b"EX",b"60"], [b"PX",b"60000"])
            elif re.fullmatch(rb"email-code:(?:RESET_PASSWORD|REGISTER):[a-f0-9]{64}", key):
                valid = not nx and re.fullmatch(rb"5:[A-Z0-9]{6}", value) and options in (
                    [b"EX",b"600"], [b"PX",b"600000"])
            else:
                valid = key == REMOVE_KEY and value == b'"match"' and options in ([b"EX",b"60"], [b"PX",b"60000"])
        elif cmd in (b"PTTL", b"TTL") and len(args) == 2 and re.fullmatch(rb"auth-attempt:code:[a-f0-9]{64}",args[1]):
            index, valid = 1, True
        elif cmd in (b"HEXISTS", b"HLEN", b"HINCRBY", b"HGETALL", b"EXPIRE", b"PEXPIRE"):
            index = 1
            days = version_keys()
            valid = (cmd == b"HGETALL" and len(args) == 2 and args[1] in days) or (
                args[1] == days[-1] and (
                    (cmd == b"HLEN" and len(args) == 2)
                    or (cmd, args[2:]) in ((b"EXPIRE",[b"691200"]), (b"PEXPIRE",[b"691200000"]))
                    or (cmd in (b"HEXISTS",b"HINCRBY") and re.fullmatch(rb"[a-zA-Z0-9.-]{1,48}",args[2])
                        and (args[3:] == [] if cmd == b"HEXISTS" else len(args)==4 and args[3].isdigit()))))
        else:
            return super().isolate(args)
        if not valid:
            raise ValueError()
        key = args[index]
        self.keys.add(key)
        self.events.append((cmd, key, None))
        args[index] = self.prefix + key

    def probe(self, key, command, *values):
        """Fixture-only operations, never available to the application sockets."""
        if key not in self.keys or not (
            command in (b"GET", b"TYPE", b"PTTL", b"HGETALL") and not values
            or command == b"PEXPIRE" and values == (b"100",)
            or command == b"SET" and len(values) == 2 and values[0].isdigit() and values[1] == b"KEEPTTL"
        ):
            raise ValueError("unregistered Redis probe")
        with socket.create_connection((HOST, 6379), timeout=5) as conn, conn.makefile("rb") as source:
            conn.sendall(frame([b"SELECT", self.db]))
            if response(source) != b"+OK\r\n":
                raise RuntimeError("isolated SELECT failed")
            conn.sendall(frame([command, self.prefix + key, *values]))
            reply = response(source)
            if reply.startswith(b"-"):
                raise RuntimeError("Redis probe failed")
            return reply


def version_keys():
    now = time.time() + 8 * 3600
    return [b"yuanhub:client-version:" + time.strftime("%Y%m%d",time.gmtime(now-i*86400)).encode()
            for i in reversed(range(7))]


def prepare_jar(directory, kotlin_jar=None):
    jars = [kotlin_jar] if kotlin_jar else [
        p for p in (BACKEND / "build/libs").glob("*.jar") if not p.name.endswith("-plain.jar")]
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


def launch(root, side, command, run, cache, secrets_env, port, smtp=None, *, runtime=None, management=None,
           replay_prefix=None, docker_name=None):
    work = root / side
    work.mkdir(exist_ok=True)
    for name in ("media", "avatar", "portraits", "xinzhi"):
        file = work / "data" / name / "sample.png"
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(ICON)
        os.utime(file, (1735689600, 1735689600))
    env = dict(clean_env(work), **secrets_env)
    if "YUANHUB_DOCUMENTS_SHA256" not in env:
        env["YUANHUB_DOCUMENTS_SHA256"] = documents(work)
    host = "host.docker.internal" if docker_name else HOST
    uri = f"mongodb://{host}:27017/parity_{run}_{side}_"
    if replay_prefix is not None:
        if (not re.fullmatch(r"replay_[0-9a-f]{12}_", replay_prefix) or side not in ("kt", "rs")
                or env.get("PARITY_SUITE") != "realdata" or runtime or smtp):
            raise ValueError("invalid replay target")
        uri = f"mongodb://{HOST}:27017/{replay_prefix}{side}_"
    config = {
        "server.address": "0.0.0.0" if docker_name else HOST, "server.port": port, "management.server.port": port,
        "spring.profiles.active": "local", "spring.data.mongodb.uri": uri + "maa?directConnection=true",
        "share.mongo.hub-uri": uri + "hub?directConnection=true",
        "spring.data.redis.host": host, "spring.data.redis.port": cache.server_address[1],
        "spring.data.redis.database": cache.number, "debug.email.no-send": True,
        "share.email.provider": "smtp", "share.media.cos.enabled": False,
        "share.media.cos.contribution-direct-upload": False, "share.scheduling.enabled": False,
        "share.battle-panel.enabled": False, "share.info.public-base-url": "http://localhost",
    }
    if management is not None:
        config.update({"management.server.port": management, "management.server.address": HOST})
    if runtime:
        peer = side in ("kt-peer", "rs-peer")
        if not re.fullmatch(r"(kt|rs)(-peer)?", side) or not re.fullmatch("[0-9a-f]{24}", run):
            raise ValueError("invalid runtime database")
        scheduled = not peer and secrets_env.get("PARITY_SUITE") == "runtime"
        if peer and secrets_env.get("PARITY_SUITE") == "runtime":
            env["YUANHUB_FEATURE_ONLINE_SHARE"] = "structured"
        proxy, management = runtime
        host, target = proxy.server_address
        if host != HOST:
            raise ValueError("non-local proxy")
        uri = f"mongodb://{HOST}:{target}/parity_{run}_{side.split('-')[0]}_"
        options = "?directConnection=true&serverSelectionTimeoutMS=2000"
        if secrets_env.get("PARITY_SUITE") == "runtime" and peer:
            env["PARITY_SUITE"] = "runtime-peer"
        env["SHARE_SCHEDULING_ENABLED"] = str(scheduled).lower()
        config.update({"spring.data.mongodb.uri": uri+"maa"+options, "share.mongo.hub-uri": uri+"hub"+options,
                       "share.scheduling.enabled": scheduled, "management.server.port": management,
                       "management.server.address": HOST, "spring.data.redis.timeout": "500ms",
                       "share.battle-panel.enabled": True, "share.battle-panel.rules": "absent-rules",
                       "share.battle-panel.engine": "absent-engine"})
    if secrets_env.get("PARITY_SUITE") == "matrix":
        config["share.battle-panel.enabled"] = not secrets_env.get("PARITY_PANEL_OFF")
    if secrets_env.get("PARITY_SUITE") == "redis":
        config["spring.data.redis.timeout"] = "500ms"
    if secrets_env.get("PARITY_SUITE") in ("sse", "redis", "rehearsal"):
        config["share.scheduling.enabled"] = True
    if secrets_env.get("PARITY_SUITE") in ("beta", "sse", "boundaries"):
        # Cross-reads must observe the exchanged BSON, including negative enrollment lookups.
        config["share.perf.beta-cache-ttl-seconds"] = 0
    if secrets_env.get("PARITY_SUITE") == "mail":
        if smtp is None or smtp.server_address[0] != HOST or not smtp.server_address[1]:
            raise RuntimeError("loopback SMTP required")
        account = {"host": HOST, "port": smtp.server_address[1], "from": "sender@example.com",
                   "user": "", "pass": "", "ssl": False, "starttls": False}
        env["SPRING_APPLICATION_JSON"] = json.dumps({"share": {"mails": [account]}})
        config["debug.email.no-send"] = False
    if secrets_env.get("PARITY_SUITE") == "rules":
        config["share.battle-panel.enabled"] = True
        config["share.battle-panel.rules"] = str(root/"rules/battle.json")
        config["share.battle-panel.engine"] = str(root/"rules/absent-engine")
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
    if "YUANHUB_JAR" in secrets_env or "YUANHUB_BINARY" in secrets_env:
        config["share.info.domain"] = "example.com"
    if docker_name:
        if (side not in ("kt", "rs") or not re.fullmatch("[0-9a-f]{24}", run)
                or env.get("PARITY_SUITE") != "sse" or runtime or replay_prefix or smtp or management):
            raise ValueError("invalid container benchmark")
        # Only pass fixture settings into the container. Keep values out of command lines.
        settings = dict(secrets_env, YUANHUB_DOCUMENTS_SHA256=env["YUANHUB_DOCUMENTS_SHA256"])
        command = ["docker", "run", "--rm", "--pull=never", "--name", docker_name,
                   "--cpus=2", "--memory=3700m", "-p", f"{HOST}:{port}:{port}",
                   "-v", f"{work}:/work", "-w", "/work", "--user", f"{os.getuid()}:{os.getgid()}",
                   *(f"--env={key}" for key in settings), *command]
        env = dict(os.environ, **settings)
    if replay_prefix is not None:
        # Consume process diagnostics in memory. Never write application logs for real rows.
        config["logging.file.name"] = ""
        return subprocess.Popen([*command, *(f"--{k}={str(v).lower() if isinstance(v, bool) else v}"
                                              for k, v in config.items())],
                                cwd=work, env=env, start_new_session=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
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

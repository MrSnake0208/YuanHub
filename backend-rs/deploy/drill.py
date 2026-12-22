"""Inside the disposable systemd container started by drill.sh only."""
import base64
import hashlib
import http.client
import json
import os
from pathlib import Path
import platform
import runpy
import secrets
import shutil
import subprocess
import sys
import sysconfig
import tarfile
import threading
import time
from types import SimpleNamespace

import bcrypt

D = Path("/drill")
assert Path(__file__) == D / "drill.py" and Path("/.dockerenv").exists() and Path("/proc/1/comm").read_text().strip() == "systemd"
u = SimpleNamespace(**runpy.run_path(str(D / "upgrade.py")))
g, run, sha = u.GUARD, u.run, u.GUARD.sha
root = Path("/srv/drill")
etc = Path("/etc/systemd/system")
runtime = Path("/run/systemd/system")
entry = str(u.LIB / "upgrade.py")
url = "https://127.0.0.1"
base = "http://127.0.0.1"
deploy = dict(BACKEND_ROOT=str(root), BACKEND_URL=url, DEPLOY_USER="drilldeploy", RUN_USER="drillrun")
config = "YUANHUB_FEATURE_PRESET=core\nYUANHUB_FEATURE_EXTERNAL_ANALYSIS="
old = "v0.1.99"
stores = "fixture-store.service fixture-cache.service"
mounts = f"{root} /srv/fixture-store"
dependencies = etc / "yuanhub-rust@.service.d/40-dependencies.conf"
legacy_slots = {base_dir / (u.unit(slot) + ".d/80-legacy-slot.conf"): slot
                for base_dir, slot in ((etc, "blue"), (runtime, "blue"), (runtime, "green"))}


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, sort_keys=True) if isinstance(data, dict) else data)


def env(path, values):
    save(path, "".join(f"{k}={v}\n" for k, v in values.items()))


def package(version, mode, compatible=True):
    folder = D / version / "yuanhub-rust"
    model = folder / u.MODEL
    save(model, "offline fixture")
    portrait = model.parent.parent
    save(portrait / "normalize.py", f'MODEL_SHA256 = "{sha(model)}"\n')
    save(portrait / "requirements.txt", "# fixture\n")
    save(portrait / "config.json", dict(references=[]))
    binary = folder / "yuanhub-server"
    shutil.copyfile("/yuanhub-server" if mode == "real" else D / "drill-stub.py", binary)
    tsv = folder / "feature-settings.tsv"
    shutil.copyfile(D / tsv.name, tsv)
    doc = dict(schemaVersion=1, commit=(D / "commit").read_text(), version=version, productVersion=mode,
               platform=dict(target=platform.machine() + "-unknown-linux-gnu", runtime=u.RUNTIME),
               build=dict(runId="1", attempt=1, builtAt="2026-01-01T00:00:00Z", cargoFeatures=[]),
               features=dict(file=tsv.name, sha256=sha(tsv)), binaries=[dict(name=binary.name,
               bytes=binary.stat().st_size, sha256=sha(binary))], resources=[])
    for path in portrait.rglob("*"):
        if path.is_file():
            item = dict(path=str(path.relative_to(folder)), bytes=path.stat().st_size, sha256=sha(path))
            if path == model and version != old:
                item["source"] = "installed"
            doc["resources"].append(item)
    if version != old:
        doc["dataCompatible"] = compatible
        model.unlink()
    manifest = folder / "build-manifest.json"
    save(manifest, doc)
    if version == old:
        binary.chmod(0o550)
        folder.rename(root / "rust-releases" / old)
        return sha(root / "rust-releases" / old / manifest.name)
    archive = folder.parent / "package.tar.gz"
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(folder, arcname="yuanhub-rust")
    return ["--version", version, "--manifest", sha(manifest), "--commit", doc["commit"], "--product", mode,
            "--run", "1", "--attempt", "1", "--archive", sha(archive)]


def setup(commit):
    save(D / "commit", commit)
    for name in ("shared/state", "shared/bin", "logs", "data", "history/initial", "state", "rust-slots",
                 "rust-releases", "nginx", "releases/standby"):
        (root / name).mkdir(parents=True)
    digest = package(old, "initial")
    initial = root / "history/initial"
    save(initial / "features.env", config + "false\n")
    (root / "state/features-managed").symlink_to(initial)
    (root / "shared/features.env").symlink_to(root / "state/features-managed/features.env")
    inputs = g.read_env(initial / "features.env", "features")
    share = dict(epoch=2, operator=1, star=2, locked=False, operator_mode="disabled", star_mode="disabled")
    save(initial / "feature-config.json", dict(config=g.resolve("controlled", inputs),
         manifest=(D / "feature-settings.tsv").read_text().splitlines(), share_state=share))
    epoch = root / "shared/state/share-content-epoch"
    save(epoch, share)
    save(epoch.with_name("share-content.sha256"), sha(epoch))
    epoch.with_name("share-content.lock").touch()
    cache = root / "state/portrait-runtime"
    python = cache / "venv.local/bin/python"
    save(python, '#!/bin/sh\n[ "$*" = "-I -B -c import PIL, numpy, onnxruntime" ]\n')
    python.chmod(0o550)
    abi = (sys.executable, sys.version, sysconfig.get_platform(), sysconfig.get_config_var("SOABI"))
    key = hashlib.sha256(repr(abi).encode() + b"\0# fixture\n").hexdigest()
    (cache / ("env-" + key)).symlink_to(python.parent.parent)
    (root / "rust-releases" / old / "portrait-normalizer/.venv").symlink_to(python.parent.parent)
    at, text = "2025-01-01T00:00:00Z", "# 测试说明"
    docs = dict(approved=True, site="drill", contact="drill@example.com", required_at="2099-01-01T00:00:00Z",
                documents=[dict(kind=k, id="v1", generation=1, published_at=at, effective_at=at,
                summary="测试", sha256=hashlib.sha256(text.encode()).hexdigest(), text=text) for k in ("S", "P")])
    docs["documents"][1]["purposes"] = dict(sharing=1, tools=1, feedbackDevice=1)
    payload = json.dumps(docs)
    pin = hashlib.sha256(payload.encode()).hexdigest()
    save(root / "shared/documents" / (pin + ".json"), payload)
    env(root / "shared/backend.env", dict(YUANHUB_INSTANCE_PROFILE="controlled", YUANHUB_DOCUMENTS_SHA256=pin,
        YUANHUB_RELEASE_METADATA_TOKEN=secrets.token_hex(32), SPRING_PROFILES_ACTIVE="prod",
        YUANHUB_OPENAPI_STORAGE_KEY=base64.b64encode(secrets.token_bytes(32)).decode(),
        SHARE_JWT_SECRET=secrets.token_hex(48), SPRING_DATA_REDIS_HOST="cache", SPRING_DATA_REDIS_DATABASE="9",
        SPRING_DATA_MONGODB_URI="mongodb://mongo:27017/drill_identity?replicaSet=rs0",
        SHARE_MONGO_HUB_URI="mongodb://mongo:27017/drill_hub?replicaSet=rs0", SHARE_COS_CONTRIBUTION_DIRECT_UPLOAD="false"))
    save(root / "state/active-slot", "blue\n")
    save(root / "state/rust-selected", u.selection("blue", digest) + "\n")
    (root / "state/feature-deploy.lock").touch()
    save(root / "nginx/active.conf", u.upstream(8080))
    shutil.copyfile(D / "feature-guard.py", root / "shared/bin/rust-feature-guard.py")
    for slot in g.SLOTS:
        env(root / f"rust-slots/{slot}.env", g.slot_env(root, slot, dict(version=old, productVersion="initial"), digest))
        env(root / f"rust-slots/{slot}.features.env", inputs)
    run("chown", "-R", "drilldeploy:drillrun", root)
    run("chown", "-R", "root:root", root / "shared/bin")
    for name in ("logs", "data"):
        run("chown", "drillrun:drillrun", root / name)
    for path in [root, *root.rglob("*")]:
        if not path.is_symlink() and not path.is_relative_to(root / "shared/bin"):
            path.chmod(0o2750 if path.is_dir() else 0o550 if os.access(path, os.X_OK) else 0o440)
    for kind, filename in (("rust", "yuanhub-backend@.service"), ("backend", "kotlin.service")):
        template = (D / filename).read_text()
        for k, v in dict(RUN_USER="drillrun", RUN_GROUP="drillrun", BACKEND_PATH=str(root),
                         PYTHON_EXECUTABLE="/usr/bin/python3", ENV_EXECUTABLE="/usr/bin/env").items():
            template = template.replace("__" + k + "__", v)
        save(etc / f"yuanhub-{kind}@.service", template)
    cert = Path("/usr/local/share/ca-certificates/drill.crt")
    run("openssl", "req", "-x509", "-nodes", "-newkey", "rsa:2048", "-days", "1", "-subj", "/CN=localhost",
        "-addext", "subjectAltName=IP:127.0.0.1", "-keyout", "/drill/server.key", "-out", cert, stderr=subprocess.DEVNULL)
    run("update-ca-certificates")
    save(Path("/etc/nginx/conf.d/drill.conf"), f"""
upstream drill {{ include {root}/nginx/active.conf; }}
server {{
    listen 80;
    listen 443 ssl;
    ssl_certificate {cert};
    ssl_certificate_key /drill/server.key;
    location / {{ proxy_set_header X-Drill yes; proxy_pass http://drill; }}
}}
""")
    run("systemctl", "daemon-reload")
    run("systemctl", "reload", "nginx")
    run("systemctl", "enable", "--now", u.unit("blue"))
    u.wait_for(lambda: u.request(url, "/version")[0] == 200, 10, "初始槽异常")
    for kind in ("rust", "backend"):
        save(etc / f"yuanhub-{kind}@.service.d/10-offline-freeze.conf",
             "[Unit]\nConditionPathExists=/run/allow-cutover\n")
    Path("/srv/fixture-store").mkdir()
    for service in stores.split():
        save(etc / service, "[Service]\nType=oneshot\nExecStart=/usr/bin/true\nRemainAfterExit=yes\n")
    for path, slot in legacy_slots.items():
        deps = f"[Unit]\nAfter={stores}\nWants={stores}\nRequiresMountsFor={mounts}\n" if path.is_relative_to(etc) else ""
        save(path, deps + f"[Unit]\nConditionPathExists=\nConditionPathExists={root}/state/rust-selected\n"
             f'[Service]\nExecCondition=/usr/bin/grep -Fxq "rust-{slot} {digest}" state/rust-selected\n')
    save(runtime / (u.unit("green") + ".d/90-yuanhub-candidate.conf"), "[Service]\nRestart=no\n")
    run("systemctl", "daemon-reload")


def seed():
    password = secrets.token_hex(16)
    token = "yhi_" + secrets.token_urlsafe(32)
    save(D / "auth", dict(password=password, token=token))
    (D / "auth").chmod(0o600)
    pw = bcrypt.hashpw(password.encode(), bcrypt.gensalt(5)).decode()
    digest = hashlib.sha256(token.encode()).hexdigest()
    print(f"""
const hub=db.getSiblingDB("drill_hub"), now=new Date();
hub.notifications.insertMany(Array.from({{length:500}},(_,i)=>({{_id:"ntf_drill_"+i,userId:"agent",
 kind:"BETA_GRANTED",title:"fixture",body:"fixture",refType:"BETA",refId:"round_"+i,createdAt:now,events:[]}})));
db.getSiblingDB("drill_identity").maa_user.insertOne({{_id:"agent",userName:"agent",email:"agent@example.com",
 password:"{pw}",status:1,pwdUpdateTime:now}});
hub.admin_role_bindings.insertOne({{_id:"agent",roles:["SUPER_ADMIN"],grantedAt:now,grantedBy:"agent",
 updatedAt:now,updatedBy:"agent",version:Long(0)}});
hub.integration_tokens.insertOne({{_id:"analysis",ownerUserId:"agent",name:"drill",enabled:true,
 tokenHash:"{digest}",scopes:["feedback:read"],createdAt:now}});
""")


def migrate(action):
    print(run("/usr/bin/python3", "-I", D / "install-upgrade.py", action, env={**os.environ, **deploy}))


if __name__ == "__main__" and sys.argv[1] in ("setup", "seed", "migrate"):
    globals()[sys.argv[1]](*sys.argv[2:])
    sys.exit()


def invoke(*args, data=None, ok=True):
    p = subprocess.run([entry, *args], input=data, capture_output=True)
    if (p.returncode == 0) != ok:
        print(p.stderr.decode(), flush=True)
        raise AssertionError(args[0])
    return p.stdout


def prepare(n, mode, compatible=True, corrupt=False):
    version = f"v0.1.{n}"
    args = package(version, mode, compatible)
    data = (D / version / "package.tar.gz").read_bytes()
    invoke("prepare", *args, data=data + b"!" if corrupt else data, ok=not corrupt)
    return args[:4]


def transaction():
    return u.read(u.STATE)


def preview(value):
    return ["--fingerprint", json.loads(invoke("config", data=(config + value + "\n").encode()))["fingerprint"]]


class Monitor:
    def __init__(self):
        self.samples = []
        self.done = False
        self.thread = threading.Thread(target=self.monitor)
        self.thread.start()

    def monitor(self):
        while not self.done:
            try:
                status, retry, _ = u.request(base, "/version")
            except (OSError, http.client.HTTPException):
                status, retry = 0, None
            self.samples.append((time.monotonic(), status, retry))
            time.sleep(0.02)

    def finish(self, name):
        time.sleep(0.05)
        self.done = True
        self.thread.join()
        start, elapsed = None, 0
        for t, code, _ in self.samples:
            if code != 200 and start is None:
                start = t
            if code == 200 and start is not None:
                elapsed += t - start
                start = None
        tx = transaction() if u.STATE.exists() else {}
        steps = dict(tx.get("steps", []))
        drain = steps["complete"] - steps["drain"] if name in ("slow-drain", "real-idle", "real-sse+externalAnalysis") else 0
        failures = sum(code != 200 for _, code, _ in self.samples)
        print(name, tx.get("step"), tx.get("failedAt"), f"failed={failures}/{len(self.samples)} down={elapsed:.3f}s drain={drain:.3f}s", flush=True)
        assert start is None and self.samples[-1][1] == 200
        if name == "incompatible+manual-recovery":
            assert failures and all(code == 200 or (code == 503 and retry == "3") for _, code, retry in self.samples)
        elif name != "kill-old":
            assert not failures


def change(name, args, fail=None):
    previous = json.loads(invoke("probe"))
    pid = u.running(u.unit(previous["slot"]))
    monitor = Monitor()
    try:
        invoke("activate", *args, ok=not fail)
        tx = transaction()
        assert tx["step"] == ("rolled-back" if fail else "complete") and tx.get("failedAt") == fail, tx["step"]
        assert json.loads(invoke("probe")) == (previous if fail else tx["new"])
        status = json.loads(invoke("status"))
        assert status["permit"] is None and status["lastOperation"]["result"] == ("failed" if fail else "success")
        if fail:
            assert u.running(u.unit(previous["slot"])) == pid
        u.exclusive(u.unit(previous["slot"] if fail else tx["new"]["slot"]))
    finally:
        monitor.finish(name)


def interrupted(name, n, mode):
    args = prepare(n, mode)
    previous = json.loads(invoke("probe"))
    service = u.unit(previous["slot"])
    pid = u.running(service)
    monitor = Monitor()
    try:
        proc = subprocess.Popen([entry, "activate", *args, *preview("true")])
        u.wait_for(lambda: transaction()["step"] == "ready", 10, "未进入就绪等待")
        candidate = u.unit(transaction()["new"]["slot"])
        assert u.running(candidate) and u.running(service) == pid
        if name in ("kill-worker", "kill-gap"):
            if name == "kill-gap":
                u.wait_for(lambda: (root / "logs/public-probe").exists(), 5, "未进入公网检查")
            run("systemctl", "kill", "--signal=KILL", u.JOB)
            assert proc.wait(timeout=10) != 0
            status = json.loads(invoke("status"))
            assert status["stalePermit"] and status["snapshot"] == previous["snapshot"]
            assert status["transaction"]["step"] == ("ready" if name == "kill-worker" else "public")
            if name == "kill-gap":
                assert status["upstream"] == u.upstream(8080 + g.SLOTS.index(transaction()["new"]["slot"])).strip()
                preview("true")
            else:
                invoke("rollback")
            assert json.loads(invoke("probe")) == previous and not g.PERMIT.exists()
            u.exclusive(service)
        elif name == "kill-new":
            run("systemctl", "kill", "--signal=KILL", candidate)
            assert proc.wait(timeout=12) != 0 and u.running(service) == pid
            assert json.loads(invoke("probe")) == previous
        elif name == "kill-old":
            run("systemctl", "kill", "--signal=KILL", service)
            u.wait_for(lambda: u.process(service)["ActiveState"] == "active" and u.running(service) != pid,
                       7, "旧槽未按自己的快照重启")
            assert transaction()["step"] == "ready"
            assert proc.wait(timeout=15) == 0 and json.loads(invoke("probe"))["version"] == args[1]
        else:
            proc.kill()
            proc.wait()
            invoke("activate", *args, ok=False)
            u.wait_for(lambda: transaction()["step"] == "complete", 15, "会话断开后没有完成")
            assert json.loads(invoke("probe"))["version"] == args[1]
    finally:
        monitor.finish(name)


def traffic(token):
    done = threading.Event()
    writes, reads, errors = [], [], []
    headers = {"Authorization": "Bearer " + token}

    def requests(writing):
        while not done.is_set():
            conn = http.client.HTTPConnection("127.0.0.1", timeout=4)
            try:
                name = "ntf_drill_" + str(len(writes))
                conn.request("PATCH" if writing else "GET",
                             "/v1/notifications/" + (name + "/read" if writing else "unread-count"), headers=headers)
                res = conn.getresponse()
                data = json.load(res)
                assert res.status == data["status_code"] == 200
                if writing:
                    assert data["data"]["id"] == name and data["data"]["read_at"]
                    writes.append(name)
                else:
                    reads.append(data["data"]["count"])
            except Exception as error:
                errors.append(type(error).__name__)
            finally:
                conn.close()
            time.sleep(0.04)

    threads = [threading.Thread(target=requests, args=(writing,)) for writing in (False, True)]
    for t in threads:
        t.start()
    try:
        time.sleep(0.2)
        change("real-sse+externalAnalysis", [*prepare(113, "real"), *preview("true")])
        time.sleep(0.2)
    finally:
        done.set()
        for t in threads:
            t.join()
    print("authenticated reads", len(reads), "writes", len(writes), "errors", len(errors))
    assert reads and writes and not errors and len(set(writes)) == len(writes)
    save(D / "write-count", str(len(writes)))


def real():
    change("real-normal", prepare(111, "real"))
    change("real-idle", prepare(112, "real"))
    assert json.loads(u.request(url, "/v1/public/config")[2])["data"]["features"]["externalAnalysis"] is False
    auth = u.read(D / "auth")
    conn = http.client.HTTPSConnection("127.0.0.1", timeout=10)
    conn.request("POST", "/user/login", json.dumps(dict(email="agent@example.com", password=auth["password"])),
                 {"Content-Type": "application/json"})
    token = json.load(conn.getresponse())["data"]["token"]
    conn.request("GET", "/v1/notifications/events", headers={"Authorization": "Bearer " + token,
                 "Accept": "text/event-stream"})
    stream = conn.getresponse()
    assert stream.status == 200 and stream.readline().startswith(b"retry:")
    traffic(token)
    assert b":connected" in stream.read()
    conn.close()
    conn = http.client.HTTPSConnection("127.0.0.1", timeout=5)
    conn.request("GET", "/v1/notifications/events", headers={"Authorization": "Bearer " + token,
                 "Accept": "text/event-stream"})
    stream = conn.getresponse()
    assert stream.status == 200 and stream.readline().startswith(b"retry:")
    stream.close()
    conn.close()
    assert json.loads(u.request(url, "/v1/public/config")[2])["data"]["features"]["externalAnalysis"] is True
    conn = http.client.HTTPSConnection("127.0.0.1", timeout=5)
    conn.request("GET", "/open-api/feedback/queue", headers={"Authorization": "Bearer " + auth["token"]})
    response = conn.getresponse()
    assert response.status == 200 and json.load(response)["status_code"] == 200, response.status
    conn.close()
    print("externalAnalysis false -> true, SSE closed, feedback queue 200")
    monitor = Monitor()
    invoke("rollback")
    assert json.loads(invoke("probe"))["version"] == "v0.1.112"
    assert json.loads(u.request(url, "/v1/public/config")[2])["data"]["features"]["externalAnalysis"] is False
    monitor.finish("real-manual-rollback")


def migration():
    pid = u.running(u.unit("blue"))
    original = {path: path.read_bytes() for path in legacy_slots}
    persistent = next(path for path in original if path.is_relative_to(etc))
    source = original[persistent].decode()
    installer = runpy.run_path(str(D / "install-upgrade.py"))
    app = u.Upgrade(dict(root=root, user=deploy["RUN_USER"], deploy=deploy["DEPLOY_USER"], url=url))
    current = app.current()
    for invalid in (source + "ExecStartPost=/usr/bin/true\n", source.replace(stores, "bad%I.service cache.service"),
                    source.replace(stores, "one.service"), source.replace(mounts, f"{root} /srv/../srv"),
                    source.replace("ConditionPathExists=\n", ""), source.replace("rust-selected", "other", 1)):
        save(persistent, invalid)
        try:
            installer["legacy"](app, current)
        except SystemExit:
            continue
        raise AssertionError("accepted invalid legacy directive")
    for path, data in original.items():
        path.write_bytes(data[data.index(b"[Service]"):].replace(b"-Fxq", b"-qx"))
    run("systemctl", "daemon-reload")
    migrate("install")
    assert not dependencies.exists()
    migrate("restore")
    for path, data in original.items():
        path.write_bytes(data)
    run("systemctl", "daemon-reload")
    migrate("install")
    assert u.read(u.HOME / "backup.json")["installed"][str(dependencies)] == sha(dependencies)
    for slot in g.SLOTS:
        effective = u.show(u.unit(slot), "After Wants RequiresMountsFor")
        assert all(set(stores.split()) <= set(effective[key].split()) for key in ("After", "Wants"))
        assert set(mounts.split()) <= set(effective["RequiresMountsFor"].split())
    data = dependencies.read_bytes()
    dependencies.write_bytes(data + b"# changed\n")
    refused = subprocess.run(["/usr/bin/python3", "-I", D / "install-upgrade.py", "restore"],
                             capture_output=True, text=True)
    assert refused.returncode and "现场已变化" in refused.stderr
    dependencies.write_bytes(data)
    migrate("restore")
    assert not dependencies.exists() and all(path.read_bytes() == data for path, data in original.items())
    assert u.running(u.unit("blue")) == pid and u.process(u.unit("green"))["Restart"] == "no"
    migrate("install")
    print("legacy validation, both slots, digest, byte restore and PID OK")


def exercise():
    monitor = Monitor()
    migration()
    monitor.finish("migration+restore")
    monitor = Monitor()
    prepare(100, "normal", corrupt=True)
    assert not (root / "rust-releases/v0.1.100").exists()
    monitor.finish("tamper")
    monitor = Monitor()
    preview("true")
    invoke("activate", "--fingerprint", "sha256:" + "0" * 64, ok=False)
    invoke("config", data=(config + "true\nYUANHUB_FEATURE_ONLINE_SHARE=full\n").encode(), ok=False)
    monitor.finish("bad-fingerprint+share")
    args = prepare(100, "normal")
    assert args == prepare(100, "normal")
    change("normal", args)
    monitor = Monitor()
    invoke("rollback")
    assert json.loads(invoke("probe"))["version"] == old
    monitor.finish("legacy-rollback")
    change("config", preview("true"))
    change("combined", [*prepare(101, "slow"), *preview("false")])
    change("slow-drain", prepare(102, "normal"))
    for n, mode, step in [(103, "exit", "ready"), (104, "mismatch", "version"),
                          (105, "public", "public"), (106, "timeout", "ready")]:
        change(mode, [*prepare(n, mode), *preview("true")], step)
    args = prepare(107, "exit", False)
    monitor = Monitor()
    invoke("activate", *args, ok=False)
    invoke("activate", *args, "--confirm-incompatible", ok=False)
    assert transaction()["step"] == "data-recovery-required"
    u.exclusive()
    invoke("rollback", ok=False)
    invoke("rollback", "--data-restored")
    monitor.finish("incompatible+manual-recovery")
    interrupted("kill-worker", 108, "delay")
    interrupted("kill-gap", 109, "gap")
    interrupted("kill-new", 110, "delay")
    interrupted("disconnect+concurrent", 114, "delay")
    change("reset-config", [*prepare(118, "normal"), *preview("false")])
    interrupted("kill-old", 115, "restart")
    change("reset-before-real", [*prepare(116, "normal"), *preview("false")])
    assert not (root / "rust-releases/v0.1.100").exists() and (root / "releases/standby").is_dir()
    real()


def overlap_boot():
    before = json.loads(invoke("probe"))
    args = prepare(117, "gap")
    (root / "logs/public-probe").unlink(missing_ok=True)
    subprocess.Popen([entry, "activate", *args, *preview("true")], stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL, start_new_session=True)
    u.wait_for(lambda: (root / "logs/public-probe").exists(), 10, "重启前未进入切换窗口")
    assert all(u.running(u.unit(s)) for s in g.SLOTS)
    assert transaction()["step"] == "public" and g.PERMIT.exists()
    save(D / "before-reboot", dict(time=time.time(), active=before))


def reboot():
    before = u.read(D / "before-reboot")
    u.wait_for(lambda: u.request(url, "/version")[0] == 200, 30, "重启未恢复")
    elapsed = time.time() - before["time"]
    assert json.loads(invoke("probe")) == before["active"] and not g.PERMIT.exists()
    assert transaction()["recovered"] and transaction()["step"] == "rolled-back"
    slot = before["active"]["slot"]
    u.exclusive(u.unit(slot))
    u.running(u.unit(slot))
    print(f"reboot {slot} upper-bound={elapsed:.3f}s")


if __name__ == "__main__":
    globals()[sys.argv[1]]()

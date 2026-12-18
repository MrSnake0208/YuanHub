"""X4. Exercise the HEAD guard on this run's private tree, never the host deployment."""
import fcntl
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys

from isolation import BACKEND, HERE, clean_env
from replay import send


def prepare(root, kotlin_jar=None):
    source = root/"guard.py"
    source.write_bytes(subprocess.check_output(["git", "show", "HEAD:backend/deploy/feature-guard.py"], cwd=HERE))
    guard = runpy.run_path(str(source))
    if kotlin_jar is None:
        jar, = [p for p in (BACKEND/"build/libs").glob("*.jar") if not p.name.endswith("-plain.jar")]
    else:
        jar = kotlin_jar.resolve(strict=True)
    for side in ("kt", "rs"):
        work = root/side
        initial = work/"history/initial"
        directory = work/"shared/state"
        for folder in (initial, directory, work/"state", work/"slots"):
            folder.mkdir(parents=True)
        peer = root/(side+"-peer")/"shared"
        peer.mkdir(parents=True)
        (peer/"state").symlink_to(directory)
        (directory/"share-content.lock").touch()
        (work/"shared/backend.env").touch()
        (work/"state/active-slot").write_text("blue\n")
        (work/"slots/green.env").write_text(f"YUANHUB_JAR={jar}\n")
        (work/"slots/blue.env").write_text(f"YUANHUB_JAR={jar}\n")
        (initial/"features.env").touch()
        state = dict(epoch=1, operator=0, star=0, locked=False, operator_mode="full", star_mode="full")
        guard["write_share"](directory, state)
        record = dict(manifest=guard["manifest"](jar), config=guard["resolve"](None, {}), share_state=state)
        (initial/"feature-config.json").write_text(json.dumps(record))
        (work/"state/features-managed").symlink_to(initial)
        (work/"shared/features.env").symlink_to(work/"state/features-managed/features.env")


def spawn(work, phase, ports, token):
    env = dict(clean_env(work), PARITY_PORTS=json.dumps(ports), PARITY_METADATA=token)
    return subprocess.Popen([sys.executable, "-B", HERE/"runtime_publish.py", phase],
                            cwd=work, env=env, stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL, start_new_session=True)


def publish(work, phase):
    guard = runpy.run_path(str(work.parent/"guard.py"))
    main = guard["main"]
    with (work/"state/feature-deploy.lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return 23
        slot = "green" if phase == "publish" else "blue"
        history = work/"history"/slot
        inputs = {"YUANHUB_FEATURE_ONLINE_SHARE":"structured"} if slot == "green" else {}
        data = "".join(f"{k}={v}\n" for k,v in inputs.items()).encode()
        expected = guard["fingerprint"](inputs) or "empty"
        if phase != "resume":
            history.mkdir()
            (work/"shared/features.env.next").write_bytes(data)
            guard["freeze"](work/"shared", history, expected)
            (work/f"slots/{slot}.features.env").write_bytes(data)
            if phase == "fail":
                # Interrupt after the state rename, before its proof rename.
                original = guard["atomic_write"]
                def write(path, raw):
                    if path.name == "share-content.sha256":
                        raise SystemExit(24)
                    original(path, raw)
                guard["write_share"].__globals__["atomic_write"] = write
            main("seal", work, expected, history)
        else:
            try:
                main("resume", work, "wrong")
            except SystemExit:
                pass
            else:
                return 25
            main("resume", work, expected)
        def verify():
            _, _, snapshot, _ = guard["current"](work, None)
            for port, candidate in zip(json.loads(os.environ["PARITY_PORTS"]), ({}, {
                    "YUANHUB_FEATURE_ONLINE_SHARE":"structured"}), strict=True):
                code, _, raw = send(port, "GET", "/version", {"X-Release-Metadata":os.environ["PARITY_METADATA"]})
                info = json.loads(raw).get("data") or {}
                if code != 200 or info.get("share_state") != snapshot:
                    raise SystemExit(26)
                if info.get("feature_config") != guard["resolve"](None, candidate):
                    raise SystemExit(27)
        verify()
        main("advance", work, expected)
        verify()
        main("promote", work, history, slot, expected)
        main("unseal", work, expected)
        guard["current"](work, None)
        return 0


if __name__ == "__main__":
    raise SystemExit(publish(Path.cwd(), sys.argv[1]))

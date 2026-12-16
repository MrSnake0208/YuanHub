#!/usr/bin/env python3
"""Resident blue/green preflight. Install with bootstrap, never with a release."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
from zipfile import BadZipFile, ZipFile

PREFIX = "YUANHUB_FEATURE_"
PROFILE = "YUANHUB_INSTANCE_PROFILE"
PRESET = PREFIX + "PRESET"
MANIFEST = "BOOT-INF/classes/yuanhub/feature-settings.tsv"
HEADER = "key\tenvName\ttype\tfull\tcore\tpolicy\tpublic\trequires\tsince"
PROTECTIONS = "# protections=I1,I2,I3,I4,I5,I6,I7,I8,I9"
LEGACY_FEATURES = {
    "publicMediaUpload": (PREFIX + "PUBLIC_MEDIA_UPLOAD", True),
    "samplePosts": (PREFIX + "SAMPLE_POSTS", False),
    "externalAnalysis": (PREFIX + "EXTERNAL_ANALYSIS", True),
}
FEATURES = {
    "onlineShare": (PREFIX + "ONLINE_SHARE", True),
    "shareOperatorBox": (PREFIX + "SHARE_OPERATOR_BOX", True),
    "shareStarBag": (PREFIX + "SHARE_STAR_BAG", True),
    "crossUserVisibility": (PREFIX + "CROSS_USER_VISIBILITY", True),
    **LEGACY_FEATURES,
}
DEPENDENCIES = {"shareOperatorBox": "onlineShare", "shareStarBag": "onlineShare",
                "samplePosts": "crossUserVisibility"}
MODES = ("full", "structured", "disabled")
VIEWS = {"operator": "shareOperatorBox", "star": "shareStarBag"}
SLOTS = ("blue", "green")


def require(condition, message):
    if not condition:
        raise SystemExit("Feature guard: " + message)


def read_env(path, kind, optional=False):
    result = {}
    if optional and not path.exists() and not path.is_symlink():
        return result
    for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        if not line.strip() or line.lstrip().startswith(("#", ";")):
            continue
        name, _, value = line.partition("=")
        error = f"{path.name}:{number} invalid, duplicate or misplaced setting"
        require(re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", name) and name not in result, error)
        require(value and value.strip() == value and not re.search(r"""["'\\#\x00\r]""", value), error)
        require(name.startswith(PREFIX) == (kind == "features"), error)
        require(name != PROFILE or (kind == "backend" and value == "controlled"), error)
        result[name] = value
    return result


def manifest(jar):
    with ZipFile(jar) as archive:
        count = archive.namelist().count(MANIFEST)
        if count == 0:
            return None
        require(count == 1, "ambiguous feature manifest")
        lines = archive.read(MANIFEST).decode("utf-8").splitlines()
    validate_manifest(lines)
    return lines


def validate_manifest(lines, legacy=False):
    require(lines and lines[0] == HEADER, "invalid feature manifest")
    features = LEGACY_FEATURES if legacy else FEATURES
    if not legacy:
        require(lines[-1] == PROTECTIONS, "missing share protections")
        lines = lines[:-1]
    seen = set()
    for line in lines[1:]:
        fields = line.split("\t")
        key = fields[0]
        require(len(fields) == 9 and key in features and key not in seen and fields[-1],
                "unknown or duplicate feature, unsupported protection or malformed manifest")
        name, public = features[key]
        spec = ["ENUM(full|structured|disabled)", "full", "disabled"] if key == "onlineShare" else ["BOOL", "true", "false"]
        dep = "-" if legacy else DEPENDENCIES.get(key, "-")
        require((dep == "-" or dep in seen) and fields[1:-1] == [name, *spec, "STRICT", str(public).lower(), dep],
                f"incompatible feature declaration: {key}")
        seen.add(key)
    require(seen == features.keys(), "JAR lacks required feature declarations")


def digest(values):
    text = "".join(f"{key}={values[key]}\n" for key in sorted(values))
    return hashlib.sha256(text.encode()).hexdigest()


def fingerprint(inputs):
    return "sha256:" + digest(inputs) if inputs else ""


def resolve(profile, inputs, legacy=False):
    require(not profile or PRESET in inputs, "controlled instance requires explicit PRESET")
    preset = inputs.get(PRESET, "full")
    require(preset in ("full", "core"), "invalid PRESET")
    features = LEGACY_FEATURES if legacy else FEATURES
    supported = {name for name, _ in features.values()} | {PRESET}
    require(inputs.keys() <= supported, "unsupported feature")
    values, visible, items = {}, {}, {}
    for key, (name, public) in features.items():
        allowed = MODES if key == "onlineShare" else ("true", "false")
        if name in inputs:
            value, source = inputs[name], "override"
            require(value in allowed, f"invalid value for {name}")
        elif profile:
            value, source = allowed[-1], "controlled-default"
        else:
            value, source = (allowed[0] if preset == "full" else allowed[-1]), f"preset({preset})"
        if not legacy and values.get(DEPENDENCIES.get(key)) in ("false", "disabled") and source != "controlled-default":
            value, source = "false", "dependency"
        values[key] = value
        if public:
            visible[key] = value
        items[key] = dict(value=value if key == "onlineShare" else value == "true", source=source)
    return dict(schema_version=1, instance_profile=profile or "uncontrolled", items=items,
                input_fingerprint=fingerprint(inputs), full_revision="f-" + digest(values),
                public_revision="p-" + digest(visible))


def atomic_write(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
        os.fchmod(tmp.fileno(), 0o440)
        tmp.flush()
        os.fsync(tmp.fileno())
    os.replace(tmp.name, path)
    fd = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def share_modes(config):
    items = config["items"]
    return {view + "_mode": items["onlineShare"]["value"] if items[key]["value"] else "disabled"
            for view, key in VIEWS.items()}


def next_share(before, config):
    modes = share_modes(config)
    tighter = any(MODES.index(value) > MODES.index(before[name]) for name, value in modes.items())
    epoch = before["epoch"] + int(tighter)
    require(epoch < 2**63, "share epoch exhausted")
    after = dict(before, **modes, epoch=epoch)
    for view in VIEWS:
        name = view + "_mode"
        if before[name] != "disabled" and after[name] == "disabled":
            after[view] = epoch
    return after


def validate_share(state, config):
    require(state.keys() == {"epoch", "operator", "star", "locked", "operator_mode", "star_mode"}
            and state["locked"] is False and type(state["epoch"]) is int and 1 <= state["epoch"] < 2**63
            and all(type(state[v]) is int and 0 <= state[v] <= state["epoch"]
                    and (state[v] > 0 or state[v + "_mode"] != "disabled") for v in VIEWS)
            and share_modes(config).items() <= state.items(), "invalid approved share state")


def share_bytes(state):
    return json.dumps(state, sort_keys=True).encode()


def write_share(directory, state):
    data = share_bytes(state)
    atomic_write(directory / "share-content-epoch", data)
    atomic_write(directory / "share-content.sha256", hashlib.sha256(data).hexdigest().encode())


def transition_states(transaction):
    before, after = transaction["before"], transaction["after"]
    return [before, dict(before, locked=True), dict(after, locked=True), after]


def persist_transition(directory, transaction, step):
    # Write ahead so a crash between the two renames can only resume this exact step.
    transaction["step"] = step
    atomic_write(directory / "share-transition.json", json.dumps(transaction).encode())
    write_share(directory, transition_states(transaction)[step])


def read_share(root, profile, config, approved, resume=None):
    directory = root / "shared/state"
    validate_share(approved, config)
    for name in ("share-content-epoch", "share-content.sha256", "share-content.lock"):
        path = directory / name
        require(path.is_file() and not path.is_symlink(), "missing share protection")
    journal = directory / "share-transition.json"
    data = (directory / "share-content-epoch").read_bytes()
    proof = (directory / "share-content.sha256").read_bytes()
    state, transaction = approved, None
    if os.path.lexists(journal):
        require(not journal.is_symlink(), "invalid transition file")
        transaction = json.loads(journal.read_bytes())
        step = transaction["step"]
        before, after = transaction["before"], transaction["after"]
        target = resolve(profile, transaction["inputs"])
        require(type(step) is int and 1 <= step <= 3 and before != after
                and next_share(before, target) == after
                and ((step < 3 and approved == before)
                     or (step >= 2 and approved == after and target == config)),
                "inconsistent pending transition")
        states = transition_states(transaction)
        state = states[step]
    # A cutover may have already written the new history before moving the pointer.
    for path in (root / "history").glob("*/feature-config.json"):
        record = json.loads(path.read_bytes())
        if "share_state" in record:
            historical = record["share_state"]
            validate_share(historical, record["config"])
            require(all(state[k] >= historical[k] for k in ("epoch", *VIEWS)),
                    "share state below recorded history")
    if transaction and resume is not None:
        require((target["input_fingerprint"] or "empty") == resume, "resume approved config first")
        if data != share_bytes(state) or proof != hashlib.sha256(data).hexdigest().encode():
            previous = share_bytes(states[step - 1])
            require(data in (previous, share_bytes(state))
                    and proof == hashlib.sha256(previous).hexdigest().encode(),
                    "cannot recover inconsistent share state")
            write_share(directory, state)
            return read_share(root, profile, config, approved)
    require(data == share_bytes(state) and proof == hashlib.sha256(data).hexdigest().encode(),
            "share state differs from trusted history")
    return state, transaction


def share_action(root, action, profile, config, state, transaction, expected, *args):
    directory = root / "shared/state"
    if action == "seal":
        candidate = read_env(Path(args[0]) / "candidate.env", "features")
        require((fingerprint(candidate) or "empty") == expected, "approved fingerprint changed")
        if transaction:
            require(candidate == transaction["inputs"], "wrong pending candidate")
        else:
            after = next_share(state, resolve(profile, candidate))
            if state == after:
                return
            transaction = dict(before=state, after=after, inputs=candidate,
                               snapshot=(Path(args[0]) / "candidate.env").read_bytes().decode("utf-8"))
            persist_transition(directory, transaction, 1)
        print("sealed")
        return
    require(transaction and (fingerprint(transaction["inputs"]) or "empty") == expected,
            "no matching pending share transition")
    if action == "advance":
        if transaction["step"] == 1:
            with (directory / "share-content.lock").open("r+b") as lock:
                # JVM FileChannel uses POSIX record locks, not flock.
                signal.alarm(65)
                fcntl.lockf(lock, fcntl.LOCK_EX)
                signal.alarm(0)
                require(os.path.samestat(os.fstat(lock.fileno()), (directory / "share-content.lock").stat()),
                        "share lock changed while draining")
                persist_transition(directory, transaction, 2)
    elif action == "unseal":
        require(transaction["step"] >= 2 and config == resolve(profile, transaction["inputs"]),
                "cannot reopen before promotion")
        persist_transition(directory, transaction, 3)
        (directory / "share-transition.json").unlink()


def freeze(shared, history, expected, transaction=None):
    candidate = history / "candidate.env"
    require(not candidate.exists(), "candidate already frozen")
    if transaction:
        data = transaction["snapshot"].encode("utf-8")
    else:
        data = (shared / "features.env.next").read_bytes()
    atomic_write(candidate, data)
    inputs = read_env(candidate, "features")
    require((fingerprint(inputs) or "empty") == expected, "candidate fingerprint mismatch")
    return inputs


def current(root, profile, legacy=False, resume=None):
    path = root / "shared/features.env"
    inputs = read_env(path, "features", optional=True)
    config = resolve(profile, inputs, legacy)
    managed = root / "state/features-managed"
    if os.path.lexists(managed) or path.is_symlink():
        require(path.is_symlink() and managed.is_symlink()
                and managed.resolve().parent == root.resolve() / "history"
                and path.resolve() == managed.resolve() / "features.env",
                "missing managed feature snapshot")
        record = json.loads(path.resolve().with_name("feature-config.json").read_text())
        validate_manifest(record["manifest"], legacy)
        require(record["config"] == config, "active features or instance profile drifted")
        if not legacy:
            return inputs, config, *read_share(root, profile, config, record["share_state"], resume)
    else:
        require(legacy and not inputs and not profile and not next((root / "history").glob("*/feature-config.json"), None),
                "missing trusted baseline, initialize offline first")
    return inputs, config


def slot_env(root, slot):
    require(slot in SLOTS, "invalid slot")
    return read_env(root / f"slots/{slot}.env", "slot")


def check_slot(root, slot, profile, inputs, start=False):
    env = slot_env(root, slot)
    jar = env["YUANHUB_JAR"]
    snapshot = read_env(root / f"slots/{slot}.features.env", "features", optional=True)
    if start:
        actual = {key: value for key, value in os.environ.items() if key.startswith(PREFIX)}
        require(os.environ.get(PROFILE) == profile and os.environ.get("YUANHUB_JAR") == jar
                and actual == snapshot, "systemd environment drifted")
        if snapshot != inputs:
            # Only the deployment holding the file lock can authorize this one slot.
            applying = root / "shared/features.env.applying"
            with applying.open() as stream:
                try:
                    fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    pass
                else:
                    raise SystemExit("Feature guard: abandoned candidate")
                expected = fingerprint(snapshot) or "empty"
                require(stream.readline().rstrip() == f"# {slot} {jar} {expected}",
                        "wrong applying slot, JAR or fingerprint")
                require(os.path.samestat(os.fstat(stream.fileno()), applying.stat()), "applying snapshot moved")
                inputs = read_env(applying, "features")
    require(snapshot == inputs, "slot snapshot differs from approved inputs")
    require(manifest(jar), "legacy JAR cannot enforce share protections")
    return resolve(profile, inputs)


def promote(root, history, profile, slot, expected, state, transaction=None):
    shared = root / "shared"
    managed = root / "state/features-managed"
    require(history.resolve().parent == root.resolve() / "history" and not history.is_symlink(),
            "invalid candidate directory")
    candidate = history / "candidate.env"
    require(not candidate.is_symlink(), "invalid candidate file")
    data = candidate.read_bytes()
    inputs = read_env(candidate, "features")
    require((fingerprint(inputs) or "empty") == expected, "approved fingerprint changed")
    config = resolve(profile, inputs)
    require(check_slot(root, slot, profile, inputs) == config, "candidate changed before promotion")
    if transaction:
        require(transaction["step"] == 2 and transaction["inputs"] == inputs, "share transition incomplete")
    approved = dict(state, locked=False)
    validate_share(approved, config)
    record = dict(config=config, manifest=manifest(slot_env(root, slot)["YUANHUB_JAR"]), share_state=approved)
    try:
        unchanged = (shared / "features.env.next").read_bytes() == data
    except OSError:
        unchanged = False
    if not unchanged:
        print("Warning: features.env.next changed after approval and was left untouched.", file=sys.stderr)

    # Publish with one final rename. Prepare everything first, including a rollback
    # link for the active slot in case publication fails after its state was written.
    atomic_write(history / "features.env", data)
    require(read_env(history / "features.env", "features") == inputs, "candidate was replaced")
    pointer = history / ".current"
    pointer.symlink_to(history.resolve())
    snapshot = shared / "features.env"
    baseline = history / "feature-config.json"
    active = root / "state/active-slot"
    backup = history / ".previous-active"
    os.link(active, backup)
    initial = not os.path.lexists(managed)
    try:
        if initial:
            snapshot.symlink_to(managed.absolute() / "features.env")
        atomic_write(baseline, json.dumps(record).encode())
        atomic_write(active, (slot + "\n").encode())
        os.replace(pointer, managed)
    except OSError:
        os.replace(backup, active)
        if initial and snapshot.is_symlink() and snapshot.readlink() == managed.absolute() / "features.env":
            snapshot.unlink()
        if baseline.exists():
            baseline.unlink()
        raise


def require_offline():
    legacy = os.environ.get("LEGACY_SERVICE") or "yuanhub-backend"
    services = [legacy if legacy.endswith(".service") else legacy + ".service",
                *(f"yuanhub-backend@{slot}.service" for slot in SLOTS)]
    for service in services:
        state = subprocess.check_output(["systemctl", "show", "-p", "ActiveState", "--value", service], text=True)
        require(state.strip() == "inactive", f"{service} must be inactive")


def check_install(root, profile):
    """Validate files before bootstrap changes ownership, the unit or the resident guard."""
    shared = root / "shared"
    read_env(shared / "version.env", "slot", optional=True)
    for slot in SLOTS:
        read_env(root / f"slots/{slot}.env", "slot", optional=True)
        read_env(root / f"slots/{slot}.features.env", "features", optional=True)
    if not os.path.lexists(shared / "state/share-content.lock"):
        offline_baseline(root, profile)
        return
    inputs, _, _, _ = current(root, profile)
    check_slot(root, (root / "state/active-slot").read_text().strip(), profile, inputs)


def offline_baseline(root, profile):
    require_offline()
    require(not list((root / "shared/state").glob("share-*")), "existing share state requires recovery")
    for path in (root / "history").glob("*/feature-config.json"):
        record = json.loads(path.read_bytes())
        validate_manifest(record["manifest"], legacy=True)
        require("share_state" not in record, "share history cannot be reset")
    if os.path.lexists(root / "state/features-managed"):
        return current(root, profile, legacy=True)[0]
    require(not next((root / "history").glob("*/feature-config.json"), None)
            and not os.path.lexists(root / "shared/features.env"), "lost managed baseline")
    return None


def initialize(root, profile, expected, evidence=None):
    shared = root / "shared"
    previous = offline_baseline(root, profile)
    slot = (root / "state/active-slot").read_text().strip()
    jar = slot_env(root, slot)["YUANHUB_JAR"]
    require(manifest(jar), "install a feature-capable JAR before initialization")
    history = Path(tempfile.mkdtemp(dir=root / "history", prefix="initial-"))
    if history.parent.stat().st_mode & 0o2000:
        history.chmod(0o2750)
    inputs = freeze(shared, history, expected)
    if previous is not None:
        require(inputs == previous, "first upgrade must preserve the old feature inputs")
    config = resolve(profile, inputs)
    modes = share_modes(config)
    if evidence:
        proof = Path(evidence).read_bytes()
        attestation = json.loads(proof)
        require(attestation.get("never_closed") is True and attestation.get("fingerprint") == expected
                and isinstance(attestation.get("reference"), str) and attestation["reference"].strip(),
                "expected reviewed never-closed evidence bound to the approved fingerprint")
        atomic_write(history / "never-closed.evidence", proof)
    closed = {v: int(not evidence or modes[v + "_mode"] == "disabled") for v in VIEWS}
    state = dict(epoch=1, locked=False, **closed, **modes)
    directory = shared / "state"
    directory.mkdir(exist_ok=True)
    with (directory / "share-content.lock").open("xb") as lock:
        os.fchmod(lock.fileno(), 0o640)
    write_share(directory, state)
    atomic_write(root / f"slots/{slot}.features.env", (history / "candidate.env").read_bytes())
    promote(root, history, profile, slot, expected, state)


def main(action, path, *args):
    root = Path(path)
    if action == "fingerprint":
        inputs = read_env(root, "features")
        resolve(None, inputs)
        print(fingerprint(inputs) or "empty")
        return
    shared = root / "shared"
    backend = read_env(shared / "backend.env", "backend")
    profile = backend.get(PROFILE)
    if action == "check-install":
        require("YUANHUB_RELEASE_METADATA_TOKEN" in backend, "missing release metadata token")
        check_install(root, profile)
        return
    if action == "initialize":
        with (root / "state/feature-deploy.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            initialize(root, profile, *args)
        return
    inputs, config, state, transaction = current(root, profile, resume=args[0] if action == "resume" else None)
    if action == "resume":
        if transaction:
            print("pending")
    elif action == "share":
        print(json.dumps(state))
    elif action in ("seal", "advance", "unseal"):
        share_action(root, action, profile, config, state, transaction, *args)
    elif action == "prepare":
        require(not transaction, "resume approved config first")
        require(manifest(args[0]), "target JAR lacks a feature manifest")
    elif action == "start":
        check_slot(root, args[0], profile, inputs, start=True)
    elif action == "active":
        print(json.dumps(check_slot(root, args[0], profile, inputs)))
    elif action == "preflight":
        protocol, jar, slot, history, *expected = args
        require(protocol == "I1-I9" and slot in SLOTS, "upgrade the deployment script first")
        read_env(root / f"slots/{slot}.env", "slot", optional=True)
        require(manifest(jar), "target JAR lacks a feature manifest")
        if expected:
            candidate = freeze(shared, Path(history), *expected, transaction=transaction)
            target = resolve(profile, candidate)
            print("full_revision changed:", target["full_revision"] != config["full_revision"], file=sys.stderr)
            config = target
        else:
            require(not transaction, "resume approved config first")
            path = shared / "features.env"
            atomic_write(Path(history) / "candidate.env", path.read_bytes() if path.exists() else b"")
        print(json.dumps(config))
    elif action == "promote":
        promote(root, Path(args[0]), profile, args[1], args[2], state, transaction)
    else:
        raise SystemExit("Unknown feature guard command")


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, BadZipFile) as error:
        raise SystemExit(f"Feature guard failed: {error}") from error

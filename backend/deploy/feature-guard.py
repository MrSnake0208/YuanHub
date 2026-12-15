#!/usr/bin/env python3
"""Resident blue/green preflight. Install with bootstrap, never with a release."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from zipfile import BadZipFile, ZipFile

PREFIX = "YUANHUB_FEATURE_"
PROFILE = "YUANHUB_INSTANCE_PROFILE"
PRESET = PREFIX + "PRESET"
MANIFEST = "BOOT-INF/classes/yuanhub/feature-settings.tsv"
HEADER = "key\tenvName\ttype\tfull\tcore\tpolicy\tpublic\trequires\tsince"
# This guard only implements independent STRICT booleans. New semantics, dependencies
# and protection markers require an explicit guard upgrade before rollout.
FEATURES = {
    "publicMediaUpload": (PREFIX + "PUBLIC_MEDIA_UPLOAD", True),
    "samplePosts": (PREFIX + "SAMPLE_POSTS", False),
    "externalAnalysis": (PREFIX + "EXTERNAL_ANALYSIS", True),
}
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


def validate_manifest(lines):
    require(lines and lines[0] == HEADER, "invalid feature manifest")
    seen = set()
    for line in lines[1:]:
        fields = line.split("\t")
        key = fields[0]
        require(len(fields) == 9 and key in FEATURES and key not in seen and fields[-1],
                "unknown or duplicate feature, unsupported protection or malformed manifest")
        name, public = FEATURES[key]
        require(fields[1:-1] == [name, "BOOL", "true", "false", "STRICT", str(public).lower(), "-"],
                f"incompatible feature declaration: {key}")
        seen.add(key)
    require(seen == FEATURES.keys(), "JAR lacks required feature declarations")


def digest(values):
    text = "".join(f"{key}={values[key]}\n" for key in sorted(values))
    return hashlib.sha256(text.encode()).hexdigest()


def fingerprint(inputs):
    return "sha256:" + digest(inputs) if inputs else ""


def resolve(profile, inputs):
    require(not profile or PRESET in inputs, "controlled instance requires explicit PRESET")
    preset = inputs.get(PRESET, "full")
    require(preset in ("full", "core"), "invalid PRESET")
    supported = {name for name, _ in FEATURES.values()} | {PRESET}
    require(inputs.keys() <= supported, "unsupported feature")
    values, visible, items = {}, {}, {}
    for key, (name, public) in FEATURES.items():
        if name in inputs:
            value, source = inputs[name], "override"
            require(value in ("true", "false"), f"invalid boolean for {name}")
        elif profile:
            value, source = "false", "controlled-default"
        else:
            value, source = ("true" if preset == "full" else "false"), f"preset({preset})"
        values[key] = value
        if public:
            visible[key] = value
        items[key] = dict(value=value == "true", source=source)
    return dict(schema_version=1, instance_profile=profile or "uncontrolled", items=items,
                input_fingerprint=fingerprint(inputs), full_revision="f-" + digest(values),
                public_revision="p-" + digest(visible))


def atomic_write(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
        os.fchmod(tmp.fileno(), 0o440)
    os.replace(tmp.name, path)


def freeze(shared, history, expected):
    candidate = history / "candidate.env"
    require(not candidate.exists(), "candidate already frozen")
    atomic_write(candidate, (shared / "features.env.next").read_bytes())
    inputs = read_env(candidate, "features")
    require((fingerprint(inputs) or "empty") == expected, "candidate fingerprint mismatch")
    return inputs


def current(root, profile):
    path = root / "shared/features.env"
    inputs = read_env(path, "features", optional=True)
    config = resolve(profile, inputs)
    managed = root / "state/features-managed"
    if os.path.lexists(managed) or path.is_symlink():
        require(path.is_symlink() and managed.is_symlink()
                and managed.resolve().parent == root.resolve() / "history"
                and path.resolve() == managed.resolve() / "features.env",
                "missing managed feature snapshot")
        record = json.loads(path.resolve().with_name("feature-config.json").read_text())
        validate_manifest(record["manifest"])
        require(record["config"] == config, "active features or instance profile drifted")
    else:
        require(not inputs and not profile and not next((root / "history").glob("*/feature-config.json"), None),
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
    if manifest(jar) is None:
        require(not inputs and not profile and not (root / "state/features-managed").exists(), "legacy JAR cannot enforce features")
        return None
    return resolve(profile, inputs)


def promote(root, history, profile, slot, expected):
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
    record = dict(config=config, manifest=manifest(slot_env(root, slot)["YUANHUB_JAR"]))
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
    if profile and not os.path.lexists(root / "state/features-managed") and not os.path.lexists(shared / "features.env"):
        require(not next((root / "history").glob("*/feature-config.json"), None), "lost managed baseline")
        require_offline()
        return
    inputs, _ = current(root, profile)
    active = root / "state/active-slot"
    slot = active.read_text().strip() if active.exists() else "legacy"
    if slot == "legacy":
        require(not inputs and not profile and not os.path.lexists(root / "state/features-managed"),
                "legacy service cannot enforce features")
    else:
        check_slot(root, slot, profile, inputs)


def initialize(root, profile, expected):
    shared = root / "shared"
    require(profile and not os.path.lexists(root / "state/features-managed")
            and not next((root / "history").glob("*/feature-config.json"), None)
            and not os.path.lexists(shared / "features.env"), "not a fresh controlled instance")
    require_offline()
    slot = (root / "state/active-slot").read_text().strip()
    jar = slot_env(root, slot)["YUANHUB_JAR"]
    require(manifest(jar), "install a feature-capable JAR before initialization")
    history = Path(tempfile.mkdtemp(dir=root / "history", prefix="initial-"))
    if history.parent.stat().st_mode & 0o2000:
        history.chmod(0o2750)
    inputs = freeze(shared, history, expected)
    resolve(profile, inputs)
    atomic_write(root / f"slots/{slot}.features.env", (history / "candidate.env").read_bytes())
    promote(root, history, profile, slot, expected)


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
    inputs, config = current(root, profile)
    if action == "prepare":
        require(manifest(args[0]), "target JAR lacks a feature manifest")
    elif action == "start":
        check_slot(root, args[0], profile, inputs, start=True)
    elif action == "active":
        if args[0] == "legacy":
            read_env(shared / "version.env", "slot", optional=True)
            require(not inputs and not profile and not (root / "state/features-managed").exists(), "legacy service cannot enforce features")
            print("null")
        else:
            print(json.dumps(check_slot(root, args[0], profile, inputs)))
    elif action == "preflight":
        jar, slot, history, *expected = args
        read_env(root / f"slots/{slot}.env", "slot", optional=True)
        require(manifest(jar), "target JAR lacks a feature manifest")
        if expected:
            candidate = freeze(shared, Path(history), *expected)
            target = resolve(profile, candidate)
            print("full_revision changed:", target["full_revision"] != config["full_revision"], file=sys.stderr)
            config = target
        else:
            path = shared / "features.env"
            atomic_write(Path(history) / "candidate.env", path.read_bytes() if path.exists() else b"")
        print(json.dumps(config))
    elif action == "promote":
        promote(root, Path(args[0]), profile, args[1], args[2])
    else:
        raise SystemExit("Unknown feature guard command")


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, BadZipFile) as error:
        raise SystemExit(f"Feature guard failed: {error}") from error

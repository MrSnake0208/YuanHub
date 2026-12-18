"""Offline handoff of two independent Mongo databases and a private media tree."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from contextlib import ExitStack
from urllib.parse import urlsplit, urlunsplit

from bson import BSON
from bson.raw_bson import RawBSONDocument
from pymongo import MongoClient
from pymongo.errors import PyMongoError


class Stop(Exception):
    pass


def require(ok, message):
    if not ok:
        raise Stop(message)


def digest(path):
    require(path.is_file() and not path.is_symlink(), "expected regular file")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def media_index(root):
    require(root.is_dir() and not root.is_symlink(), "invalid media root")
    files = {}
    # os.walk must fail on unreadable directories rather than omit them.
    def fail(error):
        raise error

    for base, dirs, names in os.walk(root, onerror=fail):
        for name in dirs:
            require(not (Path(base) / name).is_symlink(), "media link refused")
        for name in names:
            path = Path(base) / name
            files[str(path.relative_to(root))] = digest(path)
    return files


def inventory(db):
    result = {}
    for meta in db.list_collections():
        name = meta["name"]
        require(meta["type"] == "collection" and not name.startswith("system."),
                "unsupported collection or view")
        coll = db[name]
        indexes = sorted(coll.list_indexes(), key=lambda item: item["name"])
        h = hashlib.sha256(BSON.encode({"options": meta["options"], "indexes": indexes}))
        count = 0
        raw = coll.with_options(codec_options=coll.codec_options.with_options(document_class=RawBSONDocument))
        with raw.find({}).sort("_id", 1).hint("_id_") as rows:
            for row in rows:
                h.update(row.raw)
                count += 1
        result[name] = [count, h.hexdigest()]
    return result


def compare(expected, actual, label):
    changed = sorted(k for k in expected.keys() | actual.keys() if expected.get(k) != actual.get(k))
    if changed:
        # Collection/file names can carry user identifiers.
        refs = [hashlib.sha256(k.encode()).hexdigest()[:12] for k in changed[:5]]
        raise Stop(f"{label} mismatch: {len(changed)} entries, name hashes {refs}")


def transfer(root, uri, source, archive, target=None):
    # Database Tools read credentials from a private config, never argv.
    url = urlsplit(uri)
    require(not url.username or "authSource=" in url.query, "explicit authSource required")
    with tempfile.NamedTemporaryFile(dir=root, mode="w") as config:
        json.dump({"uri": urlunsplit(url._replace(path="/"))}, config)
        config.flush()
        args = (["mongorestore", "--stopOnError", "--nsInclude", source + ".*",
                 "--nsFrom", source + ".*", "--nsTo", target + ".*"] if target else
                ["mongodump", "--db", source])
        outcome = subprocess.run([*args, "--config", config.name, "--gzip", "--archive=" + str(archive)],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        require(outcome.returncode == 0, f"{args[0]} failed ({outcome.returncode}); inspect isolated target")


ROLES = ("identity", "business")
STEPS = {"capture": "new", "restore": "captured", "verify": "restored",
         "select": "verified", "seal": "selected"}


def run(root, action, stack):
    require(root.is_dir() and root.stat().st_mode & 0o077 == 0, "private batch directory required")
    lock = stack.enter_context((root / ".lock").open("a"))
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    state = root / "state.json"
    data = json.loads(state.read_text()) if state.exists() else {"phase": "new", "selected": "source"}
    phase = data["phase"]
    if action == "status":
        print(phase, data["selected"])
        return
    if action == "profile":
        require(phase in ("selected", "rolled-back", "sealed"), "no deployment profile selected")
    elif action == "rollback":
        require(phase in ("captured", "restored", "verified", "selected"), "rollback blocked")
    else:
        require(phase == STEPS[action], f"cannot {action} from {phase}")

    plan = root / "plan.json"
    require(plan.stat().st_mode & 0o077 == 0, "private plan required")
    fingerprint = digest(plan)
    cfg = json.loads(plan.read_text())
    media = {side: Path(cfg[side]["media"]) for side in ("source", "target")}
    for path in media.values():
        require(path == path.resolve() and not path.is_relative_to(root) and not root.is_relative_to(path),
                "media must be absolute, separate from batch and free of links")
    src, dst = media["source"], media["target"]
    require(not src.is_relative_to(dst) and not dst.is_relative_to(src), "overlapping media")
    for side in media:
        profile = Path(cfg[side]["profile"])
        require(profile == profile.resolve() and not profile.is_relative_to(src)
                and not profile.is_relative_to(dst), "separate absolute profile path required")
        fingerprint += digest(profile)
    require(phase == "new" or fingerprint == data["inputs"], "plan or deployment profile changed")
    if action == "profile":
        print(cfg[data["selected"]]["profile"])
        return
    dbs = {}
    names = set()
    for side in media:
        dbs[side] = {}
        for role in ROLES:
            uri = cfg[side][role]
            require(uri.startswith("mongodb://"), "explicit Mongo URI required")
            client = stack.enter_context(MongoClient(uri, connect=False, serverSelectionTimeoutMS=5000))
            db = client.get_default_database()
            name = db.name
            require(re.fullmatch(r"[A-Za-z0-9_]{1,63}", name) and name.lower() not in
                    {"maabackend", "local", "admin", "config"} | names, "reserved or duplicate database")
            if side == "target":
                require(name.startswith(("yuanhub_stage_", "yuanhub_test_")), "fresh target name required")
            names.add(name.lower())
            dbs[side][role] = db

    def save(new_phase, selected="source"):
        data.update(phase=new_phase, selected=selected, inputs=fingerprint)
        tmp = root / ".state.next"
        with tmp.open("w") as out:
            json.dump(data, out, ensure_ascii=True)
            out.flush()
            os.fsync(out.fileno())
        tmp.replace(state)
        fd = os.open(root, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
        print(new_phase, selected)

    def check(side):
        for role in ROLES:
            compare(data[role], inventory(dbs[side][role]), side + " " + role)
        compare(data["media"], media_index(media[side]), side + " media")

    # Once the candidate is selected, observed data drift is evidence that
    # write isolation may have failed, even if someone later undoes the write.
    if phase == "selected":
        try:
            check("source")
            check("target")
        except Stop:
            save("blocked", "target")
            raise
        if action == "seal":
            save("sealed", "target")
        else:
            save("rolled-back")
    elif action == "capture":
        data["media"] = media_index(media["source"])
        data["archives"] = {}
        for role in ROLES:
            db = dbs["source"][role]
            data[role] = inventory(db)
            require(data[role], f"empty source {role}")
            archive = root / (role + ".gz")
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                part = Path(tmp) / "dump"
                transfer(root, cfg["source"][role], db.name, part)
                part.replace(archive)
            data["archives"][role] = digest(archive)
        check("source")
        save("captured")
    elif action == "restore":
        check("source")
        for role in ROLES:
            require(digest(root / (role + ".gz")) == data["archives"][role], "archive checksum mismatch")
            current = inventory(dbs["target"][role])
            if current:
                require(role in data.get("started", []), "nonempty target")
                compare(data[role], current, "incomplete target; quarantine and retry in fresh batch")
        dest = media["target"]
        if dest.exists():
            require(data.get("copy_started"), "target media exists")
            compare(data["media"], media_index(dest), "target media")
        for role in ROLES:
            db = dbs["target"][role]
            if not db.list_collection_names():
                data.setdefault("started", []).append(role)
                save("captured")
                transfer(root, cfg["target"][role], dbs["source"][role].name, root / (role + ".gz"), db.name)
            compare(data[role], inventory(db), "restored " + role)
        if not dest.exists():
            data["copy_started"] = True
            save("captured")
            shutil.copytree(media["source"], dest, symlinks=True, copy_function=shutil.copyfile)
        check("target")
        save("restored")
    elif action == "rollback":
        check("source")
        save("rolled-back")
    else:
        check("source")
        check("target")
        save({"verify": "verified", "select": "selected"}[action],
             "source" if action == "verify" else "target")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=[*STEPS, "rollback", "status", "profile"])
    parser.add_argument("batch", type=Path)
    parser.add_argument("--confirm", choices=["offline-independent", "no-writes", "before-first-write"])
    args = parser.parse_args()
    try:
        if args.action not in ("status", "profile"):
            expected = {"rollback": "no-writes", "seal": "before-first-write"}.get(args.action, "offline-independent")
            require(args.confirm == expected, "required --confirm " + expected)
        with ExitStack() as stack:
            run(args.batch.resolve(), args.action, stack)
    except (Stop, OSError, KeyError, TypeError, ValueError, PyMongoError, shutil.Error) as exc:
        sys.exit(str(exc) if isinstance(exc, Stop) else f"paused: {type(exc).__name__}")

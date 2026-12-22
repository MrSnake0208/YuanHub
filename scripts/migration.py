"""Offline handoff of YuanHub accounts, business data and private media."""
import argparse
import base64
import fcntl
import gzip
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
from datetime import datetime, timezone
from itertools import islice, zip_longest
from urllib.parse import urlsplit, urlunsplit

from bson import BSON, ObjectId, decode_file_iter
from bson.errors import BSONError
from bson.raw_bson import DEFAULT_RAW_BSON_OPTIONS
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


FROZEN = ("yuanhub_choices", "yuanhub_choice_events", "yuanhub_registration")
SHARED = ("maa_user", *FROZEN)
SESSIONS = "login_session"
MEDIA_INDEX = {"v": 2, "key": {"feedbackTicketId": 1}, "name": "feedbackTicketId"}
NEW_BUSINESS = {
    "share_revocations": [
        {"v": 2, "key": {"binding": 1}, "name": "binding_1"},
        {"v": 2, "key": {"expires": 1}, "name": "expires_1", "expireAfterSeconds": 0},
    ],
    "battle_panel_drafts": [
        {"v": 2, "key": {"userId": 1, "accountId": 1, "slot": 1},
         "name": "battle_panel_draft_slot", "unique": True},
    ],
}


def empty_header(extra):
    indexes = [{"v": 2, "key": {"_id": 1}, "name": "_id_"}, *extra]
    return BSON.encode({"options": {}, "indexes": indexes})


def empty_summary(header):
    return [0, hashlib.sha256(header).hexdigest()]


def legacy_headers(db):
    # Never treat a partially visible consent history as a pre-consent installation.
    names = db.list_collection_names(filter={"name": {"$in": list(SHARED)}})
    require(names == ["maa_user"], "legacy identity requires only maa_user among shared collections")
    headers = definitions(db, ["maa_user"])
    for name, extra in {
        "yuanhub_choices": [],
        "yuanhub_choice_events": [{"v": 2, "key": {"owner": 1}, "name": "owner_1"}],
        "yuanhub_registration": [
            {"v": 2, "key": {"expires": 1}, "name": "expires_1", "expireAfterSeconds": 0},
            {"v": 2, "key": {"lookup": 1}, "name": "lookup_1", "unique": True},
        ],
    }.items():
        headers[name] = empty_header(extra)
    return headers


def definitions(db, names=None):
    # Filter on the server. Never enumerate the rest of the shared database.
    query = {} if names is None else {"name": {"$in": list(names)}}
    result = {}
    for meta in db.list_collections(filter=query):
        name = meta["name"]
        require((names is None or name in names) and meta["type"] == "collection" and not name.startswith("system."),
                "unsupported collection or view")
        indexes = sorted(db[name].list_indexes(), key=lambda item: item["name"])
        result[name] = BSON.encode({"options": meta["options"], "indexes": indexes})
    require(names is None or set(result) == set(names), "missing shared identity collection")
    return result


def raw_rows(coll, session=None):
    raw = coll.with_options(codec_options=DEFAULT_RAW_BSON_OPTIONS)
    return raw.find({}, session=session).sort("_id", 1).hint("_id_")


def scan(coll, header, output=None, session=None):
    h = hashlib.sha256(header)
    if output:
        output.write(header)
    count = 0
    with raw_rows(coll, session) as rows:
        for row in rows:
            h.update(row.raw)
            if output:
                output.write(row.raw)
            count += 1
    return [count, h.hexdigest()]


def inventory(db, names=None, reset=None, legacy_indexes=False):
    headers = definitions(db, names)
    expected = {}
    if legacy_indexes:
        require("hub_media" in headers and not headers.keys() & NEW_BUSINESS.keys(),
                "unexpected legacy business collections")
        media = headers["hub_media"].decode()
        require(all(i["name"] != MEDIA_INDEX["name"] and i["key"] != MEDIA_INDEX["key"]
                    for i in media["indexes"]), "unexpected legacy media index")
        # Project the approved additions into the expected digest, never into the source.
        media["indexes"].append(MEDIA_INDEX)
        media["indexes"].sort(key=lambda i: i["name"])
        headers["hub_media"] = BSON.encode(media)
        expected.update({name: empty_summary(empty_header(indexes)) for name, indexes in NEW_BUSINESS.items()})
    if reset is not None:
        require(SESSIONS in headers, "missing session collection")
        header = headers.pop(SESSIONS)
        indexes = header.decode()["indexes"]
        require(any(i["key"] == {"expires": 1} and i.get("expireAfterSeconds") == 0
                    for i in indexes), "missing session TTL index")
        # Retain fingerprints, never session credentials. Only TTL expiry may remove a row.
        rows = {}
        with raw_rows(db[SESSIONS]) as cursor:
            for row in cursor:
                expiry = row.get("expires")
                require(isinstance(expiry, datetime), "invalid session expiry")
                rows[hashlib.sha256(row.raw).hexdigest()] = expiry.isoformat()
        if "rows" not in reset:
            reset["rows"] = rows
        else:
            previous = reset["rows"]
            now = db.command("hello")["localTime"].isoformat()
            require(rows.keys() <= previous.keys() and
                    all(previous[h] <= now for h in previous.keys() - rows.keys()), "source session drift")
        expected[SESSIONS] = empty_summary(header)
    return expected | {name: scan(db[name], header) for name, header in headers.items()}


def shared_file(root, name):
    return root / f"identity.{name}.bson.gz"


def capture_shared(root, db, data, legacy):
    headers = legacy_headers(db) if legacy else definitions(db, SHARED)
    indexes = headers["maa_user"].decode()["indexes"]
    require(any(i["key"] == {"email": 1} and i.get("unique") and not i.get("sparse")
                and "partialFilterExpression" not in i for i in indexes), "missing unique maa_user email index")
    frozen = {} if legacy else {name: scan(db[name], headers[name]) for name in FROZEN}
    data["identity"] = {}
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        for name in SHARED:
            part = shared_file(Path(tmp), name)
            with gzip.open(part, "wb") as out:
                if name == "maa_user":
                    users = db[name]
                    report = {"before": users.count_documents({}), "startedUTC": datetime.now(timezone.utc).isoformat()}
                    with db.client.start_session(snapshot=True) as session:
                        summary = scan(users, headers[name], out, session)
                        # PyMongo 4.x stores the server's snapshot timestamp separately from operation_time.
                        stamp = getattr(session, "_snapshot_time", None)
                        require(stamp is not None, "maa_user snapshot timestamp unavailable")
                        report.update(atClusterTime=[stamp.time, stamp.inc], exported=summary[0])
                    report["after"] = users.count_documents({})
                    report["delta"] = report["after"] - report["before"]
                    data["maa_user"] = report
                    print("maa_user", json.dumps(report))
                elif legacy:
                    out.write(headers[name])
                    summary = empty_summary(headers[name])
                else:
                    summary = scan(db[name], headers[name], out)
                    require(summary == frozen[name], "shared collection changed during capture: " + name)
            data["identity"][name] = summary
            archive = shared_file(root, name)
            part.replace(archive)
            data["archives"][name] = digest(archive)
    current = legacy_headers(db) if legacy else definitions(db, SHARED)
    require(current == headers, "shared collection definition changed during capture")


def restore_shared(root, db):
    for name in SHARED:
        with gzip.open(shared_file(root, name), "rb") as stream:
            rows = decode_file_iter(stream, DEFAULT_RAW_BSON_OPTIONS)
            header = BSON(next(rows).raw).decode()
            try:
                db.create_collection(name, check_exists=False, **header["options"])
                while batch := list(islice(rows, 256)):
                    db[name].insert_many(batch)
                indexes = [i for i in header["indexes"] if i["name"] != "_id_"]
                if indexes:
                    db.command("createIndexes", name, indexes=indexes)
            except PyMongoError as exc:
                raise Stop(f"cannot restore {name} data/options/indexes ({type(exc).__name__})") from exc


def verify_shared(root, db, archives):
    headers = definitions(db, SHARED)
    for name in SHARED:
        path = shared_file(root, name)
        require(digest(path) == archives[name], "archive checksum mismatch")
        with gzip.open(path, "rb") as stream, raw_rows(db[name]) as actual:
            expected = decode_file_iter(stream, DEFAULT_RAW_BSON_OPTIONS)
            require(next(expected).raw == headers[name], "options/indexes mismatch: " + name)
            for left, right in zip_longest(expected, actual):
                require(left is not None and right is not None and left.raw == right.raw,
                        "archive BSON mismatch: " + name)


# Spring maps @Id userId to _id. Other collections store userId separately,
# sometimes also as the first component of the document key.
UID_KEYS = {"admin_role_bindings", "feedback_access_grants", "recruitment_access_grants",
            "operator_custom_spend_templates", "star_loadout_preset_current"}
PREFIX_KEYS = set("""
inventory_current inventory_revision operator_current operator_annotation operator_growth_target operator_heart_target
operator_organization operator_training_workspace operator_reserve_workspaces operator_stamina_schedule
operator_planner_import recruitment_archives recruitment_batches recruitment_events recruitment_requests
star_loadout_current star_state_current star_inventory_syncs star_plan_inheritance_pending star_recovery_points
stronghold_record
""".split())
ENCODED_KEYS = {"operator_daily_tasks", "operator_relationships", "operator_milestones",
                "hub_user_nav_preferences", "hub_user_today_preferences"}
USER_COLLECTIONS = PREFIX_KEYS | ENCODED_KEYS | set("""
sub_accounts hub_post notifications feedback_supports open_api_token hub_beta_enrollments
hub_beta_snapshot_entries hub_ledger_plan hub_ledger_purchases maayuan_diagnostic_events
achievement_archives activity_calendar_private_items activity_calendar_subscriptions bond_archives
battle_drafts battle_panel_drafts battle_presets inventory_agent_favorites
inventory_records inventory_deleted_records mailbox_deliveries mailbox_reserve_history
operator_records operator_correction_records operator_match_connection operator_reset_transactions
operator_scan_reviews operator_training_receipts operator_upgrade_transaction operator_v3_import_records
recruitment_sync_pairs recruitment_sync_previews recruitment_sync_receipts recruitment_sync_batches
redeem_code_records star_completion star_loadout_preset_current
""".split())
OWNERS = {
    "login_session": "user", "hub_media": "ownerUserId", "integration_tokens": "ownerUserId",
    "operator_panel_contribution_submission": "ownerUserId", "feedback_tickets": "reporterUserId",
    "achievement_suggestions": "submitterId", "activity_calendar_suggestions": "submitterId",
    "admin_audit_logs": "actorUserId", "feedback_agent_reviews": "actorUserId",
    "feedback_workflow_events": "actorUserId", "level_catalog_revisions": "actorUserId",
}
UID_FIELDS = set("""
userId ownerUserId actorUserId targetUserId authorUserId reporterUserId handlerUserId operatorAssigneeUserId
reviewerUserId submitterId createdBy updatedBy grantedBy publishedBy reviewedBy deletedBy withdrawnBy
authoredBy submittedBy rejectedBy approvedBy statusUpdatedBy
""".split())
NESTED = {
    "admin_audit_logs": "targetResource",
    "feedback_tickets": "messages.authorUserId parking.by",
    "notifications": "events.actorUserId",
    "star_completion": "state.userId",
    "operator_panel_contribution": "confirmations",
    "help_articles": "published.publishedBy",
    "help_article_revisions": "actor",
    "achievement_catalogs": "published.publishedBy history.publishedBy",
    "bond_catalogs": "published.publishedBy history.publishedBy",
    "changelog_entries": "workingRevision.authoredBy workingRevision.updatedBy workingRevision.submittedBy "
                         "workingRevision.rejectedBy publishedRevision.authoredBy publishedRevision.submittedBy "
                         "publishedRevision.approvedBy",
}
# Known non-account actors, limited to their own audit fields.
SYSTEM_ACTORS = {
    "system:release": {"changelog_entries"},
    "migration:20260830-admin-role-bindings": {"admin_role_bindings", "admin_audit_logs"},
    "migration:20260907-level-catalog": {"level_catalog", "level_catalog_revisions"},
    "migration:20261123-feedback-operator-workflow": {"feedback_access_grants", "feedback_workflow_events",
                                                   "admin_audit_logs"},
}


LEGACY_ACTOR_FIELDS = {
    "achievement_catalogs": {"history.publishedBy"},
    "admin_audit_logs": {"actorUserId"},
    "admin_role_bindings": {"grantedBy"},
    "bond_catalogs": {"published.publishedBy", "history.publishedBy"},
    "help_article_revisions": {"actor"},
    "help_articles": {"updatedBy"},
    "hub_media": {"ownerUserId"},
    "level_catalog": {"createdBy", "updatedBy"},
    "level_catalog_revisions": {"actorUserId"},
    "maayuan_diagnostic_issues": {"statusUpdatedBy"},
    "operator_panel_contribution_submission": {"reviewerUserId"},
}


def actor_proof(database, name, path, value, raw):
    prefix = "\0".join((database, name, path, value, "")).encode()
    return hashlib.sha256(prefix + raw).hexdigest()


def references(name, row, approved=None):
    if name in UID_KEYS:
        yield row["_id"]
    required = "userId" if name in USER_COLLECTIONS else OWNERS.get(name)
    if required and row.get(required) is None:
        yield None
    key = row["_id"]
    if (name in PREFIX_KEYS or name in ENCODED_KEYS) and isinstance(key, str) and ":" in key:
        uid = str(row.get("userId"))
        if name in ENCODED_KEYS:
            uid = base64.urlsafe_b64encode(uid.encode()).decode().rstrip("=")
        if not key.startswith(uid + ":"):
            yield None
    if name == "admin_audit_logs":
        resource = row.get("targetResource")
        if isinstance(resource, str) and resource.startswith(("admin_role_bindings/", "feedback_access_grants/")):
            yield resource.split("/", 1)[1]

    def walk(doc, prefix=""):
        for field, value in doc.items():
            if value is None:
                continue
            if field in UID_FIELDS or field in {"actor", "by", "user"}:
                if field in {"actorUserId", "createdBy", "updatedBy", "grantedBy", "authoredBy"} and (
                        isinstance(value, str) and name in SYSTEM_ACTORS.get(value, ())):
                    continue
                if name == "achievement_catalogs" and field == "publishedBy" and value == "":
                    continue
                if approved and prefix + field in LEGACY_ACTOR_FIELDS[name] and approved(prefix + field, value):
                    continue
                yield value
            elif isinstance(value, dict):
                yield from walk(value, prefix + field + ".")
            elif isinstance(value, list):
                for item in value:
                    if isinstance(item, dict):
                        yield from walk(item, prefix + field + ".")

    yield from walk(row)


def verify_owners(target, collections, proofs=()):
    users = set()
    for row in target["identity"]["maa_user"].find({}, {"_id": 1}):
        key = row["_id"]
        require(isinstance(key, ObjectId) or (isinstance(key, str) and key.strip() and not ObjectId.is_valid(key)),
                "invalid or ambiguous maa_user UID")
        users.add(str(key))
    missing = {}
    expected, seen = set(proofs), set()
    hub = target["business"]
    for name in sorted(collections):
        fields = UID_FIELDS | set(NESTED.get(name, "").split())
        if name in OWNERS:
            fields.add(OWNERS[name])
        review = expected and name in LEGACY_ACTOR_FIELDS
        raw = hub[name].with_options(codec_options=DEFAULT_RAW_BSON_OPTIONS)

        def approved(path, value):
            if not isinstance(value, str) or not value or "\0" in value or ObjectId.is_valid(value) or value in users:
                return False
            document = raw.find_one({"_id": {"$eq": row["_id"]}})
            require(document is not None, "missing legacy actor document")
            if name == "hub_media" and (document.get("privateStorage") or document.get("storageBackend")
                    or not document.get("mime", "").startswith("image/") or any(document.get(k) for k in (
                        "feedbackUpload", "feedbackTicketId", "diagnosticEventId", "contributionRequestKey"))):
                return False
            proof = actor_proof(hub.name, name, path, value, document.raw)
            if proof not in expected:
                return False
            seen.add(proof)
            return True

        with hub[name].find({}, sorted(fields)) as rows:
            for row in rows:
                if any(not isinstance(uid, (str, ObjectId)) or str(uid) not in users
                       for uid in references(name, row, approved if review else None)):
                    missing[name] = missing.get(name, 0) + 1
    require(not missing, "missing UID references (documents): " + json.dumps(missing))
    require(seen == expected, "unused legacy actor proofs")


def compare(expected, actual, label):
    changed = sorted(k for k in expected.keys() | actual.keys() if expected.get(k) != actual.get(k))
    if changed:
        # Collection/file names can carry user identifiers.
        refs = [hashlib.sha256(k.encode()).hexdigest()[:12] for k in changed[:5]]
        raise Stop(f"{label} mismatch: {len(changed)} entries, name hashes {refs}")


def transfer(root, uri, source, archive, target=None, reset_sessions=False):
    # Database Tools read credentials from a private config, never argv.
    url = urlsplit(uri)
    require(not url.username or "authSource=" in url.query, "explicit authSource required")
    with tempfile.NamedTemporaryFile(dir=root, mode="w") as config:
        json.dump({"uri": urlunsplit(url._replace(path="/"))}, config)
        config.flush()
        args = (["mongorestore", "--stopOnError", "--nsInclude", source + ".*",
                 "--nsFrom", source + ".*", "--nsTo", target + ".*"] if target else
                ["mongodump", "--db", source])
        if reset_sessions:
            args.append("--nsExclude=" + source + "." + SESSIONS if target else "--excludeCollection=" + SESSIONS)
        outcome = subprocess.run([*args, "--config", config.name, "--gzip", "--archive=" + str(archive)],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        require(outcome.returncode == 0, f"{args[0]} failed ({outcome.returncode}); inspect isolated target")


ROLES = ("identity", "business")
STEPS = {"capture": "new", "restore": "captured", "verify": "restored",
         "select": "verified", "seal": "selected", "reapprove": "selected"}


def approval_inputs(root, cfg, candidate, previous, approved):
    original = Path(cfg["target"]["profile"])
    require(candidate.is_absolute() and candidate == candidate.resolve()
            and candidate not in (original, Path(cfg["source"]["profile"]))
            and not candidate.is_relative_to(root)
            and all(not candidate.is_relative_to(cfg[side]["media"]) for side in ("source", "target"))
            and not re.search(r"[\x00-\x1f]", str(candidate)), "separate absolute candidate required")
    for path in (original, candidate):
        require(path.is_file() and not path.is_symlink() and not path.stat().st_mode & 0o077
                and path.stat().st_nlink == 1, "private profile required")
    before, after = original.read_bytes(), candidate.read_bytes()
    require(hashlib.sha256(before).hexdigest() == previous and hashlib.sha256(after).hexdigest() == approved,
            "profile approval digest mismatch")
    require(before.endswith(b"\n") and after.startswith(before), "original profile must remain byte-identical")

    def settings(raw):
        result = {}
        for line in raw.decode().split("\n"):
            if not line.strip() or line.lstrip().startswith(("#", ";")):
                continue
            key, _, value = line.partition("=")
            require(re.fullmatch("[A-Z_][A-Z_0-9]*", key) and key not in result and value
                    and value.strip() == value and not re.search(r"""["'\\#\x00\r]""", value),
                    "invalid or duplicate profile setting")
            result[key] = value
        return result

    base = settings(before)
    extra = settings(after[len(before):])
    require(base.get("YUANHUB_INSTANCE_PROFILE") == "controlled" and base.get("SPRING_PROFILES_ACTIVE") == "prod"
            and base.get("SHARE_PRIVATE_MEDIA_DIR") == cfg["target"]["media"]
            and not any(key.startswith("SHARE_COS_") for key in base), "unexpected base profile")
    for role, key in (("identity", "SPRING_DATA_MONGODB_URI"), ("business", "SHARE_MONGO_HUB_URI")):
        require(urlsplit(base[key]).path == urlsplit(cfg["target"][role]).path, "profile database mismatch")
    fixed = {"SHARE_MEDIA_CLEANUP_PAUSED": "true", "SHARE_COS_ENABLED": "true",
             "SHARE_COS_PUT_URL_TTL_SECONDS": "600", "SHARE_COS_GET_URL_TTL_SECONDS": "300",
             "SHARE_COS_CONTRIBUTION_DIRECT_UPLOAD": "true"}
    fields = {"YUANHUB_DOCUMENTS_SHA256", "SHARE_COS_REGION", "SHARE_COS_BUCKET",
              "SHARE_COS_SECRET_ID", "SHARE_COS_SECRET_KEY"}
    require(not base.keys() & extra.keys() and extra.keys() == fixed.keys() | fields
            and fixed.items() <= extra.items(), "only approved document, cleanup and COS additions allowed")
    pin = extra["YUANHUB_DOCUMENTS_SHA256"]
    require(re.fullmatch("[0-9a-f]{64}", pin), "invalid document pin")
    bundle = candidate.parent / "documents" / (pin + ".json")
    require(bundle.resolve() == bundle and bundle.is_file() and bundle.stat().st_size <= 4 * 1024 * 1024,
            "invalid document bundle")
    payload = bundle.read_bytes()
    require(hashlib.sha256(payload).hexdigest() == pin and isinstance(doc := json.loads(payload), dict)
            and doc.get("approved") is True, "invalid document bundle")
    return hashlib.sha256(str(candidate).encode()).hexdigest() + approved


def run(root, args, stack):
    action = args.action
    require(root.is_dir() and root.stat().st_mode & 0o077 == 0, "private batch directory required")
    lock = stack.enter_context((root / ".lock").open("a"))
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    state = root / "state.json"
    snapshot = state.read_bytes() if state.exists() else None
    data = json.loads(snapshot) if snapshot is not None else {"phase": "new", "selected": "source"}
    phase = data["phase"]
    if action == "status":
        print(phase, data["selected"])
        if "maa_user" in data:
            print("maa_user", json.dumps(data["maa_user"]))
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
    backup = root / "state.before-reapproval.json"

    def bound_inputs(original):
        if "approvedTargetProfile" not in data:
            return original
        require(action != "reapprove", "target profile already reapproved")
        candidate = Path(data["approvedTargetProfile"])
        # Extend rather than replace the original inputs. Older tools must fail closed.
        return original + digest(backup) + approval_inputs(root, cfg, candidate, original[-64:], data["inputs"][-64:])

    fingerprint = bound_inputs(fingerprint)
    require(phase == "new" or fingerprint == data["inputs"], "plan or deployment profile changed")
    if action == "reapprove":
        require(data["selected"] == "target" and args.original_sha256 == fingerprint[-64:],
                "selected target and original approval digest required")
        approval = approval_inputs(root, cfg, args.profile, args.original_sha256, args.approved_sha256)
        prior = hashlib.sha256(snapshot).hexdigest()
    if action == "profile":
        print(data.get("approvedTargetProfile", cfg["target"]["profile"])
              if data["selected"] == "target" else cfg["source"]["profile"])
        return
    dbs = {}
    names = set()
    source = cfg["source"]
    shared = "sharedIdentity" in source
    legacy = source.get("legacyIdentity", False)
    reset_sessions = source.get("resetLoginSessions", False)
    legacy_indexes = source.get("legacyBusinessIndexes", False)
    proofs = source.get("legacyActorProofs", [])
    require(isinstance(proofs, list) and (legacy or not proofs)
            and all(isinstance(p, str) and re.fullmatch("[0-9a-f]{64}", p) for p in proofs)
            and len(set(proofs)) == len(proofs), "invalid legacy actor proofs")
    require(all(isinstance(v, bool) for v in (legacy, reset_sessions, legacy_indexes)) and (not legacy or shared),
            "invalid legacyIdentity, resetLoginSessions or legacyBusinessIndexes mode")
    require(shared != ("identity" in source) and (shared or "sharedIdentityDatabase" not in source)
            and not {"sharedIdentity", "sharedIdentityDatabase"}.intersection(cfg["target"]),
            "choose exactly one source identity mode; shared identity is source-only")
    for side in media:
        dbs[side] = {}
        for role in ROLES:
            from_shared = shared and side == "source" and role == "identity"
            uri = cfg[side]["sharedIdentity" if from_shared else role]
            require(isinstance(uri, str) and uri.startswith("mongodb://"), "explicit Mongo URI required")
            if from_shared:
                url = urlsplit(uri)
                require(not url.username or "authSource=" in url.query, "explicit authSource required")
            client = stack.enter_context(MongoClient(uri, connect=False, serverSelectionTimeoutMS=5000))
            db = client.get_default_database()
            name = db.name
            require(re.fullmatch(r"[A-Za-z0-9_]{1,63}", name) and name.lower() not in
                    {"local", "admin", "config"} | names, "reserved or duplicate database")
            if from_shared:
                require(name == source.get("sharedIdentityDatabase", "MaaBackend")
                        and name.lower() != "hubbackend", "unexpected shared identity database")
            else:
                require(name.lower() != "maabackend", "reserved or duplicate database")
            if side == "target":
                require(name.startswith(("yuanhub_stage_", "yuanhub_test_")), "fresh target name required")
            names.add(name.lower())
            dbs[side][role] = db

    def save(new_phase, selected="source"):
        data.update(phase=new_phase, selected=selected, inputs=fingerprint)
        with tempfile.NamedTemporaryFile(mode="w", dir=root, prefix=".state.", delete=False) as out:
            tmp = Path(out.name)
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
            if shared and side == "source" and role == "identity":
                if legacy:
                    legacy_headers(dbs[side][role])
                    continue
                expected = {name: data[role][name] for name in FROZEN}
                compare(expected, inventory(dbs[side][role], FROZEN), "source frozen identity")
            else:
                business_source = side == "source" and role == "business"
                reset = data["resetSessions"] if reset_sessions and business_source else None
                actual = inventory(dbs[side][role], reset=reset, legacy_indexes=legacy_indexes and business_source)
                compare(data[role], actual, side + " " + role)
        compare(data["media"], media_index(media[side]), side + " media")

    def verify_target():
        if shared:
            verify_shared(root, dbs["target"]["identity"], data["archives"])
        verify_owners(dbs["target"], data["business"], proofs)

    # Once the candidate is selected, observed data drift is evidence that
    # write isolation may have failed, even if someone later undoes the write.
    if phase == "selected":
        if action == "reapprove":
            # Preserve the original inode even if verification blocks the batch.
            # After a crash only the very same snapshot may be reused.
            require(digest(state) == prior, "state changed before verification")
            if not backup.exists():
                os.link(state, backup)
            require(backup.samefile(state) and digest(backup) == prior, "conflicting approval evidence")
        try:
            check("source")
            check("target")
            if action == "reapprove":
                verify_target()
        except Stop:
            save("blocked", "target")
            raise
        if action == "reapprove" or "approvedTargetProfile" in data:
            original = digest(plan) + digest(Path(source["profile"])) + digest(Path(cfg["target"]["profile"]))
            require(bound_inputs(original) == fingerprint, "batch inputs changed during verification")
        if action == "reapprove":
            require(backup.samefile(state) and digest(backup) == prior, "state changed during verification")
            require(approval_inputs(root, cfg, args.profile, args.original_sha256, args.approved_sha256) == approval,
                    "candidate changed during verification")
            data["approvedTargetProfile"] = str(args.profile)
            fingerprint += prior + approval
            save("selected", "target")
            print("TARGET_PROFILE_SHA256=" + args.approved_sha256)
        elif action == "seal":
            save("sealed", "target")
        else:
            save("rolled-back")
    elif action == "capture":
        data["media"] = media_index(media["source"])
        data["archives"] = {}
        for role in ROLES:
            db = dbs["source"][role]
            if shared and role == "identity":
                capture_shared(root, db, data, legacy)
                continue
            reset = reset_sessions and role == "business"
            data[role] = inventory(db, reset=data.setdefault("resetSessions", {}) if reset else None,
                                   legacy_indexes=legacy_indexes and role == "business")
            require(data[role], f"empty source {role}")
            archive = root / (role + ".gz")
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                part = Path(tmp) / "dump"
                transfer(root, cfg["source"][role], db.name, part, reset_sessions=reset)
                part.replace(archive)
            data["archives"][role] = digest(archive)
        check("source")
        save("captured")
    elif action == "restore":
        check("source")
        for role in ROLES:
            if shared and role == "identity":
                for name in SHARED:
                    require(digest(shared_file(root, name)) == data["archives"][name], "archive checksum mismatch")
            else:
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
                if shared and role == "identity":
                    restore_shared(root, db)
                else:
                    reset = reset_sessions and role == "business"
                    origin = dbs["source"][role]
                    transfer(root, cfg["target"][role], origin.name, root / (role + ".gz"), db.name, reset)
                    if reset:
                        header = definitions(origin, [SESSIONS])[SESSIONS].decode()
                        require(empty_summary(BSON.encode(header)) == data[role][SESSIONS], "session definition changed")
                        db.create_collection(SESSIONS, check_exists=False, **header["options"])
                        db.command("createIndexes", SESSIONS, indexes=[
                            i for i in header["indexes"] if i["name"] != "_id_"])
                    if legacy_indexes and role == "business":
                        db.command("createIndexes", "hub_media", indexes=[MEDIA_INDEX])
                        for name, indexes in NEW_BUSINESS.items():
                            db.create_collection(name, check_exists=False)
                            db.command("createIndexes", name, indexes=indexes)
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
        verify_target()
        save({"verify": "verified", "select": "selected"}[action],
             "source" if action == "verify" else "target")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=[*STEPS, "rollback", "status", "profile"])
    parser.add_argument("batch", type=Path)
    parser.add_argument("--confirm", choices=["offline-independent", "no-writes", "before-first-write", "reapprove-no-writes"])
    parser.add_argument("--profile", type=Path)
    parser.add_argument("--original-sha256")
    parser.add_argument("--approved-sha256")
    args = parser.parse_args()
    try:
        if args.action not in ("status", "profile"):
            expected = {"rollback": "no-writes", "seal": "before-first-write",
                        "reapprove": "reapprove-no-writes"}.get(args.action, "offline-independent")
            require(args.confirm == expected, "required --confirm " + expected)
        approvals = (args.profile, args.original_sha256, args.approved_sha256)
        require(all(approvals) if args.action == "reapprove" else not any(v is not None for v in approvals),
                "profile and both approval digests required only for reapprove")
        with ExitStack() as stack:
            run(args.batch.resolve(), args, stack)
    except (Stop, OSError, KeyError, TypeError, ValueError, PyMongoError, BSONError, EOFError,
            StopIteration, shutil.Error) as exc:
        sys.exit(str(exc) if isinstance(exc, Stop) else f"paused: {type(exc).__name__}")

"""Read-only MongoDB preflight. Report only manifest identifiers and counts."""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import sys

from pymongo import MongoClient
from pymongo.errors import OperationFailure, PyMongoError


PLAN = Path(__file__).resolve().parents[1] / "server/src/indexes.json"


def allows(privileges, database, table, action):
    for grant in privileges:
        resource = grant["resource"]
        if (resource.get("anyResource") is True or
                (resource.get("db") in ("", database) and resource.get("collection") in ("", table))):
            if action in grant["actions"] or "anyAction" in grant["actions"]:
                return True
    return False


def differences(actual, spec):
    if list(actual["key"].items()) != list(spec["key"].items()):
        yield "key"
    for field in ("unique", "sparse", "hidden", "prepareUnique"):
        if actual.get(field, False) != spec.get(field, False):
            yield field
    for field in ("expireAfterSeconds", "partialFilterExpression", "collation"):
        if actual.get(field) != spec.get(field):
            yield field


def duplicate_counts(collection, spec):
    pipeline = []
    if "partialFilterExpression" in spec:
        pipeline.append({"$match": spec["partialFilterExpression"]})
    if spec.get("sparse"):
        pipeline.append({"$match": {"$or": [{key: {"$exists": True}} for key in spec["key"]]}})
    # Missing and explicit null share a key. Array values need multikey expansion,
    # so block those rows instead of certifying a scalar grouping as complete.
    paths = ["$" + key for key in spec["key"]]
    pipeline.extend([
        {"$group": {
            "_id": [{"$ifNull": [path, None]} for path in paths],
            "rows": {"$sum": 1},
            "arrays": {"$sum": {"$cond": [{"$or": [{"$isArray": path} for path in paths]}, 1, 0]}},
        }},
        {"$group": {
            "_id": None,
            "duplicates": {"$sum": {"$cond": [{"$gt": ["$rows", 1]}, 1, 0]}},
            "arrays": {"$sum": "$arrays"},
        }},
    ])
    result = next(collection.aggregate(pipeline, allowDiskUse=False), None)
    return (result["duplicates"], result["arrays"]) if result else (0, 0)


def current_indexes(collection):
    try:
        return {item["name"]: item for item in collection.list_indexes()}
    except OperationFailure as exc:
        if exc.code == 26:  # NamespaceNotFound
            return {}
        raise


def required_actions(batch, specs, data, runtime, auto):
    if data:
        yield "listIndexes"
        if batch["action"] == "createIndex" and any(s.get("unique") for s in specs):
            yield "find"
    if runtime:
        if batch["action"] == "createIndex" and (
                batch["phase"] != "startup" or auto or any(s.get("always") for s in specs)):
            yield "createIndex"
        if "inspect" in batch:
            yield batch["inspect"]
        if not auto and "inspectIfAutoOff" in batch:
            yield batch["inspectIfAutoOff"]


def inspect(db, role, plan, check, auto):
    issues = 0
    checked = 0

    def report(*details):
        nonlocal issues
        issues += 1
        print(role, *details)

    try:
        info = db.command("connectionStatus", showPrivileges=True)["authInfo"]
        if not info["authenticatedUsers"]:
            report("未验证身份")
        privileges = info["authenticatedUserPrivileges"]
    except (PyMongoError, KeyError):
        report("无法读取当前身份权限")
        privileges = None

    data = check in ("all", "data")
    runtime = check != "data"
    for batch in plan.values():
        if batch["database"] != role:
            continue
        importer = batch.get("actor") == "import"
        if check in ("service", "import") and importer != (check == "import"):
            continue
        phase, action = batch["phase"], batch["action"]
        for table, specs in batch["collections"].items():
            checked += len(specs)
            collection = db[table]
            for permission in sorted(set(required_actions(batch, specs, data, runtime, auto))):
                if privileges is not None and not allows(privileges, db.name, table, permission):
                    report(phase, table, "缺少权限", permission)
            if not data and action != "dropIndex":
                continue
            try:
                actual = current_indexes(collection)
            except PyMongoError:
                report(phase, table, "无法列出索引")
                actual = None
            if table == "sub_accounts" and actual and "idx_sub_user_account_name_unique" in actual:
                report(phase, table, "旧索引残留 idx_sub_user_account_name_unique")
            for spec in specs:
                name = spec["name"]
                if actual is not None:
                    if spec.get("alias") in actual:
                        name = spec["alias"]
                    index = actual.get(name)
                    if index is not None:
                        mismatch = list(differences(index, spec))
                        if mismatch:
                            report(phase, table, name, "定义冲突", ",".join(mismatch))
                        if action == "dropIndex":
                            report(phase, table, name, "历史索引残留，须先核清")
                            if (runtime and privileges is not None and index.get("unique")
                                    and list(index["key"]) == list(spec["key"])
                                    and not allows(privileges, db.name, table, action)):
                                report(phase, table, "缺少权限", action)
                    elif action == "createIndex":
                        report(phase, table, name, "缺少索引")
                if data and action == "createIndex" and spec.get("unique"):
                    try:
                        duplicates, arrays = duplicate_counts(collection, spec)
                    except PyMongoError:
                        report(phase, table, name, "唯一键聚合失败")
                        continue
                    if duplicates:
                        report(phase, table, name, "重复键组数", duplicates)
                    if arrays:
                        report(phase, table, name, "含数组的文档数，须另核多键", arrays)
    if not checked:
        report("没有对应的索引定义")
    print(role, check, "清单项", checked, "问题数", issues)
    return issues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", choices=("all", "data", "service", "import"), default="all")
    parser.add_argument("--auto-off", action="store_true", help="按关闭自动建索引时的运行权限核对")
    args = parser.parse_args()
    check = args.check
    plan = json.loads(PLAN.read_bytes())
    roles = ("business",) if check == "import" else ("identity", "business")
    with ExitStack() as stack:
        targets = {}
        for role in roles:
            key = f"YH_INDEX_{role.upper()}_URI"
            uri = os.environ.get(key)
            if not uri or not uri.startswith(("mongodb://", "mongodb+srv://")):
                raise SystemExit(f"须显式提供 {key}")
            client = stack.enter_context(MongoClient(uri, connect=False, serverSelectionTimeoutMS=5000))
            db = client.get_default_database()
            if not re.fullmatch(r"yuanhub_stage_[A-Za-z0-9_]+", db.name):
                raise SystemExit("只允许显式指定暂存库")
            targets[role] = db
        if len({db.name.lower() for db in targets.values()}) != len(targets):
            raise SystemExit("身份库与业务库必须独立")
        return int(sum(inspect(db, role, plan, check, not args.auto_off) for role, db in targets.items()) != 0)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, PyMongoError, KeyError, TypeError, ValueError):
        sys.exit("核对未完成，请核查清单、目标配置、认证和可达性")

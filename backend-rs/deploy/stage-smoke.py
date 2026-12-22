#!/usr/bin/env python3
"""只在已选中、尚未封存的搬迁批次上执行只读核对。禁止在这里启动应用或注入会话。"""
import fcntl
import hashlib
import json
from pathlib import Path
import re
import sys
from urllib.parse import urlsplit

from bson import ObjectId
from pymongo import MongoClient
from pymongo.errors import PyMongoError


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def digest(path):
    require(path.is_file() and not path.is_symlink(), "批次文件无效")
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def smoke(root):
    plan = root / "plan.json"
    require(root.is_absolute() and root.resolve() == root and not root.stat().st_mode & 0o077
            and not plan.stat().st_mode & 0o077, "需要受保护的批次绝对路径")
    with (root / ".lock").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        state = json.loads((root / "state.json").read_bytes())
        require((state["phase"], state["selected"]) == ("selected", "target"), "仅允许 selected target")
        cfg = json.loads(plan.read_bytes())
        target = cfg["target"]
        inputs = digest(plan) + digest(Path(cfg["source"]["profile"]))
        path = Path(target["profile"])
        if "approvedTargetProfile" in state:
            inputs += digest(path) + digest(root / "state.before-reapproval.json")
            path = Path(state["approvedTargetProfile"])
            require(path.is_absolute() and path.resolve() == path and not path.stat().st_mode & 0o077
                    and path.stat().st_nlink == 1, "重新审批的配置路径或权限无效")
            inputs += hashlib.sha256(str(path).encode()).hexdigest()
        require(path.is_file() and not path.is_symlink(), "目标配置文件无效")
        raw = path.read_bytes()
        pin = hashlib.sha256(raw).hexdigest()
        require(state["inputs"] == inputs + pin, "批次输入已变化")
        # The mover and service can have different hosts and credentials. Compare explicit DB roles.
        profile = raw.decode().splitlines()
        for role, key in (("identity", "SPRING_DATA_MONGODB_URI"), ("business", "SHARE_MONGO_HUB_URI")):
            paths = [urlsplit(line.partition("=")[2]).path for line in profile if line.startswith(key + "=")]
            require(paths == [urlsplit(target[role]).path], "目标配置与批次库名不符")
        with MongoClient(target["identity"], connect=False, serverSelectionTimeoutMS=5000) as identity, \
             MongoClient(target["business"], connect=False, serverSelectionTimeoutMS=5000) as business:
            users, hub = identity.get_default_database(), business.get_default_database()
            require(users.name.lower() != hub.name.lower()
                    and all(re.fullmatch(r"yuanhub_stage_[A-Za-z0-9_]+", db.name) for db in (users, hub)),
                    "只允许两个不同的暂存库")
            for role, db in (("identity", users), ("business", hub)):
                hello = db.command("hello")
                require(hello.get("setName") and hello.get("maxWireVersion", 0) >= 13,
                        "需要支持快照读取的副本集")
                expected = state[role]
                require(set(db.list_collection_names()) == set(expected), "集合清单变化")
                for name, (count, _) in expected.items():
                    require(db[name].count_documents({}) == count, "文档计数变化")
            require("maa_user" in state["identity"] and "sub_accounts" in state["business"],
                    "请核对两库职责和身份拆分结果")
            checked = 0
            for account in hub.sub_accounts.find({}, {"userId": 1}).sort("_id", 1).limit(100):
                owner = account["userId"]
                require(isinstance(owner, str) and owner, "子账号归属格式无效")
                uid = ObjectId(owner) if ObjectId.is_valid(owner) else owner
                require(users.maa_user.find_one({"_id": uid}, {"_id": 1}), "抽样子账号缺失身份")
                checked += 1
            require(checked, "未找到可复核的子账号")
        media = Path(target["media"])
        require(media.resolve() == media and media.is_dir(), "私有附件根无效")
        for name, expected in state["media"].items():
            path = media / name
            require(path.resolve() == path and path.is_relative_to(media) and digest(path) == expected,
                    "私有附件校验失败")
        print(f"已核对两库集合和计数、{checked} 个子账号归属及 {len(state['media'])} 个附件")
        print("TARGET_PROFILE_SHA256=" + pin)


if __name__ == "__main__":
    require(len(sys.argv) == 2, "用法 stage-smoke.py <批次绝对路径>")
    try:
        smoke(Path(sys.argv[1]))
    except (KeyError, TypeError, ValueError, OSError, PyMongoError):
        raise SystemExit("只读核对失败，请检查批次、只读权限和暂存库。保持停写。") from None

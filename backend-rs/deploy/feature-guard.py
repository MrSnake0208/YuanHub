#!/usr/bin/env python3
"""离线切换只接收既有批准快照，不在换服务时修改功能或分享代次。"""
from datetime import datetime, timezone
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import shutil
import socket
import sys
import tempfile
from urllib.parse import parse_qs, urlsplit

PREFIX = "YUANHUB_FEATURE_"
PROFILE = "YUANHUB_INSTANCE_PROFILE"
DOCUMENTS = "YUANHUB_DOCUMENTS_SHA256"
PRESET = PREFIX + "PRESET"
HEADER = "key\tenvName\ttype\tfull\tcore\tpolicy\tpublic\trequires\tsince"
PROTECTIONS = "# protections=I1,I2,I3,I4,I5,I6,I7,I8,I9,T1,T2,T3,T4"
BASE_FEATURES = {
    "publicMediaUpload": (PREFIX + "PUBLIC_MEDIA_UPLOAD", True),
    "samplePosts": (PREFIX + "SAMPLE_POSTS", False),
    "externalAnalysis": (PREFIX + "EXTERNAL_ANALYSIS", True),
}
SHARE_FEATURES = {
    "onlineShare": (PREFIX + "ONLINE_SHARE", True),
    "shareOperatorBox": (PREFIX + "SHARE_OPERATOR_BOX", True),
    "shareStarBag": (PREFIX + "SHARE_STAR_BAG", True),
    "crossUserVisibility": (PREFIX + "CROSS_USER_VISIBILITY", True),
    **BASE_FEATURES,
}
TOOLS = {
    "thirdPartyConnections": (PREFIX + "THIRD_PARTY_CONNECTIONS", True),
    "operatorMatch": (PREFIX + "OPERATOR_MATCH", True),
    "syncDownload": (PREFIX + "SYNC_DOWNLOAD", True),
    "dataSync": (PREFIX + "DATA_SYNC", True),
    "taskExecution": (PREFIX + "TASK_EXECUTION", True),
    "diagnosticsIntake": (PREFIX + "DIAGNOSTICS_INTAKE", False),
}
FEATURES = {**SHARE_FEATURES, **TOOLS}
DEPENDENCIES = {**{key: "thirdPartyConnections" for key in TOOLS if key != "thirdPartyConnections"},
                "shareOperatorBox": "onlineShare", "shareStarBag": "onlineShare",
                "samplePosts": "crossUserVisibility"}
MODES = ("full", "structured", "disabled")
VIEWS = {"operator": "shareOperatorBox", "star": "shareStarBag"}
SLOTS = ("blue", "green")
PERMIT = Path("/run/yuanhub-rust-upgrade.json")


def require(condition, message):
    if not condition:
        raise SystemExit("Feature guard: " + message)


def read_env(path, kind):
    result = {}
    for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
        if not line.strip() or line.lstrip().startswith(("#", ";")):
            continue
        name, _, value = line.partition("=")
        error = f"{path.name}:{number} invalid, duplicate or misplaced setting"
        require(re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", name) and name not in result, error)
        require(value and value.strip() == value and not re.search(r"""["'\\#\x00\r]""", value), error)
        require(name.startswith(PREFIX) == (kind == "features"), error)
        require(name != DOCUMENTS or (kind == "backend" and re.fullmatch("[0-9a-f]{64}", value)), error)
        require(name != PROFILE or (kind == "backend" and value == "controlled"), error)
        result[name] = value
    return result


def document_pin(root, backend):
    pin = backend.get(DOCUMENTS)
    require(pin or not backend.get(PROFILE), "controlled instance needs an approved document bundle")
    if pin:
        path = root / "shared/documents" / (pin + ".json")
        require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 4 * 1024 * 1024,
                "missing document bundle")
        payload = path.read_bytes()
        require(hashlib.sha256(payload).hexdigest() == pin and json.loads(payload).get("approved") is True,
                "invalid or unapproved document bundle")
    return pin or ""


def validate_manifest(lines):
    require(lines and lines[0] == HEADER, "invalid feature manifest")
    features = FEATURES
    require(lines[-1] == PROTECTIONS, "功能保护声明不完整")
    lines = lines[:-1]
    seen = set()
    for line in lines[1:]:
        fields = line.split("\t")
        key = fields[0]
        require(len(fields) == 9 and key in features and key not in seen and fields[-1],
                "unknown or duplicate feature, unsupported protection or malformed manifest")
        name, public = features[key]
        spec = ["ENUM(full|structured|disabled)", "full", "disabled"] if key == "onlineShare" else ["BOOL", "true", "false"]
        dep = DEPENDENCIES.get(key, "-")
        policy = "COMPAT" if key == "dataSync" else "STRICT"
        require((dep == "-" or dep in seen) and fields[1:-1] == [name, *spec, policy, str(public).lower(), dep],
                f"incompatible feature declaration: {key}")
        seen.add(key)
    require(seen == features.keys(), "功能注册不完整")


def digest(values):
    text = "".join(f"{key}={values[key]}\n" for key in sorted(values))
    return hashlib.sha256(text.encode()).hexdigest()


def fingerprint(inputs):
    return "sha256:" + digest(inputs) if inputs else ""


def resolve(profile, inputs):
    require(not profile or PRESET in inputs, "controlled instance requires explicit PRESET")
    preset = inputs.get(PRESET, "full")
    require(preset in ("full", "core"), "invalid PRESET")
    features = FEATURES
    supported = {name for name, _ in features.values()} | {PRESET}
    require(inputs.keys() <= supported, "unsupported feature")
    values, visible, items = {}, {}, {}
    for key, (name, public) in features.items():
        allowed = MODES if key == "onlineShare" else ("true", "false")
        if name in inputs:
            value, source = inputs[name], "override"
            require(value in allowed, f"invalid value for {name}")
        elif profile and key != "dataSync":
            value, source = allowed[-1], "controlled-default"
        else:
            value, source = (allowed[0] if preset == "full" else allowed[-1]), f"preset({preset})"
        if values.get(DEPENDENCIES.get(key)) in ("false", "disabled") and source != "controlled-default":
            value, source = "false", "dependency"
        values[key] = value
        if public:
            visible[key] = value
        items[key] = dict(value=value if key == "onlineShare" else value == "true", source=source)
    return dict(schema_version=1, instance_profile=profile or "uncontrolled", items=items,
                input_fingerprint=fingerprint(inputs), full_revision="f-" + digest(values),
                public_revision="p-" + digest(visible))


def share_modes(config):
    items = config["items"]
    return {view + "_mode": items["onlineShare"]["value"] if items[key]["value"] else "disabled"
            for view, key in VIEWS.items()}


def validate_share_shape(state):
    require(state.keys() == {"epoch", "operator", "star", "locked", "operator_mode", "star_mode"}
            and state["locked"] is False and type(state["epoch"]) is int and 1 <= state["epoch"] < 2**63
            and all(type(state[v]) is int and 0 <= state[v] <= state["epoch"]
                    and (state[v] > 0 or state[v + "_mode"] != "disabled") for v in VIEWS)
            and all(state[v + "_mode"] in MODES for v in VIEWS), "invalid approved share state")


def validate_share(state, config):
    validate_share_shape(state)
    require(share_modes(config).items() <= state.items(), "share modes differ from approved inputs")



def sha(path):
    require(path.is_file() and not path.is_symlink(), "文件缺失或为链接")
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def approved(root):
    shared = root / "shared"
    state = shared / "state"
    require(not os.path.lexists(state / "share-transition.json") and
            not os.path.lexists(shared / "features.env.applying"), "须先按原批准指纹恢复未完成的变更")
    backend = read_env(shared / "backend.env", "backend")
    require(backend.get("YUANHUB_RELEASE_METADATA_TOKEN"), "缺发布凭据")
    require("SPRING_APPLICATION_JSON" not in backend, "禁止通过高优先级配置覆盖槽位环境")
    profile = backend.get(PROFILE)
    pin = document_pin(root, backend)
    path = shared / "features.env"
    managed = root / "state/features-managed"
    require(path.is_symlink() and managed.is_symlink() and managed.resolve().parent == root / "history"
            and path.resolve() == managed.resolve() / "features.env", "未找到受管快照")
    record = json.loads((managed / "feature-config.json").read_bytes())
    validate_manifest(record["manifest"])
    inputs = read_env(path, "features")
    config = resolve(profile, inputs)
    require(config == record["config"], "实例配置与批准记录不符")
    share = record["share_state"]
    validate_share(share, config)
    for past in (root / "history").glob("*/feature-config.json"):
        history = json.loads(past.read_bytes())
        if "share_state" in history:
            old = history["share_state"]
            validate_share(old, history["config"])
            require(all(share[k] >= old[k] for k in ("epoch", *VIEWS)), "分享代次回退")
    lock = state / "share-content.lock"
    epoch = state / "share-content-epoch"
    proof = state / "share-content.sha256"
    require(lock.is_file() and not lock.is_symlink() and not proof.is_symlink()
            and sha(epoch) == proof.read_text() and epoch.read_bytes() == json.dumps(share, sort_keys=True).encode(),
            "分享状态或摘要不符")
    return inputs, dict(feature_config=config, share_state=share, documents_sha256=pin), record["manifest"]


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "构建清单键重复")
    return obj


def manifest(directory, expected):
    path = directory / "build-manifest.json"
    require(sha(path) == expected, "构建清单摘要不符")
    doc = json.loads(path.read_bytes(), object_pairs_hook=unique)
    build = doc["build"]
    require(type(doc["schemaVersion"]) is int and doc["schemaVersion"] == 1
            and re.fullmatch("[0-9a-f]{40}", doc["commit"])
            and re.fullmatch(r"v\d+\.\d+\.\d+(?:-[a-zA-Z0-9.]+)?", doc["version"])
            and re.fullmatch(r"[a-zA-Z0-9._+-]+", doc["productVersion"])
            and isinstance(build["runId"], str) and build["runId"]
            and type(build["attempt"]) is int and build["attempt"] > 0
            and datetime.fromisoformat(build["builtAt"].replace("Z", "+00:00")).tzinfo == timezone.utc
            and build["cargoFeatures"] == [], "构建信息缺失、版本无效或启用了额外 feature（含 parity-clock）")
    features = doc["features"]
    tsv = directory / "feature-settings.tsv"
    require(features["file"] == tsv.name and features["sha256"] == sha(tsv), "功能声明摘要不符")
    lines = tsv.read_text().splitlines()
    validate_manifest(lines)
    files = {path.name, tsv.name}
    for item in doc["binaries"]:
        name = item["name"]
        require(name in ("yuanhub-server", "feedback_retention", "panel_rules_maintenance")
                and name not in files, "未知或重复二进制")
        verify_file(directory / name, item)
        files.add(name)
    require("yuanhub-server" in files, "缺主程序")
    resources = set()
    for item in doc["resources"]:
        name = item["path"]
        require(re.fullmatch(r"portrait-normalizer/(?:[a-zA-Z0-9_-]+/)*[a-zA-Z0-9_-]+(?:\.[a-zA-Z0-9_-]+)+", name)
                and name not in resources, "资源路径无效或重复")
        verify_file(directory / name, item)
        resources.add(name)
    folder = directory / "portrait-normalizer"
    require("portrait-normalizer/config.json" in resources, "缺图像处理配置")
    required = {"normalize.py", "config.json", "requirements.txt", "models/anime-face-v1.4-s.onnx"}
    required.update(ref["path"] for ref in json.loads((folder / "config.json").read_bytes())["references"])
    require(resources == {"portrait-normalizer/" + name for name in required}, "图像处理资源与清单不符")
    model = sha(folder / "models/anime-face-v1.4-s.onnx")
    require(f'MODEL_SHA256 = "{model}"' in (folder / "normalize.py").read_text().splitlines(), "模型摘要不符")
    return doc, lines, files | resources


def verify_file(path, item):
    require(path.resolve() == path and sha(path) == item["sha256"] and type(item["bytes"]) is int
            and path.stat().st_size == item["bytes"] > 0, "交付物路径、大小或摘要不符")


def runtime(root, directory):
    import sysconfig
    folder = directory / "portrait-normalizer"
    abi = (sys.executable, sys.version, sysconfig.get_platform(), sysconfig.get_config_var("SOABI"))
    key = hashlib.sha256(repr(abi).encode() + b"\0" + (folder / "requirements.txt").read_bytes()).hexdigest()
    cache = root / "state/portrait-runtime"
    venv = (cache / ("env-" + key)).resolve(strict=True)
    require(venv.parent == cache and venv.name.startswith("venv.") and (venv / "bin/python").is_file(),
            "须离线预置匹配的图像处理环境")
    return venv


def release(root, directory, expected, registry, install=False):
    require(directory.resolve() == directory, "交付目录必须为规范绝对路径")
    doc, lines, files = manifest(directory, expected)
    require(lines == registry, "功能注册与现有批准的基线不同，应单独升级")
    destination = root / "rust-releases" / doc["version"]
    if install:
        build = doc["build"]
        for key, value in (("RELEASE_COMMIT", doc["commit"]), ("RELEASE_VERSION", doc["version"]),
                           ("PRODUCT_VERSION", doc["productVersion"]), ("BUILD_RUN_ID", build["runId"]),
                           ("BUILD_ATTEMPT", str(build["attempt"])), ("EXPECTED_TARGET", doc["platform"]["target"]),
                           ("EXPECTED_RUNTIME", doc["platform"]["runtime"])):
            require(value and os.environ[key] == value, key + " 与获批批次不符")
        if not os.path.lexists(destination):
            with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
                stage = Path(tmp)
                for name in files:
                    target = stage / name
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(directory / name, target)
                    target.chmod(0o550 if "/" not in name and "." not in name else 0o440)
                manifest(stage, expected)
                (stage / "portrait-normalizer/.venv").symlink_to(runtime(root, stage))
                stage.chmod(0o2750)
                stage.rename(destination)
        return release(root, destination, expected, registry)
    require(directory == destination and (directory / "portrait-normalizer/.venv").resolve(strict=True)
            == runtime(root, directory), "发布目录或运行环境不符")
    for path in directory.rglob("*"):
        if path == directory / "portrait-normalizer/.venv":
            continue
        require(not path.is_symlink() and (path.is_dir() or str(path.relative_to(directory)) in files)
                and not path.stat().st_mode & 0o022, "发布目录有未登记文件或不安全权限")
    require(os.access(directory / "yuanhub-server", os.X_OK), "主程序不可执行")
    return doc


def loopback():
    address = socket.gethostbyname("localhost")
    require(ipaddress.ip_address(address).is_loopback, "本地回环配置无效")
    return address


def slot_env(root, slot, doc, digest):
    port = 8080 + SLOTS.index(slot)
    directory = root / "rust-releases" / doc["version"]
    return dict(SERVER_ADDRESS=loopback(), SERVER_PORT=str(port),
                MANAGEMENT_SERVER_ADDRESS=loopback(), MANAGEMENT_SERVER_PORT=str(port + 10000),
                YUANHUB_BINARY=str(directory / "yuanhub-server"), YUANHUB_MANIFEST_SHA256=digest,
                YUANHUB_BACKEND_VERSION=doc["version"], YUANHUB_PRODUCT_VERSION=doc["productVersion"],
                SHARE_PORTRAIT_NORMALIZER_DIR=str(directory / "portrait-normalizer"),
                SHARE_SCHEDULING_ENABLED="true", LOGGING_FILE_NAME=str(root / f"logs/rust-{slot}.log"))


def atomic_write(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        temp.write(data)
        os.fchmod(temp.fileno(), 0o440)
        temp.flush()
        os.fsync(temp.fileno())
    os.replace(temp.name, path)


def version(info, env, commit, payload=None):
    if payload is None:
        payload = json.load(sys.stdin)
    data = payload["data"]
    actual = data.get("backend_commit") or data.get("git", {}).get("commit_id")
    require(payload["status_code"] == 200 and re.fullmatch("[0-9a-f]{40}", actual)
            and (not commit or actual == commit)
            and data["backend_version"] == env["YUANHUB_BACKEND_VERSION"]
            and data["product_version"] == env["YUANHUB_PRODUCT_VERSION"]
            and data["feature_config"] == info["feature_config"] and data["share_state"] == info["share_state"]
            and (data.get("documents_sha256") or "") == info["documents_sha256"], "受保护的版本或状态不符")
    return actual


def standby(root):
    # Separate from capture: no Kotlin process is started to obtain a version response.
    backend = root / "shared/backend.env"
    require(sha(backend) == os.environ["TARGET_PROFILE_SHA256"], "目标配置摘要不符")
    settings = read_env(backend, "backend")
    require(settings.get("SPRING_PROFILES_ACTIVE") == "prod" and settings.get("SHARE_JWT_SECRET")
            and settings.get("YUANHUB_RELEASE_METADATA_TOKEN") and "SPRING_APPLICATION_JSON" not in settings,
            "须使用独立的生产配置")
    require("SHARE_MONGO_HUBURI" not in settings and not settings.get("SPRING_DATA_REDIS_URL")
            and settings.get("SPRING_DATA_REDIS_HOST") and 0 < int(settings["SPRING_DATA_REDIS_PORT"]) <= 65535
            and int(settings["SPRING_DATA_REDIS_DATABASE"]) > 0,
            "请使用明确的目标库和独立 Redis 主机、端口与非零库号，禁止别名覆盖")
    names = set()
    for key in ("SPRING_DATA_MONGODB_URI", "SHARE_MONGO_HUB_URI"):
        uri = urlsplit(settings[key])
        require(uri.scheme == "mongodb" and uri.hostname and re.fullmatch(r"/yuanhub_stage_[A-Za-z0-9_]+", uri.path)
                and len(uri.path) <= 64 and (not uri.username or parse_qs(uri.query).get("authSource")),
                "须显式配置搬迁目标库与认证来源")
        names.add(uri.path.lower())
    require(len(names) == 2 and Path(settings["SHARE_PRIVATE_MEDIA_DIR"]).is_absolute(),
            "身份库与业务库须分离并指定私有卷")
    version = os.environ["RELEASE_VERSION"]
    product = os.environ["PRODUCT_VERSION"]
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9.]+)?", version)
            and re.fullmatch(r"[a-zA-Z0-9._+-]+", product), "候选版本无效")
    directory = root / "releases" / version
    jar = directory / "app.jar"
    meta = json.loads((directory / "deploy-meta.json").read_bytes(), object_pairs_hook=unique)
    require(jar.resolve() == jar and sha(jar) == meta["jarSha256"] == os.environ["KOTLIN_JAR_SHA256"]
            and meta["commit"] == os.environ["RELEASE_COMMIT"] and meta["version"] == version,
            "备用 JAR 与批准记录不符")
    return dict(SERVER_ADDRESS=loopback(), SERVER_PORT="8080", MANAGEMENT_SERVER_ADDRESS=loopback(),
                MANAGEMENT_SERVER_PORT="18080", YUANHUB_JAR=str(jar), YUANHUB_BACKEND_VERSION=version,
                YUANHUB_PRODUCT_VERSION=product, SHARE_PORTRAIT_NORMALIZER_DIR=str(directory / "portrait-normalizer"),
                SHARE_SCHEDULING_ENABLED="true", LOGGING_FILE_NAME=str(root / "logs/blue.log"))


def provision(root):
    files = ("slots/blue.env", "state/active-slot", "state/rust-selected", "state/rust-kotlin.json",
             "state/features-managed", "shared/features.env", "nginx/active.conf")
    require(not any(os.path.lexists(root / path) for path in files)
            and not any((root / "history").iterdir()) and not any((root / "shared/state").iterdir()),
            "禁止覆盖既有部署或重置分享历史")
    env = standby(root)
    atomic_write(root / "slots/blue.env", "".join(f"{k}={v}\n" for k, v in env.items()).encode())
    atomic_write(root / "nginx/active.conf", f"server {loopback()}:8080 down;\n".encode())
    atomic_write(root / "state/active-slot", b"blue\n")


def kotlin(root, slot, action, inputs, info):
    require((root / "state/active-slot").read_text().strip() == slot, "Kotlin 活动槽已改变")
    base = root / f"slots/{slot}.env"
    env = read_env(base, "slot")
    require(read_env(root / f"slots/{slot}.features.env", "features") == inputs, "Kotlin 功能快照不符")
    jar = Path(env["YUANHUB_JAR"])
    require(jar.resolve() == jar and jar.parent.parent == root / "releases" and jar.name == "app.jar",
            "Kotlin 归档路径错误")
    meta = json.loads(jar.with_name("deploy-meta.json").read_bytes())
    require(meta["version"] == env["YUANHUB_BACKEND_VERSION"] and meta["jarSha256"] == sha(jar)
            and re.fullmatch("[0-9a-f]{40}", meta["commit"]), "Kotlin 包与历史交付记录不符")
    record = dict(slot=slot, jar=meta["jarSha256"], env=sha(base), backend=sha(root / "shared/backend.env"), **info)
    if action == "accept-handoff":
        require(slot == "blue" and env == standby(root)
                and (fingerprint(inputs) or "empty") == os.environ["APPROVED_FINGERPRINT"]
                and not os.path.lexists(root / "state/rust-selected")
                and not os.path.lexists(root / "state/rust-kotlin.json"), "首次交接条件不符")
        record["commit"] = meta["commit"]
        atomic_write(root / "state/rust-kotlin.json", json.dumps(record, sort_keys=True).encode())
    elif action == "capture":
        record["commit"] = version(info, env, meta["commit"])
        print(json.dumps(record, sort_keys=True))
    else:
        frozen = json.loads((root / "state/rust-kotlin.json").read_bytes())
        commit = frozen.pop("commit")
        require(frozen == record and commit == meta["commit"], "回退包、环境或批准状态已变更")
        if action == "start-kotlin":
            require((root / "state/rust-selected").read_text().strip() == f"kotlin-{slot}"
                    and all(os.environ.get(k) == v for k, v in env.items()),
                    "备用槽尚未选中或环境不符")
        if action == "verify-kotlin":
            version(info, env, commit)


def worker_start(pid):
    try:
        return Path(f"/proc/{int(pid)}/stat").read_text().rsplit(")", 1)[1].split()[19]
    except FileNotFoundError:
        return None


def permitted(root, slot):
    if not PERMIT.exists():
        return None
    require(PERMIT.resolve() == PERMIT and PERMIT.stat().st_uid == 0 and not PERMIT.stat().st_mode & 0o022,
            "临时许可权限错误")
    grant = json.loads(PERMIT.read_bytes(), object_pairs_hook=unique)
    if grant["root"] != str(root) or worker_start(grant["pid"]) != grant["start"]:
        return None
    selected = (root / "state/rust-selected").read_text().strip()
    require(selected in [f"rust-{k} {v['manifest']}" for k, v in grant["slots"].items()],
            "当前选择不在批准批次内")
    return grant["slots"][slot]


def slot_approval(root, target):
    current, info, registry = approved(root)
    folder = root / "history" / target["snapshot"]
    require(folder.parent == root / "history" and folder.resolve() == folder, "快照目录错误")
    inputs = read_env(folder / "features.env", "features")
    record = json.loads((folder / "feature-config.json").read_bytes(), object_pairs_hook=unique)
    profile = read_env(root / "shared/backend.env", "backend").get(PROFILE)
    config = resolve(profile, inputs)
    require(record["manifest"] == registry and record["config"] == config
            and record["share_state"] == info["share_state"] and fingerprint(inputs) == target["fingerprint"],
            "槽位配置或分享代次不符")
    validate_share(info["share_state"], config)
    for key in ("onlineShare", *VIEWS.values()):
        name = FEATURES[key][0]
        require(current.get(name) == inputs.get(name) and info["feature_config"]["items"][key] == config["items"][key],
                "禁止跨槽修改分享设置")
    return inputs, dict(info, feature_config=config), registry


def main(action, path, *args):
    if action == "condition":
        path, args = str(Path.cwd()), (path,)
    root = Path(path)
    require(root == root.resolve() and root.is_absolute(), "部署根目录无效")
    if action == "provision":
        return provision(root)
    target = None
    if action in ("condition", "start"):
        slot, = args
        require(slot in SLOTS, "未知槽位")
        target = permitted(root, slot)
        if action == "condition":
            selected = (root / "state/rust-selected").read_text().strip()
            require(target or re.fullmatch(f"rust-{slot} [a-f0-9]{{64}}", selected), "未选择此槽")
            return
    inputs, info, registry = slot_approval(root, target) if target else approved(root)
    if action == "check-install":
        print(loopback())
        return
    if action == "prepare":
        doc = release(root, Path(os.environ["PREBUILT_DIR"]), os.environ["EXPECTED_MANIFEST_SHA256"],
                      registry, install=True)
        print(root / "rust-releases" / doc["version"])
        return
    slot, = args
    require(slot in SLOTS, "未知槽位")
    if action in ("capture", "accept-handoff", "start-kotlin", "check-kotlin", "verify-kotlin"):
        return kotlin(root, slot, action, inputs, info)
    base = root / f"rust-slots/{slot}.env"
    snapshot = root / f"rust-slots/{slot}.features.env"
    if action == "stage":
        if (root / "state/rust-selected").read_text().strip() == "standby-blue":
            require(slot == "green" and standby(root) == read_env(root / "slots/blue.env", "slot"),
                    "首次启动须与备用包使用同一冻结批次")
        digest = os.environ["EXPECTED_MANIFEST_SHA256"]
        doc = release(root, Path(os.environ["PREBUILT_DIR"]), digest, registry, install=True)
        env = slot_env(root, slot, doc, digest)
        atomic_write(snapshot, (root / "shared/features.env").read_bytes())
        atomic_write(base, "".join(f"{k}={v}\n" for k, v in env.items()).encode())
        return
    env = read_env(base, "slot")
    digest = env["YUANHUB_MANIFEST_SHA256"]
    doc = release(root, Path(env["YUANHUB_BINARY"]).parent, digest, registry)
    require(env == slot_env(root, slot, doc, digest) and read_env(snapshot, "features") == inputs,
            "槽位环境或功能快照已改变")
    if target:
        require(target["slot"] == slot and target["manifest"] == digest and target["commit"] == doc["commit"],
                "临时批准批次不符")
    else:
        require((root / "state/rust-selected").read_text().strip() == f"rust-{slot} {digest}", "槽位或批准批次不符")
    if action == "start":
        actual = {k: v for k, v in os.environ.items() if k.startswith(PREFIX)}
        backend = read_env(root / "shared/backend.env", "backend")
        require("SPRING_APPLICATION_JSON" not in os.environ and actual == inputs and os.environ.get(PROFILE) == backend.get(PROFILE)
                and os.environ.get(DOCUMENTS, "") == info["documents_sha256"]
                and all(os.environ.get(k) == v for k, v in env.items()), "服务进程环境不符")
    elif action == "verify":
        version(info, env, doc["commit"])
    else:
        raise SystemExit("未知守卫操作")


if __name__ == "__main__":
    try:
        main(*sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        raise SystemExit("守卫核验失败，请检查交付物、批准快照和环境文件") from None

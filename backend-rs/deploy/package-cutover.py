"""Assemble one frozen Rust build and its standby bootJar. No deployment credentials."""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tarfile
import sys
from zipfile import ZipFile

DEPLOY = Path(__file__).resolve().parent
ROOT = DEPLOY.parents[1]
GUARD = runpy.run_path(str(DEPLOY / "feature-guard.py"))
sha = GUARD["sha"]
require = GUARD["require"]
MODEL = "models/anime-face-v1.4-s.onnx"
TSV = ROOT / "backend/src/main/resources/yuanhub/feature-settings.tsv"
TARGET = "x86_64-unknown-linux-gnu"
RUNTIME = "glibc>=2.34, OpenSSL 3"


def cargo_binary(log, commit):
    crates = set()
    commits = []
    binaries = []
    finished = False
    for line in log.read_bytes().splitlines():
        msg = json.loads(line)
        if msg["reason"] == "build-finished":
            finished = msg["success"]
        package = msg.get("package_id", "").partition("#")[2].partition("@")[0]
        if not package.startswith("yuanhub-"):
            continue
        if msg["reason"] == "build-script-executed" and package == "yuanhub-server":
            commits.append(dict(msg["env"]).get("YH_GIT_ID"))
        if msg["reason"] == "compiler-artifact":
            require(msg["features"] == [], "项目启用了额外 Cargo feature")
            crates.add(package)
            if package == "yuanhub-server" and msg["target"]["name"] == "yuanhub-server":
                require(msg["profile"]["opt_level"] == "3" and not msg["profile"]["test"], "需要 release 构建")
                binaries.append(Path(msg["executable"]))
    require(finished and commits == [commit] and len(binaries) == 1 and
            crates == {"yuanhub-server", "yuanhub-api", "yuanhub-application", "yuanhub-domain"},
            "Cargo 记录不完整或提交不符")
    return binaries[0]


def verify_linux(binary):
    require(binary == ROOT / "backend-rs/target" / TARGET / "release/yuanhub-server",
            "交付程序目标路径不符")
    header = subprocess.check_output(["readelf", "-h", binary], text=True)
    versions = subprocess.check_output(["readelf", "-V", binary], text=True)
    needed = [tuple(map(int, v.split("."))) for v in re.findall(r"GLIBC_([0-9.]+)", versions)]
    require("X86-64" in header and needed and max(needed) <= (2, 34) and "GLIBC_ABI_DT_RELR" not in versions,
            "架构或 glibc 需求超过批准基线")
    libs = subprocess.check_output(["ldd", "-r", binary], text=True, stderr=subprocess.STDOUT)
    require("libssl.so.3" in libs and "libcrypto.so.3" in libs and
            "not found" not in libs and "undefined symbol" not in libs, "动态库或 OpenSSL 版本不符")


def write_json(path, doc):
    path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def rust_package(stage, output, binary, portraits, model, info):
    stage.mkdir()
    shutil.copy(binary, stage / "yuanhub-server")
    shutil.copyfile(TSV, stage / "feature-settings.tsv")
    config = json.loads((portraits / "config.json").read_bytes())
    paths = ["normalize.py", "config.json", "requirements.txt", MODEL]
    for ref in config["references"]:
        name = ref["path"]
        require(re.fullmatch(r"references/[a-zA-Z0-9_-]+\.webp", name) and name not in paths,
                "图像参考文件路径无效或重复")
        paths.append(name)
    resources = []
    for name in paths:
        dest = stage / "portrait-normalizer" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        source = model if name == MODEL else portraits / name
        require(source.resolve() == source, "图像资源不能为链接")
        shutil.copyfile(source, dest)
        resources.append(dict(path=str(dest.relative_to(stage)), bytes=dest.stat().st_size, sha256=sha(dest)))
        if name == MODEL and "dataCompatible" in info:
            resources[-1]["source"] = "installed"

    # The guard copies only runtime files. Keep installation inputs outside that allowlist.
    tools = []
    daily = "dataCompatible" in info
    installation = () if daily else (
        ("deploy", DEPLOY, ("bootstrap-blue-green.sh", "blue-green-deploy.sh", "yuanhub-candidate",
                           "feature-guard.py", "yuanhub-backend@.service", "stage-smoke.py", "check-indexes.py")),
        ("deploy/kotlin", ROOT / "backend/deploy", ("feature-guard.py", "yuanhub-backend@.service")),
        ("server/src", ROOT / "backend-rs/server/src", ("indexes.json",)),
    )
    for folder, source, names in installation:
        (stage / folder).mkdir(parents=True, exist_ok=True)
        for name in names:
            path = stage / folder / name
            require((source / name).resolve() == source / name, "安装文件不能为链接")
            shutil.copy(source / name, path)
            tools.append(dict(path=str(path.relative_to(stage)), bytes=path.stat().st_size, sha256=sha(path)))

    server = stage / "yuanhub-server"
    manifest = stage / "build-manifest.json"
    write_json(manifest, dict(
        schemaVersion=1, **info,
        binaries=[dict(name=server.name, bytes=server.stat().st_size, sha256=sha(server))],
        features=dict(file="feature-settings.tsv", sha256=sha(TSV)),
        resources=resources, **({} if daily else dict(deploymentFiles=tools)),
    ))
    GUARD["manifest"](stage, sha(manifest))
    if daily:
        (stage / "portrait-normalizer" / MODEL).unlink()
    shutil.copyfile(manifest, output / manifest.name)
    with tarfile.open(output / "yuanhub-rust.tar.gz", "w:gz") as archive:
        archive.add(stage, arcname="yuanhub-rust")


def standby_jar(jar, stage, output, info):
    with ZipFile(jar) as archive:
        properties = archive.read("BOOT-INF/classes/git.properties").decode().splitlines()
        build = archive.read("META-INF/build-info.properties").decode().splitlines()
        require("git.commit.id=" + info["commit"] in properties
                and "build.version=" + info["version"][1:] in build, "备用 JAR 提交或版本不符")
        require(archive.read("BOOT-INF/classes/yuanhub/feature-settings.tsv") == TSV.read_bytes(),
                "备用 JAR 功能表不符")
        for file in (stage / "portrait-normalizer").rglob("*"):
            if file.is_file() and file.name != Path(MODEL).name:
                require(archive.read("BOOT-INF/classes/" + str(file.relative_to(stage))) == file.read_bytes(),
                        "备用 JAR 图像资源不符")
    target = output / "app.jar"
    shutil.copyfile(jar, target)
    write_json(output / "deploy-meta.json", dict(
        version=info["version"], commit=info["commit"], builtAt=info["build"]["builtAt"], jarSha256=sha(target),
    ))


def main():
    temp = Path(os.environ["RUNNER_TEMP"]).resolve()
    commit = os.environ["RELEASE_COMMIT"]
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() == commit,
            "检出提交已改变")
    binary = cargo_binary(temp / "cargo.jsonl", commit)
    verify_linux(binary)
    jars = [p for p in (ROOT / "backend/build/libs").glob("*.jar") if not p.name.endswith("-plain.jar")]
    require(sys.argv[1:] in ([], ["--daily"]), "未知打包模式")
    daily = bool(sys.argv[1:])
    if not daily:
        require(len(jars) == 1, "必须恰有一个备用 bootJar")
    build = dict(runId=os.environ["GITHUB_RUN_ID"], attempt=int(os.environ["GITHUB_RUN_ATTEMPT"]),
                 builtAt=datetime.now(timezone.utc).isoformat(timespec="seconds"), cargoFeatures=[])
    info = dict(commit=commit, version=os.environ["RELEASE_VERSION"], productVersion=os.environ["PRODUCT_VERSION"],
                build=build, platform=dict(target=TARGET, runtime=RUNTIME))
    if daily:
        flag = os.environ["DATA_COMPATIBLE"]
        require(flag in ("true", "false"), "须明确声明数据兼容性")
        info["dataCompatible"] = flag == "true"
    output = temp / ("daily" if daily else "cutover")
    output.mkdir()
    stage = temp / "yuanhub-rust"
    rust_package(stage, output, binary, ROOT / "frontend/scripts/portraits", temp / "model.onnx", info)
    if daily:
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as result:
            print("archive=" + sha(output / "yuanhub-rust.tar.gz"), file=result)
            print("manifest=" + sha(output / "build-manifest.json"), file=result)
            print("product=" + info["productVersion"], file=result)
    else:
        standby_jar(jars[0], stage, output, info)
    sums = output / "SHA256SUMS"
    sums.write_text("".join(f"{sha(p)}  {p.name}\n" for p in sorted(output.iterdir())), encoding="ascii")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        print("### Rust delivery\n\n```json", json.dumps(info, indent=2), "```", sep="\n", file=summary)
        print("\n```", sums.read_text() + f"{sha(sums)}  SHA256SUMS", "```", sep="\n", file=summary)


if __name__ == "__main__":
    main()

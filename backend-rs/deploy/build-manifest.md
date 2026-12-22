# Rust 离线交付清单

正式构建禁止启用 `parity-clock`。交付前核对功能列表、目标平台和二进制摘要。就绪探测与切流条件见[切换顺序](cutover-checklist.md#切换顺序)。

首次切换使用 [Backend Rust offline cutover](../../.github/workflows/backend-rs-cutover.yml)。仅从 main 手动触发，唯一输入 `commit` 是 main 历史中的完整冻结 SHA。预先设置仓库 Actions 变量 `YUANHUB_CUTOVER_BACKEND_VERSION`（带 v，例如 `v1.2.3`）和 `YUANHUB_PRODUCT_VERSION`（例如 `1.2.3`）。使用未占用的后端版本，重跑时复核两个变量。工作流不访问运行中的服务、不创建标签、不部署。

构建机为 `ubuntu-22.04`（glibc 2.35），目标 `x86_64-unknown-linux-gnu`，运行要求为 **glibc ≥ 2.34、OpenSSL 3**。工作流按 Cargo.lock 构建标准 release，检查实际编译的四个 crate 的 feature、内嵌提交、ELF 架构、glibc 符号需求和动态链接。JDK 21 在同一检出构建 bootJar，构建版本去掉 v。[打包脚本](package-cutover.py)核对 JAR 内提交、版本、功能表和图像资源，并调用守卫核对 Rust 清单。图像处理模型在构建时按固定摘要核验，目标机不下载模型或重新编译。

成功后只上传 Actions artifact `yuanhub-cutover-<commit>-<run_id>-<attempt>`，保留 90 天，不发布到 GitHub Release。按公开交付物处理，禁止放入凭据或私有配置。下载及备份见[首次切换清单](cutover-checklist.md#冻结与离线取件)。

| Artifact 文件 | 用途 |
|---|---|
| `yuanhub-rust.tar.gz` | 解压得到 `yuanhub-rust/`，根目录包含主程序、功能表、清单和图像处理资源。另含 `deploy/`、`deploy/kotlin/` 与 `server/src/indexes.json`，供安装、核对和备用槽使用。 |
| `build-manifest.json` | 包内同名文件的逐字节副本，方便解包前核对。 |
| `app.jar`、`deploy-meta.json` | 备用程序和安装元数据，包含 version、commit、builtAt 和 jarSha256。 |
| `SHA256SUMS` | 以上四个文件的 SHA-256。工作流摘要另存这四项和 SHA256SUMS 本身的摘要。 |

[独立 Rust CI](../../.github/workflows/backend-rs-ci.yml)负责 Clippy、测试和手动完整构建。[Linux 构建镜像](Dockerfile)只作复测。两者均不上传这套交付物。

## 清单字段

| 字段 | 值与校验 |
|---|---|
| schemaVersion, commit | 整数 1、完整 40 位小写 Git SHA。与冻结提交、编译时 YH_GIT_ID 及受保护的 /version 一致，缺 Git 信息拒收 |
| version, productVersion | 后端带 v 的版本、产品版本，分别匹配 YUANHUB_BACKEND_VERSION、YUANHUB_PRODUCT_VERSION |
| build.runId, build.attempt, build.builtAt | CI 批次字符串、从 1 起算的重试次数、UTC RFC 3339 时间。同一 SHA 的不同 attempt 单独核验 |
| build.cargoFeatures | 必须为显式空数组 `[]`。由受信构建记录实际启用的项目可选功能，缺项或非空均拒收。守卫依赖受信摘要和构建声明，不能从任意二进制推断编译选项 |
| platform.target, platform.runtime | 完整 Rust target triple、运行库及最低版本。检查目标系统、CPU、动态库兼容性 |
| binaries | 数组。每项含 name、bytes、sha256，记录最终可执行文件的文件名、字节数与 SHA-256。主程序唯一且名为 yuanhub-server，另行交付的 feedback_retention、panel_rules_maintenance 逐项登记，均不随服务执行 |
| features.file, features.sha256 | 文件名 feature-settings.tsv 与原始字节的 SHA-256。必须与 domain/src/features.rs 编译包含的 backend/src/main/resources/yuanhub/feature-settings.tsv 同一份，保留顺序、表头、依赖、保护声明及换行 |
| resources | 每项含 path、bytes、sha256。路径从交付根起算，包含 portrait-normalizer 下的 normalize.py、config.json、requirements.txt、配置列出的全部参考文件及 models/anime-face-v1.4-s.onnx。禁止绝对路径、越界、重复路径及链接 |
| deploymentFiles | 安装脚本、两套守卫和模板、核对工具与索引清单的相对路径、字节数及 SHA-256。通过独立归档摘要保护，守卫安装运行目录时不复制这些文件 |

全部文件摘要用 64 位小写十六进制。不得把运行时凭据、规则包、环境文件或功能覆盖值写入清单。功能声明摘要与实例配置指纹分别核对。历史目录保存槽位环境与原始清单。另存受信运行记录与清单摘要。[本机演练](../parity/rehearsal_deploy.py)的固定 local 批次、时间和模拟资源仅供演练，不能用作生产凭据。

## 部署输入

1. 已有实例按[安装与预检](cutover-checklist.md#安装与预检)安装守卫与独立服务模板。新实例按[迁移与首次切换](cutover-checklist.md#迁移与首次切换)使用 `bootstrap-blue-green.sh new-site` 安装两套模板，先完成 provision 和离线初始化。部署账号设置 `PREBUILT_DIR` 为交付目录的规范绝对路径。独立导出 `EXPECTED_MANIFEST_SHA256`、`RELEASE_COMMIT`、`RELEASE_VERSION`、`PRODUCT_VERSION`、`BUILD_RUN_ID`、`BUILD_ATTEMPT`、`EXPECTED_TARGET` 和 `EXPECTED_RUNTIME`，不得从待验包给这些变量赋值。平台与运行库兼容性须先在目标环境核实。
2. [blue-green-deploy.sh](blue-green-deploy.sh) 的 prepare、release 调用 [feature-guard.py](feature-guard.py)，只安装清单内的交付物，先在同卷临时目录复验再原子改名为 `rust-releases/<版本>`。已存在的版本只接受同一清单和内容。保留两个槽位引用的全部目录。每次启动由服务账号重新核验。
3. 复用已离线准备的 `state/portrait-runtime` 缓存，按系统 Python 路径、版本、平台、ABI 和 requirements.txt 原文定位环境。安装时生成指向固定环境的 .venv，检查 PIL、numpy、onnxruntime 和模型摘要。缺失时中止，不在服务器下载。

## 日常升级包

[日常升级](upgrade.md)沿用 schemaVersion 1、构建批次、平台与运行文件字段。归档为 gzip tar，唯一顶层目录为 `yuanhub-rust/`，只带清单、功能表、已登记的二进制与资源。省略 `deploymentFiles`，禁止链接和额外文件。归档和清单分别用独立批准的 SHA-256 核验。

- 清单顶层必须有布尔值 `dataCompatible`。仅当新版启动和运行后旧版仍可安全读写时填 `true`。填 `false` 时必须显式确认，失败停机等待数据恢复。旧搬迁清单可继续启动和回退，不能作为新日常包提交。
- 模型项保留 `path`、`bytes`、`sha256`，增加 `"source": "installed"` 并从归档省去该文件。仅支持 `portrait-normalizer/models/anime-face-v1.4-s.onnx`。接收端从当前版按大小和摘要核对后复制，再按原守卫完整校验。没有该字段的资源按原方式随包交付。

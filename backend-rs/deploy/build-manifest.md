# Rust 离线交付清单

正式构建禁止启用 `parity-clock`。交付前核对功能列表、目标平台和二进制摘要。就绪探测与切流条件见[切换顺序](cutover-checklist.md#切换顺序)。

由受信 CI 在干净的完整仓库中从同一提交构建，保留 Cargo.lock。在 backend-rs 下使用 `cargo build --locked --release -p yuanhub-server --bin yuanhub-server`，从独立输出目录取件。交付目录根放置二进制、UTF-8 的 `build-manifest.json` 和 `feature-settings.tsv`。部署方从受信 CI 记录独立取得清单摘要，先验清单再验每个文件。服务器不重新构建。

独立 Rust CI 并行运行 Clippy 和测试。手动触发工作流或调用时传入 `release: true`，两项检查都通过后才运行 release 构建。正式交付清单需另行生成。[独立 Rust CI](../../.github/workflows/backend-rs-ci.yml) · [Linux 构建镜像](Dockerfile)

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

全部文件摘要用 64 位小写十六进制。不得把运行时凭据、规则包、环境文件或功能覆盖值写入清单。功能声明摘要与实例配置指纹分别核对。历史目录保存槽位环境与原始清单，其中包含清单摘要、版本、批次、平台和二进制摘要。

## 部署输入

1. 已有实例按[安装与预检](cutover-checklist.md#安装与预检)安装守卫与独立服务模板。新实例按[迁移与首次切换](cutover-checklist.md#迁移与首次切换)使用 `bootstrap-blue-green.sh new-site` 安装两套模板，先完成 provision 和离线初始化。部署账号设置 `PREBUILT_DIR` 为交付目录的规范绝对路径。独立导出 `EXPECTED_MANIFEST_SHA256`、`RELEASE_COMMIT`、`RELEASE_VERSION`、`PRODUCT_VERSION`、`BUILD_RUN_ID`、`BUILD_ATTEMPT`、`EXPECTED_TARGET` 和 `EXPECTED_RUNTIME`，不得从待验包给这些变量赋值。平台与运行库兼容性须先在目标环境核实。
2. [blue-green-deploy.sh](blue-green-deploy.sh) 的 prepare、release 调用 [feature-guard.py](feature-guard.py)，只安装清单内的交付物，先在同卷临时目录复验再原子改名为 `rust-releases/<版本>`。已存在的版本只接受同一清单和内容。保留两个槽位引用的全部目录。每次启动由服务账号重新核验。
3. 复用已离线准备的 `state/portrait-runtime` 缓存，按系统 Python 路径、版本、平台、ABI 和 requirements.txt 原文定位环境。安装时生成指向固定环境的 .venv，检查 PIL、numpy、onnxruntime 和模型摘要。缺失时中止，不在服务器下载。

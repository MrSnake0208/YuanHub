# Rust 构建清单草案

正式构建不得启用 `parity-clock` feature，禁止交付加速调度的比对二进制。按 D83，发布脚本在就绪轮询期限内遇到连接拒绝应视为未就绪并继续轮询，只接受 HTTP 200 且状态为 UP，超过总期限才判就绪超时。

本轮只约定格式。后续由 CI 在干净的完整仓库中从同一提交构建，保留 Cargo.lock，连同二进制一起交付 UTF-8 的 `build-manifest.json` 和 `feature-settings.tsv`。部署方从受信 CI 记录独立取得清单摘要，先验清单再验每个文件。服务器不重新构建。

| 字段 | 值与校验 |
|---|---|
| schemaVersion, commit | 整数 1、完整 40 位小写 Git SHA。与冻结提交、编译时 YH_GIT_ID 及受保护的 /version 一致，缺 Git 信息拒收 |
| version, productVersion | 后端带 v 的版本、产品版本，分别匹配 YUANHUB_BACKEND_VERSION、YUANHUB_PRODUCT_VERSION |
| build.runId, build.attempt, build.builtAt | CI 批次字符串、从 1 起算的重试次数、UTC RFC 3339 时间。同一 SHA 的不同 attempt 单独核验 |
| platform.target, platform.runtime | 完整 Rust target triple、运行库及最低版本。检查目标系统、CPU、动态库兼容性 |
| binaries | 数组。每项含 name、bytes、sha256，记录最终可执行文件的文件名、字节数与 SHA-256。主程序唯一且名为 yuanhub-server，另行交付的 feedback_retention、panel_rules_maintenance 逐项登记，均不随服务执行 |
| features.file, features.sha256 | 文件名 feature-settings.tsv 与原始字节的 SHA-256。必须与 domain/src/features.rs 编译包含的 backend/src/main/resources/yuanhub/feature-settings.tsv 同一份，保留顺序、表头、依赖、保护声明及换行 |
| resources | 另行交付的 portrait-normalizer 文件清单，每项含相对路径、字节数和 SHA-256。禁止绝对路径、越界、重复路径及链接 |

全部文件摘要用 64 位小写十六进制。不得把运行时凭据、规则包、环境文件或功能覆盖值写入清单。功能声明摘要与实例配置指纹分别核对。部署记录另存清单摘要、版本、批次、平台和 binarySha256，通过版本号复用目录时也要逐项匹配。

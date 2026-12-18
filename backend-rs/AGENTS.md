# Rust 后端工作约定

本目录遵守仓库根规则。修改前确认当前工作树、分支、HEAD 和已有变更。迁移只动授权路径，保留 Kotlin 和前端的并行改动。当前目录不接入现有 CI、发布脚本、运行服务和部署，不在生产分流、双写或重复调度。最终整体替换。

## 兼容与同步

- 迁移进度账本保存在本机 `.ai/rust-migration/`（不入库）。从账本定位模块和已提交基线。沿控制器、DTO、服务、仓储、资源、安全配置、Advice、现有测试与调用方核对。用逐组 Git 历史和 diff 追平 main 后再推进对应 SHA，未提交差异单列。
- api → application → domain。端口由用例定义，驱动在 server 装配。HTTP、BSON、原文摘要和 Redis 编码分别验证。不得因 Rust 默认行为改变协议、授权、索引、幂等、事务和提交后副作用。
- 涉及库存、奖励、快照或交换时先遵守 backend/AGENTS.md 的领域要求，读取 backend/docs/standards/inventory/ 下设计、协议及 schema。所有示例用 localhost 或 example.com，不带凭据、个人信息和真实环境配置。
- 未完成的权限路径默认拒绝。日志禁止记录令牌、完整 URI、分享值、请求正文及连接信息。配置和可感知行为同步更新 README.md 和本机迁移进度账本。保留 Cargo.lock，构建输出只在 target/。

## 构建与检查入口

工作目录为 backend-rs/。迁移常设授权限以下命令，当前任务更窄时从其约束。

1. `cargo check --workspace`
2. `cargo clippy --workspace --all-targets`
3. `cargo test -p <本轮涉及的 crate>`，只跑纯函数与序列化单测。

允许从 crates.io 获取依赖。失败先定位原因，最多定向修复重跑四次，仍失败停止并回报。不得自行扩展到其他构建、脚本、集成测试、浏览器、启动服务或连接任意数据库。涉及安全和数据隔离的额外验证须另获授权，遇强制门禁冲突如实报告。没有隔离夹具不得替换为开发数据。禁止擅自提交、推送、合并、发布或修改远端。

# Rust 后端工作约定

遵守仓库根规则。Rust 工作区使用独立 CI，正式发布与线上读写仍由 Kotlin 后端承担。禁止两端分流、双写或重复调度。

## 兼容与同步

- 迁移进度账本保存在本机 `.ai/rust-migration/`（不入库）。从账本定位模块和已提交基线。沿控制器、DTO、服务、仓储、资源、安全配置、Advice、现有测试与调用方核对。用逐组 Git 历史和 diff 追平 main 后再推进对应 SHA，未提交差异单列。
- api → application → domain。端口由用例定义，驱动在 server 装配。HTTP、BSON、原文摘要和 Redis 编码分别验证。不得因 Rust 默认行为改变协议、授权、索引、幂等、事务和提交后副作用。
- 库存、奖励、快照和交换遵守 [后端领域规范](../backend/AGENTS.md#inventory-domain-standards)及其中列出的协议与 Schema。
- 未完成的权限路径默认拒绝。日志禁止记录令牌、完整 URI、分享值、请求正文及连接信息。配置和可感知行为同步更新 README.md 和本机迁移进度账本。保留 Cargo.lock，构建输出只在 target/。

## 构建与检查入口

以下命令在 `backend-rs/` 运行。若任务限制更严格，按任务范围执行。

1. `cargo check --workspace`
2. `cargo clippy --workspace --all-targets`
3. `cargo test -p <crate>`，仅运行相关纯函数与序列化单测。

只在任务许可范围内获取依赖和执行检查。数据库、集成测试、浏览器及服务操作需单独授权。测试使用隔离夹具，禁止以开发数据替代。提交、推送和部署遵守根规则。

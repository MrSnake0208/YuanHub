# YuanHub Monorepo

一个 Git 根，所有者可直接开发 main，也可选择隔离 Worktree，同时开发 Vue 前端和 Rust 后端。两端独立构建、发布及回退，Kotlin 保留独立检查、迁移和备用能力。

```text
frontend/        Vue 3 / Vite / npm；VERSION 为本地版本默认值，正式版本在准备发布时注入
backend-rs/      Rust / Cargo，正式后端
backend/         Kotlin / Spring Boot / Gradle / JDK 21，迁移与备用
.github/workflows/  分别运行两端 CI、回归及受控发布
scripts/         test.sh 测试入口、工作树环境与发布工具
docs/            development/testing.md、跨端文档与迁移说明
```

开发者可通过[反馈与 MaaYuan 诊断 MCP](tools/yuanhub-feedback-mcp/README.md) 配置 AI 客户端，按个人权限查询工单、诊断事件和截图。

1. 在仓库根目录开发。前后端共享 Git 工作树，可按需创建独立 Worktree。
2. 安装前端依赖：`cd frontend && npm ci`（Node 22）；`./dev.sh` 默认使用 Rust，需安装支持 Rust 2024 的工具链和 Cargo，见[工作区说明](backend-rs/README.md)。运行 `YUANHUB_DEV_BACKEND=kotlin ./dev.sh` 可改用备用后端，需 JDK 21 和 `backend/gradlew`。
3. 在当前 Worktree 根运行 `./dev.sh --print-env` 查看私有地址；`./dev.sh frontend` 启动前端，`./dev.sh backend` 或 `./dev.sh` 复用本机 MongoDB/Redis，再启动服务；只有显式 `./dev.sh containers` 才准备私有容器。
4. 独立构建：前端 `cd frontend && npm run build`；Rust 后端 `cd backend-rs && cargo build --locked -p yuanhub-server`，Kotlin `cd backend && ./gradlew assemble --console=plain`。验证入口与隔离要求见 [docs/development/testing.md](docs/development/testing.md)。前端为 JavaScript 项目，无 TypeScript typecheck 脚本，`test:static` 是源码编译检查。
5. 推送到 main 和提交 PR 时按组件运行 CI。外部贡献通过 PR 审核。构建、发布与回滚见[运维手册](docs/monorepo-operations.md)。

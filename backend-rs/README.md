# YuanHub Rust 后端

本目录独立使用 Rust 2024 workspace 和 Cargo.lock。Kotlin 仍是线上实现。当前只有地基和首批系统路由，状态及差异见 [迁移账本](MIGRATION.md)。尚不可用于部署。

| crate | 职责 |
|---|---|
| yuanhub-domain | 解析功能注册表、依赖策略、公开白名单和修订摘要 |
| yuanhub-application | 发布凭据、分享快照接口、客户端统计与存储端口 |
| yuanhub-api | axum 路由、响应封装、错误映射、请求限制、CORS、gzip、tracing、utoipa 描述 |
| yuanhub-server | 配置、双 Mongo、异步 Redis、文件快照、定时任务和进程生命周期 |

依赖方向为 api → application → domain。server 依赖 api 和 application，负责装配。编译时复用同一工作树 backend/src/main/resources/ 的 yuanhub/feature-settings.tsv 与 redis-lua/ 四个脚本。只在本目录执行 [检查命令](AGENTS.md)。

## 配置

- 编译内置 resources/application.yml，默认 dev。利用 SPRING_PROFILES_ACTIVE 指定逗号分隔的 profile，按顺序叠加。local 与 template 有内置覆盖文件，template 不会随 dev 自动启用。工作目录及 config/ 下的 application.yml、application-对应环境.yml 可覆盖内置值，本地文件已忽略。
- 同名环境变量高于 YAML。支持点转下划线、连字符移除或转下划线、全大写，支持文件中整值的 `${变量:默认值}` 和嵌套默认值。SPRING_APPLICATION_JSON 作为更高优先级覆盖。后端与产品版本分别使用 YUANHUB_BACKEND_VERSION、YUANHUB_PRODUCT_VERSION。功能预设、发布凭据和文档摘要直接读取进程环境。
- 主连接 SPRING_DATA_MONGODB_URI 在 dev 下须显式提供。SHARE_MONGO_HUB_URI 为空时复用主客户端并选 HubBackend，等于主 URI 时保留 URI 的库名，其他 URI 建独立池。未指定库名分别回退 MaaBackend、HubBackend。SPRING_DATA_REDIS_URL 优先，否则绑定 HOST、PORT、DATABASE、USERNAME、PASSWORD 同前缀键。Redis 连接按需建立。
- HTTP 当前仅绑定 localhost，端口默认 8080。前端表单 30 KiB，multipart 总量 50 MiB、单文件 12 MiB、最多 50 个 part。业务媒体另有 10 MiB 配置。日志只记录方法、路由模板、耗时和状态。收到停机信号后默认最多等待 30 秒。
- 配置模型覆盖本仓库 YAML 使用的键和常用覆盖方式。未实现 Spring 全部配置源、CLI、复杂占位表达式和宽松类型转换。示例地址、活动标识和凭据均为安全占位或留空。管理端口、原生转发头、自动索引、缓存、日志滚动、Springdoc 及未迁模块的配置目前只加载。无隔离适配器时运行入口拒绝 test 和 agent-test。

## 验证边界

单测覆盖配置覆盖顺序、能力策略、分享代次、版本格式和跨日、发布凭据、响应字节和错误状态。单测不启动服务，不访问 Mongo、Redis 或运行目录的状态文件。HTTP 联调、数据库互读和整体切换前比对须另行授权。

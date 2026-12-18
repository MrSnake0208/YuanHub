# YuanHub Rust 后端

本目录独立使用 Rust 2024 workspace 和 Cargo.lock。Kotlin 仍是线上实现。当前包含系统入口、用户、文档、账号选择、管理权限、内测、站内通知、子账号与分享管理、导航和首页偏好、更新日志、示例帖子、媒体、帮助中心、反馈工单、集成令牌、MaaYuan 诊断、关卡、账房、兑换码、活动日历、成就、羁绊、库存与游戏邮箱，状态及差异见 [迁移账本](MIGRATION.md)。尚不可用于部署。

| crate | 职责 |
|---|---|
| yuanhub-domain | JWT、会话代次、功能注册表、文档校验、选择签名与状态转换 |
| yuanhub-application | 身份、注册、密码、资料、选择、事务端口、发布凭据、分享快照接口与客户端统计 |
| yuanhub-api | axum 路由、鉴权和主体提取、响应封装、错误映射、请求限制、CORS、gzip、tracing、utoipa 描述 |
| yuanhub-server | 构建元数据、配置、双 Mongo、BCrypt、异步 Redis、SMTP、腾讯 SES、文件快照和进程生命周期 |

依赖方向为 api → application → domain。server 依赖 api 和 application，负责装配。编译时复用同一工作树 backend/src/main/resources/ 的 yuanhub/feature-settings.tsv、redis-lua/ 四个脚本和 ledger/catalog-v1.json。只在本目录执行 [检查命令](AGENTS.md)。

新站按[搬迁即切换](deploy/cutover-checklist.md#搬迁即切换)离线安装两套单元。先只读核对暂存库，搬迁封存后首次启动 Rust，Kotlin 保留为新站备用。

## Linux 构建与本机复测

[独立 CI](../.github/workflows/backend-rs-ci.yml) 对 main 推送和 PR 只监听 `backend-rs/**` 及 `backend/src/main/resources/catalog-image-links.json`，缓存 Cargo 依赖，执行 Clippy 和 workspace 单测。手动触发或发版调用显式传入 `release: true` 时追加标准 release 构建。未接入现有发布流程，不上传交付包。

在干净的完整仓库根目录构建[复测镜像](deploy/Dockerfile)。换成 `linux/amd64` 和另一个本地标签可检查目标平台的 ELF 和动态链接依赖。镜像只含服务及运行环境，离线交付另按[构建清单](deploy/build-manifest.md)办理。

```bash
docker buildx build --load --platform linux/arm64 --progress=plain \
  --build-arg YH_GIT_ID="$(git rev-parse HEAD)" \
  --build-arg YH_GIT_TIME="$(git show -s --format=%ct HEAD)" \
  --build-arg YH_GIT_BRANCH="$(git symbolic-ref --short -q HEAD || git rev-parse HEAD)" \
  -f backend-rs/deploy/Dockerfile -t yuanhub:bench-arm64 .
```

仅获本机隔离复测授权后，在 Apple Silicon 的 Docker Desktop 上准备同提交的干净 bootJar 和本地 `eclipse-temurin:21-jdk-jammy`。本机 Mongo 需支持事务，Redis DB 11、12 必须为空且独占。运行 `python3 -B backend-rs/parity/bench_steady.py compare --docker-image yuanhub:bench-arm64 --kotlin-jar <bootJar>`。短跑用 `debug` 替换 `compare`。容器通过 `host.docker.internal` 连接本机随机库和 Redis 隔离代理，HTTP 只发布到回环地址。三组各限 2 核、3700 MiB，每档 5 分钟，结果写入 `backend-rs/parity/reports/steady-docker-compare.json`。容器模式不测回落和长稳，详见[第 58 轮](MIGRATION.md#第-58-轮--linux-容器构建受限资源复测与-ci)。

## 站内反馈

- 登录后用 GET /v1/reports/access 读取可选板块。POST /v1/reports 提交，GET 同路径查询本人列表，GET /v1/reports/{id} 查看对话。追加消息用 POST /{id}/messages，改状态用 PATCH /{id}/status，均以 /v1/reports 为前缀。双重身份须传 actor_mode。
- 附件先用 feedback=true 上传，再按顺序把 media_ids 随工单或消息提交。下载仅走 GET /v1/reports/{id}/attachments/{mediaId}，私有卷不对外映射。
- GET /v1/admin/feedback/queue 查询处理队列，GET /v1/admin/feedback/{id} 打开管理详情并推进团队已读。仅超级管理员能看到提交人邮箱。玩家视图隐藏搁置，关闭仍用 DISMISSED。分类和授权入口分别为 /v1/admin/feedback-categories 与 /v1/admin/feedback-access。
- 工单、附件绑定、工作流和通知共用 Hub 事务，提交成功后投递通知 ID。开放反馈共用工单权限和附件校验。逐项契约与差异见[第九轮迁移记录](MIGRATION.md#第九轮--report-与反馈通知)。

## 集成与诊断

- 登录后通过 /user/integration-tokens 管理本人的集成令牌，GET /scopes 查看可选权限。明文只在签发时返回。externalAnalysis 关闭时仍可查看和撤销。令牌仅代表签发人，使用时重新核验当前权限。
- /open-api/feedback 使用集成 Bearer 凭证。队列、详情、事件、附件和最新审阅需 feedback:read，写入审阅需 feedback:analysis:write 和 ticket_updated_at。自动化读取不推进团队已读。
- POST /open-api/maayuan/diagnostics 使用已绑定子账号的 OpenAPI 连接码。要求 thirdPartyConnections、diagnosticsIntake、内测资格和账号选择。旧入口收 multipart，直传先发 /intents，再按签名头 PUT，最后向 /{eventId}/complete 发空 JSON 对象。直传未启用返回 HTTP 409 和 direct_upload_unavailable。配额按 UTC 切日。诊断三条上传路径的方法错误沿用全局 HTTP 200、业务 405。
- 诊断新回执的 `requestHash` 按用户、档案、上传方式、原文及各文件独立加长度后计算 SHA-256。同一事件同文重放返回 duplicate，异文或摘要类型异常返回 409。旧回执缺少该字段时只按事件号返回 duplicate，不补写摘要。重试须保留清单原文字节和文件顺序。
- /open-api/maayuan-diagnostics 要求集成令牌显式包含 MAAYUAN 与对应诊断权限。原清单和写分析另核板块处理权。/v1/admin/maayuan-diagnostics 要求登录及板块处理权，日志仅此处可读。证据文件保留 30 天，清单和事件 90 天。COS 生命周期差异与未验证项见[迁移账本](MIGRATION.md)。
- /v1/operator/panel-contribution/submissions/{id}/images/{index} 及其 /url 只允许投稿人或有共建管理权限者读取，同时校验原投稿保留期。

## 配置

- 编译内置 resources/application.yml，默认 dev。利用 SPRING_PROFILES_ACTIVE 指定逗号分隔的 profile，按顺序叠加。local 与 template 有内置覆盖文件，template 不会随 dev 自动启用。工作目录及 config/ 下的 application 与 application-对应环境 文件支持 .yaml、.yml 和简单 .properties。可用 SPRING_CONFIG_ADDITIONAL_LOCATION 追加逗号分隔、以斜杠结尾的本地目录。
- 同名环境变量高于 YAML。支持点转下划线、连字符移除或转下划线、全大写，支持行内多个 `${变量:默认值}`、嵌套变量名和默认值。SPRING_APPLICATION_JSON 优先级更高，最后应用 `--键=值`。敏感配置只通过受保护的配置源提供。后端与产品版本分别使用 YUANHUB_BACKEND_VERSION、YUANHUB_PRODUCT_VERSION。功能预设、发布凭据和文档摘要直接读取进程环境。
- 主连接 SPRING_DATA_MONGODB_URI 在 dev 下须显式提供。SHARE_MONGO_HUB_URI 为空时复用主客户端并选 HubBackend，等于主 URI 时保留 URI 的库名，其他 URI 建独立池。未指定库名分别回退 MaaBackend、HubBackend。Mongo 消息默认不压缩，带宽受限时可在对应连接串中显式设置 `compressors=zlib`。密探现状使用 MongoDB 5.0 及以上的会话快照，部署前需核对副本集版本。
- SPRING_DATA_REDIS_URL 优先，否则绑定 HOST、PORT、DATABASE、USERNAME、PASSWORD 同前缀键。Redis 连接按需建立。
- HTTP 使用 server.address、server.port（SERVER_ADDRESS、SERVER_PORT），缺省绑定所有 IPv4 接口的 8080 端口。仅本机使用时显式设置 localhost。前端表单 30 KiB，multipart 总量 50 MiB、单文件 12 MiB、最多 50 个 part。业务媒体另有 10 MiB 配置。请求日志记录方法、路由模板、耗时、状态、请求号、慢请求标志及适用的错误分类，不回显请求号。收到停机信号后默认最多等待 30 秒。
- 常用布尔值支持 true/false、yes/no、on/off 和 1/0，大小写不限。配置兼容范围及限制见[迁移账本](MIGRATION.md)。无隔离适配器时运行入口拒绝 test、agent-test 和启用 share.agent-test.enabled。

## 运行入口与调度

- 管理口 management.server.port 默认与应用同端口，-1 关闭，独立端口可另设 management.server.address。槽位使用 MANAGEMENT_SERVER_PORT 和 MANAGEMENT_SERVER_ADDRESS 并限制回环。仅公开 /actuator/health 及 probes.enabled 控制的 /liveness、/readiness 子路径。存活不查依赖，就绪默认检查服务状态、两个 Mongo 库、Redis 与工作目录可用空间。成功返回 HTTP 200 和 `{"status":"UP"}`，失败返回 503，不暴露细节。
- logging.file.name 默认 ./logs/latest.log，留空仅输出控制台。logging.logback.rollingpolicy 下 max-file-size 默认 10 MB，按本地自然日或大小滚动，max-history 默认 30 天，clean-history-on-start 默认 true。各槽位单独设置 LOGGING_FILE_NAME。JSON 同时写 stdout。`YUANHUB_LOG_LEVEL` 支持 info（默认）、warn、error，启动时读取。筛选命令与故障处理见[日志与排查](deploy/troubleshooting.md)。
- springdoc.api-docs.enabled 控制 /v3/api-docs，另开 springdoc.swagger-ui.enabled 提供 /swagger-ui 和 /swagger-ui.html。两者默认关闭，local 和 template 开启。Swagger UI 静态资源随包交付，规范仅包含现有系统接口注解。
- share.scheduling.enabled（SHARE_SCHEDULING_ENABLED）默认开启，测试配置关闭。唯一进程串行运行 6 项任务，关闭时同时停用 Beta 启动维护、两类 SSE 心跳和版本统计定时刷写。切换前由 Kotlin 独占线上读写和调度。停止时不再领取任务，关闭订阅，等待在途操作。HTTP、当前维护任务和邮件共用默认 30 秒排空时限。正常 TERM 退出 0，超时报错退出 1。启动维护完成前和停止接收连接后，管理口可能无响应，发布方只接受就绪 200 UP。
- [离线蓝绿脚本](deploy/blue-green-deploy.sh)按[构建清单](deploy/build-manifest.md)核验交付物，保留 Kotlin 原槽供回退。安装、停机、探测与回退前提见[切换清单](deploy/cutover-checklist.md)。本机演练用服务管理桩，尚未核验实际部署主机或接入发布链。诊断附件的 COS 生命周期只在切换当天从 15 天调至 30 天。

## 身份与版本

- 所有环境须通过 SHARE_JWT_SECRET 或外部 share.jwt.secret 提供非空签名密钥，local 无内置密钥。非 local 或 prod 同时检查长度、占位值和发信配置。share.jwt.header 默认 Authorization，share.jwt.expire 与 share.jwt.refresh-expire 分别为 21600 和 604800 秒。登录来源限流只从可信代理向前解析 X-Forwarded-For，默认仅本机，覆盖项为 server.tomcat.remoteip.internal-proxies。
- POST /user/login 接收 email、password，仅匿名可用。POST /user/refresh 和 /user/logout 接收 refresh_token。主库读 maa_user，Hub 库写 login_session 并按需建 expires TTL 索引，Redis 执行固定窗口限流。路由用 Authenticated 或 Option<Authenticated> 读取已经验证的主体。GET 请求的 Beta 检查复用该请求已核验的账号状态。非 GET、外部令牌和 SSE 后续复查仍重新查询账号。高风险操作须额外调用 fresh_user。
- server/build.rs 只读取本地 Git 的分支、提交和时间。GET /version 仅在 X-Release-Metadata 匹配 YUANHUB_RELEASE_METADATA_TOKEN 时输出构建信息。GET /version/clients 还要求登录并通过账号选择检查。

## 注册、文档和邮件

- 设置 YUANHUB_DOCUMENTS_SHA256 后，启动时读取工作目录下的 `shared/documents/<摘要>.json`。受控实例必须设置。摘要、包结构或当前生效版本无效时拒绝启动。非受控实例省略该变量可使用旧注册流程。
- 文档元数据 JSON 与账号选择签名使用 Jackson 字节写出规则，补充平面字符编码为大写 UTF-16 代理对转义。文档正文的 SHA-256 仍按未转义的 UTF-8 计算。注册条件不满足时也返回 `Cache-Control: private, no-store`。
- 启用后，先通过 /user/registration/start 和 /display 获取回执，发送验证码和提交注册时携带 confirmation。注册与选择写入要求主库支持事务。默认建立 maa_user 的用户名索引和邮箱唯一索引，关闭自动建索引时仍要求已有完整邮箱唯一索引。/user/info 和 /user/search 受 crossUserVisibility 限制。
- 启用文档后，注册流程与展示凭据仍有效时，同请求重放核对流程上的 `submission` 签名、注册事件、账号和密码。已提交的旧流程缺少签名时不再创建用户，可通过 /user/registration/result 核对结果。选择同号同文冲突后回查所属事件与请求摘要。两者均不会再次消费验证码或重做已提交的写入。
- share.vcode.expire 默认 600 秒。debug.email.no-send 为 true 时仍签发验证码，跳过外部投递。启用投递后 SHARE_EMAIL_PROVIDER 默认 smtp，按 share.mails 顺序轮询，复用 Kotlin 的两份邮件模板。tencent-ses 使用 SHARE_SES_REGION、SHARE_SES_SECRET_ID、SHARE_SES_SECRET_KEY、SHARE_SES_FROM_ADDRESS、SHARE_SES_FROM_NAME、SHARE_SES_REGISTER_TEMPLATE_ID 和 SHARE_SES_RESET_PASSWORD_TEMPLATE_ID。两个模板编号必须为不同正数。异步投递失败不切换供应商，不记录地址、验证码和上游正文。优雅停机时，已受理请求和未结束的验证码投递共用 spring.lifecycle.timeout-per-shutdown-phase 的时限，默认 30 秒。超时仍可能中断投递。

## 管理权限与内测

- GET /v1/admin/access/me 查询本人权限。管理接口复用 application::admin::Authorization 的 require_permission。角色替换和审计共用 Hub 事务。share.perf.permission-cache-ttl-seconds 默认 60，share.perf.beta-cache-ttl-seconds 默认 30，非正值禁用相应缓存。
- GET /v1/beta/status 公开，GET /v1/beta/me 需登录。报名与候补属于当前活动。YUANHUB_BETA_CAMPAIGN_ID 默认 yuanhub-beta-202609，YUANHUB_BETA_CAPACITY_HARD_LIMIT 默认 100000。YUANHUB_BETA_LOCAL_TEST 默认关闭，启用时活动标识必须以 yuanhub-beta-local 开头。
- 授予资格与创建通知共用 Hub 事务，成功提交后才给接收人推送通知 ID。本地重置在重置事务中清理本轮资格通知。事务失败不撤销先前已提交的报名或配置。调度开启时在就绪前初始化本地活动并立即维护，之后每次完成 30 秒后再维护。
- 自动建索引开启时，启动即建立报名、队列和快照索引，失败则拒绝启动。关闭时仍在首次事务前核验两项唯一约束。帖子、公告和媒体的普通单字段索引按 Kotlin 的字段路径命名，不自动删除或重命名旧索引。

## 站内通知

- 登录后使用 GET /v1/notifications 分页，参数为 page、pageSize、unreadOnly、side（manage 或 personal）。GET /v1/notifications/unread-count 查询未读数。PATCH /v1/notifications/{id}/read 和 PATCH /v1/notifications/read-all 标记已读。仅处理最近 180 天内的本人可见通知。反馈卡按管理侧板块权限或个人侧提交人身份投影。失权时隐藏正文、摘要和动态，保留收件人计数与已读操作。
- GET /v1/notifications/events 用登录请求头订阅本人事件。每 15 秒心跳，300 秒轮换。每用户最多 8 条、进程最多 4096 条连接，超限返回 HTTP 429。每用户缓存最近 64 个事件供现有连接消费。连接落后超过缓冲上限时关闭。事件只在本进程发送，重连通过列表补齐。

## 子账号与分享

- /v1/accounts 使用登录主体和 Beta 权限。支持列表、创建、改名、面板和记账偏好、今日统计。切换游戏先 POST game-check，再携带返回的版本作为 If-Match 请求 PATCH game。有分享时先撤销，再重新预判。DELETE /v1/accounts/{accountId} 在同一 Hub 事务清档、撤销该档案的普通连接并退休旧分享码，提交成功后发布 account_deleted。用户级匹配连接保留。
- GET /v1/accounts/{accountId}/events 只订阅本人当前档案，每 15 秒心跳，无历史重放。保留 Beta 的 `Cache-Control: no-store` 和流的 `Cache-Control: no-cache, no-transform`，同时发送 `X-Accel-Buffering: no`。每人每档案 8 条连接，账号流进程总计 4096 条，每个档案缓冲 64 帧，超限返回 429，落后时断开。
- /v1/accounts/share/v2 使用 account_id 和带双引号的 If-Match。/user/share-revocation 下的 verify、prepare、confirm、receipt 可在选择受限或 Beta 关闭时凭当前会话撤销。并发确认只等待已领取的撤销结果，仍在处理时通过 receipt 核对。密探公开视图、标签和星石公开视图已接。签名绑定 share.info.public-base-url、share.info.domain、签名配置和功能版本，整体替换前须与原站核对。
- prod、受控实例或存在 YUANHUB_JAR 或 YUANHUB_BINARY 时，复用工作目录 shared/state 下的 share-content-epoch、share-content.sha256 和 share-content.lock。共享锁采用 POSIX 记录锁。状态失效、封锁或模式不符时禁止扩权。启动时建同游戏名称唯一索引，保留旧索引待单独核验。首次保存重验记录时建过期和会话绑定索引。

## 本机双端比对

经本机切换演练授权后，在本目录运行 `python3 -B parity/rehearsal.py --kotlin-jar <独立工作树的 bootJar> --rust-commit <标准 release 内嵌的完整提交号>`。需要下列比对环境、Python 3.10+、htpasswd 和系统 Python，预留本机蓝绿槽的四个端口。标准包放在 `target/release/yuanhub-server`。演练复用同一对随机库和 Redis DB 12 的随机前缀，要求 DB 11、12 初始为空。实际启停两端进程，顺序核对三批写入、登录续期、账号事件和失败阻断。临时目录内的部署脚本副本只替换控制组挂载点，系统命令、反代和图像依赖使用桩，必须另行核验生产环境。输出只保留阶段、耗时和差异位置。

仅在另行授权的隔离比对轮次使用。先在 backend/ 运行 `./gradlew bootJar`，再在 backend-rs/ 运行 `cargo build --release -p yuanhub-server` 和 `python3 -B parity/run.py`。需要 JDK 21、Python 3、mongosh、redis-cli 和本机 Mongo、Redis。报告在 `parity/reports/<runid>.md`。仅剩工具精确核实的 b 类差异时仍列出差异并返回 0。其他差异、运行中断或清理失败均返回非零。详见[双端比对](MIGRATION.md#双端比对)。

存量回放须另获本机副本写入、恢复和销毁授权。准备两组相同的临时 Hub、Maa 库，名称为 `replay_<12 位小写十六进制>_` 加 `kt_hub`、`kt_maa`、`rs_hub` 或 `rs_maa`，仅使用本机 rs0。确认过期会话清理稳定、Redis DB 12 和 11 为空后，在本目录执行 `python3 -B parity/realdata.py snapshot --prefix <前缀>`。只读回放把 snapshot 换成 `run`，写入与换端回读换成 `write`，两者都追加 `--kotlin-jar <干净 bootJar>`。写入模式会改动存量档案、注入合成会话和诊断授权，并在停服后交换两端程序，保留对应数据库和本地媒体目录。启动维护与合成登录会改动临时库，重跑前使用 `restore` 删除并重建四个工作库。最后使用 `cleanup` 删除四个工作库与四个快照库。只在终端输出结构和计数，范围与限制见 [第 53 轮](MIGRATION.md#第-53-轮--存量文档与只读回放) 和 [第 56 轮](MIGRATION.md#第-56-轮--真实数据写入回放)。

获基准授权后，使用 Python 3.11+ 运行 `python3 -B parity/bench.py --kotlin-jar <干净 bootJar>`。先构建标准 Rust release，确保本机 Redis DB 12、11 均为空。脚本读取部署示例 D 组参数，顺序运行 Kotlin、Rust，对照相同初始数据的两份合成夹具。每项默认预热 3 秒、采样 20 秒，可用 `--warmup` 和 `--seconds` 调整。输出就绪时间、进程 RSS、成功吞吐、延迟分位数和错误数，方法及前后对照见 MIGRATION.md 第 49、50 轮。

公开读取使用 `python3 -B parity/run.py public`。默认从 backend/build/libs 选唯一 bootJar，也可用 `--kotlin-jar <路径>` 指定干净副本的 bootJar。库存和密探目录严格比较正文、重算弱 ETag，并交换标签检查单值及重复条件头的 304。inventory 和 operator 套件另核管理写入、非法输入、BSON 和公开目录缓存失效。公开读取按 D71–D75 和 D85 标注已登记差异，Beta 仅归一请求时间窗内的 `server_now`。

本机反代比对使用 `python3 -B parity/run.py proxy --proxy-part streams --kotlin-jar <bootJar>`，另两组将 `streams` 换为 `http` 和 `growth`。需要 Docker Desktop 和已拉取的官方 `nginx:alpine`。仅发布回环随机端口，应用和管理分口，按本次名称及容器 ID 回收。三组分别核对真实心跳与 300 秒轮换、媒体与请求大小、合成成长模型与审计。配置见 [proxy.conf](parity/proxy.conf)，生产侧待核对项见[切换清单](deploy/cutover-checklist.md)。

登录与权限比对使用 `python3 -B parity/run.py auth`，另需 htpasswd。运行时生成两个用户与签名材料，核对登录限流、会话、角色、选择和跨账号拒绝。只用本轮随机 Mongo 库和从 Redis DB 1–12 选出的两个空库。登录尝试超限时按 PTTL 向下取整到秒，至少返回 1 秒。

内容写入使用 `python3 -B parity/run.py content`，沿用相同的隔离与登录工具。用四个合成用户、隔离内测活动和本地图片验证 demo、帖子、导航与首页偏好、通知、公告和帮助。每次写后比对规范 EJSON 和索引，再交换限定集合的文档，按同一写入结果逐方向比对 HTTP 回读。拒绝与回滚也检查存储。

账号写入使用 `python3 -B parity/run.py account`。需要支持 POSIX 记录锁。两名合成用户覆盖子账号、分享、撤销回执、开放授权、匹配和删除。只在本轮临时目录写入分享代次与锁文件。报告逐集合列出删除失败回滚、成功提交和重复删除的前后数量。分享读取遇独占锁时同样返回 `Cache-Control: private, no-store`。公开分享 POST 要求 JSON，媒体类型不匹配时按分享异常返回 503。

媒体、反馈与诊断使用 `python3 -B parity/run.py media`。依次执行 media.json、feedback.json、diagnostics.json，共用三个合成用户。每个检查点交换指定集合与两侧临时媒体卷，核对路径、文件内容和跨端下载，拒绝和回滚时检查残留。代理只为本轮诊断主体放行已核对的双键额度脚本。COS、邮件和调度保持关闭。诊断日志要求 COS 绑定，本地仅验证拒绝路径和独立 gzip 解码。站内反馈、开放反馈与诊断附件均在授权后支持单段 Range，返回 `Accept-Ranges: bytes`。

关卡、账本、兑换码、日历、成就、羁绊、据点和年度回顾使用 `python3 -B parity/run.py ledger`。依次读取 ledger.json 和 progress.json，战斗羁绊标识在运行时从 bootJar 读取。两个服务进程使用上海时区。并发请求共用一次提交后的存储检查，年度回顾只读。日历导入摘要按声明顺序保留空值，成就与羁绊的个人预览令牌只在签发进程有效。报告列出令牌字节长度及相等性，不记录令牌原文。

库存与邮箱使用 `python3 -B parity/run.py inventory`。仅隔离进程显式开启 dataSync。运行时从 bootJar 读取道具目录，使用合成账号和条目核对快照、奖励、储备、领取、消费联写及单向上传回执。每步交换八个业务集合，检查索引和双向回读。上传身份样本由 Spring 的 ObjectMapper 及 Rust 纯函数测试 `parity_inventory_upload_bytes` 分别核对，实际写入的摘要另与预期原文字节核对。

密探、星石、训练、扫描与面板共建使用 `python3 -B parity/run.py operator`。仅隔离进程显式开启 dataSync、syncDownload、taskExecution。使用合成密探和本地 PNG，按检查点交换 25 个集合和临时媒体卷，核对回执、索引、双向读取及突破校准。成长预览绑定签发进程，互读后先换回再执行。单向上传原文由 Spring ObjectMapper 和 `parity_operator_upload_bytes` 分别核对。训练并发领取在事务冲突后重读回执。密探升级撤销兼容 Spring 写入的 OperatorEntry 类型标记。共建本地私图经授权后支持单段 Range。

招募使用 `python3 -B parity/run.py recruitment`，另用 `python3 -B parity/run.py recruitment --legacy` 回放旧版追加与撤销。仅隔离进程开启 dataSync、syncDownload 和招募同步写入，旧版再将合并动作设为 none。两名合成用户共用合成卡池与密探，每次交换 11 个业务集合，双向回读后按需取同一份已核对的档案计算计划。报告记录摘要原文长度、回滚和互读结果。站内导入预览令牌只在签发进程有效。开放同步错误使用默认安全缓存头，成功的候选文档按原始 JSON 字节返回。

公开读取按媒体类型协商响应，普通 OPTIONS 返回允许的方法，预检和未授权响应不附加路由的 Allow。分享使用 private, no-store。静态错误按资源目录内的相对路径提示，账房保留同序条目的查询顺序。双斜杠路径返回 400，直接 GET /error 返回 500。库存和密探目录的 HEAD 与 GET 同样公开，关卡目录的重复布尔参数取首值。管理探针支持 Actuator JSON 与普通 JSON，启用探针时根健康响应列出 liveness 和 readiness 两组。

草稿与预设用 `python3 -B parity/run.py drafts`。以合成用户、档案和成员检查 TEAM、PANEL 和预设的索引、末槽、重名、版本、拒写及双向回读。只检查面板输入校验和引擎不可用响应。`python3 -B parity/run.py drafts --panel-off` 另查关闭面板与自动索引时的路由及存储。

签名与文档用 `python3 -B parity/run.py signatures`。复用 bootJar、合成发布包与一次性密钥，在本机调用 Kotlin 选择服务、令牌加密类、SDK 签名方法及 Rust 纯函数测试。需要 Cargo 离线依赖。TC3 和 COS 只计算签名，不发起请求。双端交换选择和事件后回读并重放。报告按检查项计数。

绑定边界用 `python3 -B parity/run.py edges`。用合成登录、注册和发布草稿请求逐字节比对别名、分块、上限、递归、标量、数字和 UTF-16 长度边界，保留错误响应与限流命令差异。

内测写入用 `python3 -B parity/run.py beta`。只在隔离进程启用本地活动并将 Beta 缓存时长设为零。核对末名额、取消重排、通知与重置回滚。开放授权用 `python3 -B parity/run.py openapi`，显式开启 dataSync、syncDownload，核对缩权、撤销、匹配重建、单向上传占位和跨端重试。两组均按写入检查点交换限定集合，回读后换回，发信与调度保持关闭。

事务边界用 `python3 -B parity/run.py boundaries`，使用标准构建。每端启动两个关闭调度的进程，复用回环代理，禁发邮件，只读取本次签发的合成验证码。先丢成功应答，再在本轮所有权已核验的随机库内恢复合成初态，做跨进程并发、重放及撤权时序检查。同时交换注册流程和诊断回执，验证旧行重放、跨主体冲突和回退读取。详见[第 45 轮](MIGRATION.md#第-45-轮--旧回执存量索引与路由矩阵)。

运行期比对在 backend-rs/ 执行以下步骤。仅专用构建配合 runtime 夹具时启用三倍速定时器，不加速业务时间或停机时限。复制后重新生成标准二进制。禁止发布专用构建。

```sh
cargo build --release -p yuanhub-server --features parity-clock
cp target/release/yuanhub-server target/release/parity-runtime
cargo build --release -p yuanhub-server
python3 -B parity/run.py runtime
```

B1、H1、H5 另用同一专用构建。将上方复制命令的目标改为 `target/release/parity-matrix`，同样恢复标准构建后运行 `python3 -B parity/run.py matrix`。加 `--panel-off` 比较关闭入战面板的路由表。仅 matrix 读取临时目录的业务时钟和 Spring、Axum 实际注册表。比对本地应用控制器，排除目录、框架资源和管理探针。额外启动一个 Rust 进程复用本轮 Kotlin 隔离库，检查索引和 TTL。年度分区故障只通过本轮代理拒绝指定读取。

runtime 每端两进程共用本端随机库、Redis 代理和受管状态，仅主进程开启定时器。传入 --kotlin-jar 时，模拟发布与服务启动共用该 JAR。以 HEAD 的 feature-guard 在临时目录核对两槽受保护版本信息、发布、排空和恢复。Mongo 回环代理只丢弃目标招募事务的成功提交应答，另测依赖不可用和停机。无真实部署、系统单元或外部存储操作。

邮件用 `python3 -B parity/run.py mail`。只有本套件开启 SMTP，两个独立的回环监听端口只接收合成邮件。核对 MIME、模板、失败重试、退出排空和超时。SES 使用 bootJar 的应用拦截器与 Rust 的离线请求构造，核对两种模板及 TC3，不访问外部服务。

规则用 `python3 -B parity/run.py rules`，另加 `--missing` 检查规则文件缺失。两种情况都不配置引擎。文件存在时使用 bootJar 中的临时 JSON 副本，只验证路径检查。此模式还以独立合成规则包和临时私有卷运行两端的面板规则与反馈保留命令，只操作本轮随机库。

Redis 用 `python3 -B parity/run.py redis`。需要 htpasswd 和 Cargo 离线依赖。以 HEAD 的四份 Lua 核对 bootJar、Rust 编译常量及代理实际调用。只用选中的两个空库和本轮前缀，禁用发信及 COS。启用原生调度，等待两轮 60 秒版本统计刷写。代理只对本轮命令模拟脚本未命中、失败和延迟，最后关闭本轮监听端口验证断线与拒连。报告保留状态、重试秒数、计数及 TTL，省略验证码。分享查看与撤销的限流存储故障均返回 HTTP 503 和带 UTF-8 声明的 JSON。

SSE 用 `python3 -B parity/run.py sse`。在两端隔离进程开启原生调度，使用合成内测活动，Beta 缓存时长设为零。保留 15 秒心跳和 300 秒通知流轮换。两类流分端、分轮建立最多 4097 个本机连接，需要足够的文件描述符和临时端口。报告旁的 `<runid>.sse.jsonl` 记录合成流的响应头、帧原文、相对秒数和结束原因，不含请求凭据。容量检查只读取首帧。

## 验证边界

四个 crate 继承工作区 lint，禁止 unsafe，测试外拒绝 unwrap、expect 和 panic。使用 `cargo clippy --workspace --all-targets -- -D warnings` 检查。仅对可证明的不变量局部标记带理由的 `#[expect]`。启动配置和内置佩戴限制解析失败时返回错误退出。

单测覆盖 JWT、刷新重试窗口、BSON 类型、安全规则、配置覆盖顺序、能力策略、分享代次、版本格式和跨日、发布凭据、响应字节和错误状态。单测不启动服务，不访问 Mongo、Redis 或运行目录的状态文件。HTTP 联调、数据库互读和整体切换前比对须另行授权。

## 偏好、更新日志和示例帖子

- 登录后按 desktop 或 mobile 读取、保存 /v1/nav/preferences/{mode} 和 /v1/today/preferences/{mode}。PUT 上限 4 KiB，首次 expected_version 为 0，冲突时重新读取。
- GET /v1/changelog 默认读取第一页 10 条。管理接口 /v1/admin/changelog 分开校验编辑和审核权限。正文按 media_id 核验公开图片，保留草稿或已发布版本已有的引用。审批发布使用送审快照。
- POST /v1/release/changelog-draft 只建草稿。X-Release-Changelog 单独匹配环境变量 YUANHUB_CHANGELOG_DRAFT_TOKEN，留空返回 404。按版本幂等，不接入发布脚本。
- /hub/post 依赖 samplePosts 和 crossUserVisibility。GET 公开，POST 需要登录。作者只返回用户标识及用户名。

## 媒体与帮助中心

- 登录后向 POST /v1/media/upload 提交 multipart 的 file，业务上限由 share.media.max-size 控制。普通上传受 publicMediaUpload 开关限制，更新日志编辑者可用。feedback=true 强制私有，purpose=help 优先，需帮助编辑权，只收图片，articleId 可省略。仅公开图片返回完整 URL。
- SHARE_MEDIA_DIR、SHARE_AVATAR_DIR、SHARE_XINZHI_DIR 和 SHARE_PORTRAIT_DIR 分别映射 /media、/avatar、/xinzhi 和 /portraits。SHARE_PRIVATE_MEDIA_DIR 必须独立于上述所有目录。切换前须挂载原持久卷，默认相对目录随工作目录改变。临时文件和正式文件在同一卷，要求支持硬链接。
- COS 默认关闭。启用时配置 SHARE_COS_ENABLED 及同前缀 REGION、BUCKET、SECRET_ID、SECRET_KEY。ENDPOINT 可省略，PUT_URL_TTL_SECONDS、GET_URL_TTL_SECONDS 默认 600、300。CONTRIBUTION_DIRECT_UPLOAD 默认开启，仅在 COS 启用时有效。具体权限和生命周期见 [私有图片配置](../backend/docs/cos-private-images.md)。普通上传不写 COS。已接诊断直传和授权下载。共建支持本地私图和 COS 直传，沿用图片不会延长原图保留期。过期共建直传首次 60 秒后清理，后续固定延迟一小时，仅 COS 启用时执行。
- GET /v1/help/articles、/v1/help/articles/{id}、/v1/help/pages/{pageKey} 和 /v1/help/search?q= 仅返回未删除的公开版本。/v1/admin/help 下文章、历史、分类和选项都要求 help_center:write。修改文章传 expected_version，历史恢复只更新草稿。发布前检查 Markdown 图片网址、代码块和原始 HTML。
- 诊断清理首次延迟 60 秒，后续固定延迟一小时，包含过期媒体、旧事件、旧诊断工单和本地孤儿文件。feedback_retention 是独立离线程序，仅供整体切换后单独授权使用。默认或 inspect 输出计数，apply 只处理指定动作和单个对象。必须显式指定 RETENTION_HUB_MONGO_URI、RETENTION_EXPECTED_DATABASE 和两个媒体绝对目录。写入额外核对 RETENTION_OBJECT_ID 及 RETENTION_CONFIRM 与库、动作和对象的一致性。HTTP 服务不执行该程序。

## 关卡、账房与兑换码

- GET /v1/level/catalog 支持 game、cat_one、cat_two、q、include_archived 和 open_only。列表成功时返回弱 ETag，详情用 /{levelKey}。管理入口为 /v1/admin/level-catalog。
- GET /hub/ledger/catalog 公开。登录后使用 /hub/ledger/plan 和 /hub/ledger/purchases。已购量按子账号、游戏、礼包和限购批次同步，空批次仅记录，已核实批次由页面计算剩余额度。管理入口为 /v1/admin/ledger。
- GET /v1/redeem-codes 要求 game，可选 event_id。登录后传本人 account_id 可查已兑换状态。PUT 或 DELETE /v1/redeem-codes/{id}/redemption 使用 account_id 标记或取消。并发标记冲突后只回查本人档案、当前可用兑换码和已提交标记。管理入口为 /v1/admin/redeem-codes。
- 服务启动从同树编译资源补缺账房目录及计数器。目录缓存使用 share.perf.catalog-cache-ttl-seconds，方案上限使用 share.ledger.max-plans-per-user。已测范围和切换阻断项见[迁移账本](MIGRATION.md)。

## 活动日历、成就和羁绊

- 登录后通过 /v1/activity-calendar 查询活动。subscriptions、private-items 按本人 account_id 区分游戏账号。奖励编辑、日历维护和建议审核分别检查权限。日历管理入口为 /v1/admin/activity-calendar。
- /v1/achievements 和 /v1/bonds 提供目录、档案、单条修改、批量修改、导出及导入。导入先请求 import/preview，确认时向 import/confirm 提交相同文件、策略、版本和预览令牌。每类档案每个账号只保留最近一次预览，10 分钟后失效，切换游戏会清除。预览仅存当前进程。
- 管理目录入口为 /v1/admin/achievement-catalogs 和 /v1/admin/bonds/catalog。旧成就资料存在兼容问题时可用 scope=legacy 导出，先处理旧资料再改目录。羁绊没有补报入口。
- 开放日历按 calendar:read 和绑定账号读取。三组差异和未验证范围见[迁移账本](MIGRATION.md)第十二轮。

### 据点、年度回顾和本地示例

- 本人可通过 GET、PUT /v1/stronghold?account_id=… 读取和按修订号替换据点记录。提交后发送 stronghold 事件。
- GET /v1/year-review?account_id=…&year=… 只对通过内测检查的超级管理员开放，仅查询本人账号。按上海自然年统计，支持旅程、记录志、密探、白金币、盘点余额、心纸、出金和抽数。常驻池按批次创建日或单条获得日归年，单条未填日期按创建日归年。限时池按开池日归年。
- 仅 local 且非 prod 注册匿名 GET、POST /demo 和 GET /demo/{id}，读写 MaaBackend.demo。示例创建和据点提交的 JSON 上限为 1 MiB。详见[迁移账本](MIGRATION.md)第十三轮。

## 招募档案

站内命令和导入确认按用户、账号和请求号查回执。同号同文返回原回执，异文 409。遇到写入或修订冲突，在失败事务外重新核对账号并查回执。底层事务竞争时，首次未命中再分别等 10、30、60 毫秒后重查，每次复核归属及摘要，不自动重做写入。没有回执时保留冲突，客户端应先核对结果，避免换号重复追加。

- GET /v1/recruitment/catalog?game=… 公开，支持弱 ETag。个人路径需要登录和内测资格。GET /v1/recruitment/{archive,events,batches,export} 传 account_id。翻页须保持筛选、顺序和档案版本一致。
- POST /v1/recruitment/commands 传 account_id、expected_revision、request_id、operation 和 data。提交结果不明时保持原请求重试。已启用且可见的卡池可以提前记录。目录和旧授权分别由 /v1/admin/recruitment-catalog 与 /v1/admin/recruitment-access 管理。
- POST /v1/recruitment/import/preview 和 /commit 支持完整备份与普通记录。预览只在当前进程保留 600 秒，最多 4096 份。确认时带回相同账号、文件、选项、预览令牌、文件摘要、目标版本和新的请求 ID。提交结果不明时原样重试。导出包含已删除记录，事件与批次各最多 20000 条，完整备份最多 5 MiB。导入请求体最多 16 MiB，普通记录展开的卡池快照累计最多 10 MiB。
- GET /v1/recruitment/sync/batches 传 account_id、limit（默认 20，范围 1–50）。POST /v1/recruitment/sync/undo/preview 和 /commit 在 7 天内撤销符合条件的上传批次。撤销请求体最多 4096 字节，两个接口各限每人每分钟 30 次。
- share.openapi.yuanassist-recruitment-sync-actions 默认 edit,delete,restore,progress,batch,order,conflict，设为 none 时使用旧版受限计划。同步预览、候选结果和回执沿用原有集合。站内撤销与开放同步共用批次和回执，详见[迁移账本](MIGRATION.md)第二十三、二十四轮。

## 站内库存

自动建索引开启时，`inventory_deleted_records` 同时建立外层记录号唯一索引和内嵌 `record.*` 索引。切换前需核对历史备份的内嵌归属和记录号唯一性，旧数据若有冲突会导致建索引失败。

- /v1/inventory 提供当前库存、流水、收藏、心纸修正、资源记账、奖励补记、时段统计和 V2 交换。普通查询直接读当前库存。导入按登录用户、子账号和记录号去重，导出默认生成绝对快照，include=current,rewards 追加历史奖励。
- 公开目录和版本图标使用 /v1/inventory/catalog。管理端 /v1/admin/item-catalog 需要 operator_catalog:write。编译引用同一工作树的 inventory/items.json，首次使用补缺失道具及未维护的图标链接。密探目录与公开图鉴共用首次播种、回填和缓存，预览与资源只读查询不播种。
- 库存 JSON 上限 32 MiB。密探升级、重置和星石完成复用库存版本。开放库存导入由服务端写入连接来源。实际范围、差异和切换前待比对项见[第十四轮迁移账本](MIGRATION.md#第十四轮--inventory)。

## 游戏邮箱

- 站内 /v1/inventory/mailbox-reserve 要求本人登录、Beta 权限与 account_id。GET 当前储备、GET /history、GET /daily-status 均只读，POST /sync 显式补算后重读。业务日按上海时间 05:00 切换，无独立定时器。
- PUT 按 expected_version 覆盖储备。自动累计配置省略保留、null 关闭，手动包含当日邮件时用 manual_today_included 指明 coins 或 tickets。保存和补算不增加库存。
- POST /claim 接受 expected_version、operation_id 和可选 selection。并发冲突后按归属和选择摘要核对流水与领取历史，命中返回当前储备。超时按原文重试，已删除的领取流水须显式恢复。批量领取和标准月卡导入均在各自的 Hub 事务中同步处理邮件、历史和库存。详见[第十五轮迁移账本](MIGRATION.md#第十五轮--mailbox)。

## 管理端成长反推

四个 POST 均在 `/v1/admin/operator-growth/`，仅激活的超级管理员可用。按用户及接口每分钟限 `context` 20、`resolve` 40、`preview` 60、`export` 3 次。前三者审计只记操作名。导出还需用户 ID 在 `share.growth.export-users`（`SHARE_GROWTH_EXPORT_USERS`，逗号分隔，默认空）中，服务端重新匹配并核对图鉴后才返回单个 camelCase 规则，成功时审计记录图鉴 ID。禁止缓存，禁止把模型、请求样本和导出内容写入日志或交付物。

沿用 `share.mongo.hub-uri` 指定的私有 Hub。维护者独立安装版本，服务端每次读取 `operator_growth_model_states` 中的 `active`，按 version 读取 `operator_growth_models`，核对 payload 原文 SHA-256 后在进程内缓存一个版本。没有文件回退、安装或切换接口。模型缺失或摘要无效返回 503，旧会话返回 409，须重新获取 context。请求使用 snake_case，最多 110 条不同等级及突破阶段组合，业务输入无效返回 422。

## 图鉴图片

- 编译时引用同树的 `backend/src/main/resources/catalog-image-links.json`。`share.catalog.image-hosts`（`SHARE_CATALOG_IMAGE_HOSTS`）为逗号分隔主机名，默认 `patchwiki.biligame.com`。只允许 HTTPS、无用户信息且主机精确匹配的链接。管理端可用 `GET /v1/admin/item-catalog/image-hosts` 读取，须有 `operator_catalog:write`。
- 道具管理 multipart 的 item JSON 和响应使用 `icon_link`。密探管理 JSON 和响应使用 `xinzhiLink`、`portraitLink`、`portraitCrop`、`avatarLink`、`avatarCrop`。普通编辑省略或传 null 保留旧值，空白链接表示清除且不自动补回。已上传图片独立保留。公开目录按当前主机配置过滤直链。
- 两种裁切均使用有限的 x、y 和正的 w、h，可越界。立绘 feather 默认 0.18，范围 0–0.5。left、right 和 clipTop、clipBottom 各对均非负且和小于 1。头像 mask 支持 228x366（默认）或 192x192，custom 默认 false。非法输入返回 422，道具为 invalid_item_catalog_entry，密探为 invalid_image_link 或 invalid_image_crop。

## 密探目录和基础档案

同一进程内，密探 V2 按用户串行导入整批，V3–V5 和开放扫描按目标账号与记录号排队。同号同文按已有记录返回，V2 计入 duplicates，扫描按条返回 unchanged 或 review。异文沿用 V2 的 409 和扫描的 rejected。升级、重置、星石完成与同步也按各自操作标识排队。进程间仍依靠 Mongo 的事务、唯一约束和持久化回执。

- GET /v1/operator/catalog 公开读取图鉴，支持弱 ETag。首次使用时引用同一工作树的 operator/operators.json，空库播种，旧库仅补缺失的形态、奇闻资料、默认直链与裁切和本地图片关联。管理端 /v1/admin/operator-catalog 需要 operator_catalog:write。头像、心纸和立绘沿用 share.avatar.dir、share.xinzhi.dir、share.portrait.dir。立绘预览依赖 share.portrait.normalizer-dir 下的现有运行环境和处理程序。
- /v1/operator 下 current、annotations、organization、relationships 和 {operatorId}/milestones 读取或修改本人档案。个人接口使用登录态、Beta 和 account_id，关系规则目录使用 game，关系功能另查权限。当前校正需要 game、expected_revision 和 reason。combat_stats 支持部分更新、清空和观测签名，成长、奇闻或星石变化会使旧观测失效。
- POST /v1/operator/import 支持 V2 整批提交和 V3–V5 逐记录提交。V2 并发冲突后只回查，整批归属与记录正文匹配才返回重复成功。POST /v1/operator/import/preview 仅支持 V3–V5，只读已持久化目录，单次最多 4096 项，含完整标注快照生成的重置项。JSON 正文上限 32 MiB。带 document 的请求需提供 account_mapping，目标账号必须属于本人。
- GET /v1/operator/scan-reviews 按 account_id 列待复核项，DELETE 同路径另传 record_id 和 operator_id。GET /v1/operator/records 分页查看 V2 记录，DELETE /v1/operator/records/{recordId} 按接收顺序重放该游戏的剩余记录与校正。GET /v1/operator/export 传 account_id 或 scope=all，直接返回交换文档。默认 V2，保留独立化极和等级突破请选 version=5。
- GET /v1/operator/growth-targets 和 /heart-targets 按 account_id 读取本人养成目标和心纸目标。各自追加 /{operatorId} 后可 PUT 或 DELETE，写入带 expected_revision，删除通过查询参数传版本。养成目标支持部分修改和 targets=null 整组清除。心纸目标单独保存化极阶段及觉醒。
- /v1/operator/upgrades 与 /v1/operator/resets 都先 POST /preview，再 POST /execute，执行时带 Idempotency-Key 和原 preview_token。两类预览各最多 4096 条，分别有效 60 秒和 300 秒，进程重启后失效。升级由服务端计算道具和心纸，五铢钱只展示，SP 化极返回 422。重置须核对游戏内返还并传 confirmed_game_preview=true。
- 两类操作均可 POST /{id}/undo-preview 后 POST /{id}/undo。升级撤销传 account_id，重置撤销还需 game 和撤销预览返回的 preview_token。GET /v1/operator/resets 以 account_id、game、operator_id 和可选 cursor 查历史。库存和成长同事务写入。响应丢失时保留原请求与操作编号重试。
- 导入和删除重放会在原事务内清理失效的星石穿戴。升级、重置及撤销需要联写时也使用原事务。失败回滚当次事务，V3–V5 先前已提交的记录保留。开放扫描写入复核队列，提交后按条发布 operator_scan_import。

## 普通面板规则离线维护

仅独立程序读取 PANEL_HUB_MONGO_URI，连接串必须显式指定目标库，无应用配置回退。规则包留在仓库外。仅在另行授权后使用。与入战面板引擎无关。

1. `panel_rules_maintenance import <private-bundle.json>` 校验 1–10,000,000 字节的文件和已发布目录，建索引后在同一事务内只插入新版本，重复版本失败，成功后不自动激活。
2. `panel_rules_maintenance activate <game> <version>` 重新读取目标库版本，复核游戏和目录能力后更新对应活动指针。失败或提交结果未知时先核对数据库状态。

## 星石

- 登录后用 account_id 访问 /v1/star-state/current、/rebuild、/recovery-points 和 /v1/star-loadout/current。保存带代次和版本。/v1/star-loadout-presets/current 只按登录用户区分。恢复前保留安全副本，待继承的计划要先确认或放弃。
- 本地识别文件先 POST /v1/star/inventory-sync/preview，再带预览版本 POST /v1/star/inventory-sync。自动同步使用 /open-api/star/inventory-sync，范围扫描追加 /scoped。完整与范围扫描都替换整个背包。按批次查询回执，重试保留原批次和内容。/open-api/star/inventory 的读取与逐颗修改各自校验连接授权。
- GET /v1/star-state/completion-context 返回星石、瓶子余额和库存版本。POST /v1/star-state/completions 使用正文里的 account_id、三项版本及 operation_id。并发写冲突时有限等待并核对本人档案的同文回执。提交结果未知时以原请求重试或 GET /v1/star-state/completions/{operationId} 查回执。
- POST /v1/star/share/view 仅传 code。只公开授权游戏的脱敏背包，不返回实例编号、计划和穿戴。分享请求上限 2048 字节，其他星石 JSON 上限 32 MiB。
- 自动建索引开启时创建星石索引。非 test 启动时检查 star_completion，仅移除名称、唯一性及有序字段均符合历史误建定义的嵌套索引。切换前比对项见[迁移账本](MIGRATION.md)第二十一轮。

## 密探面板、共建和分享

- POST /v1/operator/panel/{preview,current,garrison-options} 使用所属游戏的站务整理的成长数据。支持空槽和全橙星石。缺规则、资料不完整或穿戴代次失配时查看 status、reason、missing_fields。镇守按目标返回候选，保留前端的角色去重和条件匹配。
- /v1/operator/panel-contribution 支持征集窗口、投稿、撤回、复用截图及站务审核。管理操作需 panel_contribution:manage。审核参考值不使用估算结果。
- /v1/operator/share 旧接口只读、复用或关闭。启用和换码走账号分享设置。推荐 POST /v1/operator/share/view，正文仅含 code。匿名查看不提供自动计算值，标签须由本人预览确认。

## 密探训练计划与执行

站内路径以 /v1/operator 为前缀，使用 JWT 和 Beta 校验，响应禁止缓存。除常用支出模板和待核对账号列表外，都要传 account_id。

- GET/PUT /training-workspace 和 /training-plans/{planId}/stamina-schedule 分别管理清单和体力日程，保存时传 expected_revision。开始、暂停和恢复使用 POST /training-plans/{planId}/lifecycle，移除或同时毕业使用 POST /training-plans/{planId}/members/{operatorId}/remove。POST /training-workspace/import-local 以 migration_id 去重，重试要保留原正文。
- GET/PUT /reserve-workspace 保存储备方案，切换游戏后旧方案只读。GET/PUT /custom-spend-templates 管理同一登录用户的共享模板，删除子账号不清理模板。
- GET/PUT /training-plans/{planId}/daily-tasks 传 date，分别查看、采用当日日程。PUT 同路径下的 /reserve 替换补足任务，PUT /{entryId} 记录完成情况。写入限当前清单和北京时间 05:00 切分的当天。遇到版本冲突先重新读取。
- /training-run 另需 operator_training_run:use。GET 查看，PUT 按储备方案版本新建或替换，DELETE 停止。新建还要开启 taskExecution 并通过工具用途检查。GET /training-run/review-accounts 列出待核对账号。批次状态为 uncertain 或领取满 30 分钟后，可 POST /training-run/batches/{execution_id}/resolve 提交 actual_runs。人工结算后剩余任务停止，奖励须另行导入。

## OpenAPI 连接和工具

- 启动时从 `share.openapi.storage-key`（默认环境变量 `YUANHUB_OPENAPI_STORAGE_KEY`）读取标准 Base64 编码的 32 字节密钥。与原服务保持相同，缺失或格式错误拒绝启动。不要在命令行或日志中输出密钥、连接码和票据。
- `GET /user/open-api/permissions` 公开。登录后使用 `POST /user/open-api/token` 和 `GET /user/open-api/tokens`，每子账号最多五条。修改权限或撤销必须带列表中的完整 If-Match 版本。secret 和 first-sync 仅限本人，后者仅认绑定来源的已生效库存流水。
- `share.openapi.yuanassist-recruitment-paused` 默认 true，`share.openapi.yuanassist-recruitment-sync-write` 默认 false。旧同步仅延续已有配对，写入另核同配对历史回执。V2 单向上传仅有库存和密探两个入口，要求显式开启 dataSync、对应写权限及 Idempotency-Key。失败占位保留。同键同文遇到占位时有限等待并复核当前授权，确认成功后返回空 204，仍未接受返回 422。同键异文返回 409。
- 匹配连接在 `/user/operator-match/connections` 单独管理，停用时同时清除本人的历史重复项。成就目录使用独立的 `openapi.catalog-read-key`（环境变量 `YUANHUB_CATALOG_READ_KEY`）。开放方法和切换前比对范围见[迁移账本](MIGRATION.md)第二十四轮。

## 战斗草稿与练度方案

`/v1/battle-drafts` 和 `/v1/battle-presets` 均需登录、内测准入和 `account_id`。GET 列表、POST 创建、PUT 或 DELETE `/{id}`，草稿另有 GET `/{id}`。每个游戏账号最多 100 份草稿和 50 个方案。更新传上次读取的 `revision`，版本冲突后重新读取。同一游戏下方案名称不可重复。

Rust 限制原始请求为 2 MiB，草稿的 `draft` 和方案整份 JSON 压紧后各限 1 MiB。槽位及重名保护依赖 Hub 库唯一索引，关闭自动建索引时须事先核实索引。

### 入战面板

`share.battle-panel.enabled`（`SHARE_BATTLE_PANEL_ENABLED`）为 true 时注册 `/v1/operator/panel/battle` 下的 7 个方法。默认关闭，local 默认开启。均需登录、账号选择检查和内测准入。保留 `share.battle-panel.rules`、`share.battle-panel.engine` 及对应的 `SHARE_BATTLE_PANEL_RULES`、`SHARE_BATTLE_PANEL_ENGINE`。启动只记录开关和规则是否为普通文件，不记录路径。引擎未内置，忽略 engine 路径。

- `GET /catalog` 与合法的 `POST /preview` 返回 503、`battle_rules_unavailable`。预览使用 application/json，成员结构错误先返回 422、`invalid_battle_panel`。每用户每分钟分别限 60、120 次。
- `/drafts` 支持 GET、POST，`/drafts/{id}` 支持 GET、PUT、DELETE。必传 `account_id`，保存带 `revision`。草稿独立于计算，按代号鸢面板格式校验，每账号独立 100 份。首次创建前在 Hub 的 `battle_panel_drafts` 建唯一索引 `battle_panel_draft_slot`，需具备建索引权限。预览和草稿请求原文限 2 MiB，草稿内层限 1 MiB。

# YuanHub Rust 后端

## 简介与状态

Rust 服务与 Kotlin 后端共用接口契约和存储格式。正式发布使用 [Rust 日常升级](deploy/upgrade.md)，Kotlin 保留迁移与备用能力。两种实现不得同时运行。

| crate | 职责 |
|---|---|
| yuanhub-domain | JWT、会话代次、功能注册表、文档校验、选择签名与状态转换 |
| yuanhub-application | 身份、注册、密码、资料、选择、事务端口、发布凭据、分享快照接口与客户端统计 |
| yuanhub-api | axum 路由、鉴权和主体提取、响应封装、错误映射、请求限制、CORS、gzip、tracing、utoipa 描述 |
| yuanhub-server | 构建元数据、配置、双 Mongo、BCrypt、异步 Redis、SMTP、腾讯 SES、文件快照和进程生命周期 |

## 构建与运行

使用支持 Rust 2024 的工具链和完整仓库。编译依赖同一工作树内的 `backend/src/main/resources/`，包括功能注册表、目录、邮件模板与 Redis 脚本。保留 `Cargo.lock`。以下命令在仓库根目录开始执行。

```sh
cd backend-rs
cargo build --locked --release -p yuanhub-server --bin yuanhub-server
```

手动 Rust CI 和集中发布可复用未变化的工作区库。服务程序仍按当前提交构建并核对内嵌 SHA。本地构建无需安装 sccache。缓存命中情况见[编译计时报告](../docs/development/testing.md#rust-发布构建计时)，保留 3 天。

启动前准备独立的 MongoDB 5.0+ 副本集和 Redis。通过受保护的环境配置提供签名密钥和连接码存储密钥。启动可能建索引、补充目录和运行维护任务。使用 `local` 前请核对[本地配置](resources/application-local.yml)中的数据库连接，仅在独立开发环境执行。

```sh
SPRING_PROFILES_ACTIVE=local SERVER_ADDRESS=127.0.0.1 \
  SHARE_SCHEDULING_ENABLED=false ./target/release/yuanhub-server
```

通过管理端口的 `/actuator/health/readiness` 检查就绪状态。停机使用 TERM，等待请求与后台任务排空。构建失败先核对工作区资源及依赖，启动问题见[故障排查](deploy/troubleshooting.md)。

## 配置项

### 配置文件与优先级

- 编译内置 resources/application.yml，默认 dev。利用 SPRING_PROFILES_ACTIVE 指定逗号分隔的 profile，按顺序叠加。local 与 template 有内置覆盖文件，template 不会随 dev 自动启用。工作目录及 config/ 下的 application 与 application-对应环境 文件支持 .yaml、.yml 和简单 .properties。可用 SPRING_CONFIG_ADDITIONAL_LOCATION 追加逗号分隔、以斜杠结尾的本地目录。
- 同名环境变量高于 YAML。支持点转下划线、连字符移除或转下划线、全大写，支持行内多个 `${变量:默认值}`、嵌套变量名和默认值。SPRING_APPLICATION_JSON 优先级更高，最后应用 `--键=值`。敏感配置只通过受保护的配置源提供。后端与产品版本分别使用 YUANHUB_BACKEND_VERSION、YUANHUB_PRODUCT_VERSION。功能预设、发布凭据和文档摘要直接读取进程环境。
- 常用布尔值支持 true/false、yes/no、on/off 和 1/0，大小写不限。无隔离适配器时运行入口拒绝 test、agent-test 和启用 share.agent-test.enabled。

### 存储、身份与邮件

- 主连接 SPRING_DATA_MONGODB_URI 在 dev 下须显式提供。SHARE_MONGO_HUB_URI 为空时复用主客户端并选 HubBackend，等于主 URI 时保留 URI 的库名，其他 URI 建独立池。未指定库名分别回退 MaaBackend、HubBackend。Mongo 消息默认不压缩，带宽受限时可在对应连接串中显式设置 `compressors=zlib`。密探现状使用 MongoDB 5.0 及以上的会话快照，部署前需核对副本集版本。
- SPRING_DATA_REDIS_URL 优先，否则绑定 HOST、PORT、DATABASE、USERNAME、PASSWORD 同前缀键。Redis 连接按需建立。
- 所有环境须通过 SHARE_JWT_SECRET 或外部 share.jwt.secret 提供非空签名密钥，local 无内置密钥。非 local 或 prod 同时检查长度、占位值和发信配置。share.jwt.header 默认 Authorization，share.jwt.expire 与 share.jwt.refresh-expire 分别为 21600 和 604800 秒。登录来源限流只从可信代理向前解析 X-Forwarded-For，默认仅本机，覆盖项为 server.tomcat.remoteip.internal-proxies。
- 启动时从 `share.openapi.storage-key`（默认环境变量 `YUANHUB_OPENAPI_STORAGE_KEY`）读取标准 Base64 编码的 32 字节密钥。需要延续已有连接时须沿用对应密钥，缺失或格式错误拒绝启动。不要在命令行或日志中输出密钥、连接码和票据。
- 设置 YUANHUB_DOCUMENTS_SHA256 后，启动时读取工作目录下的 `shared/documents/<摘要>.json`。受控实例必须设置。摘要、包结构或当前生效版本无效时拒绝启动。非受控实例省略该变量可使用旧注册流程。[文档包](../backend/deploy/document-bundle.md)中的联系方式支持邮箱或带 `qq-group:` 前缀的 QQ 群号。群号以纯文本展示，使用前须同步更新前端和 Kotlin 备用端。
- share.vcode.expire 默认 600 秒。debug.email.no-send 为 true 时仍签发验证码，跳过外部投递。启用投递后 SHARE_EMAIL_PROVIDER 默认 smtp，按 share.mails 顺序轮询，复用 Kotlin 的两份邮件模板。tencent-ses 使用 SHARE_SES_REGION、SHARE_SES_SECRET_ID、SHARE_SES_SECRET_KEY、SHARE_SES_FROM_ADDRESS、SHARE_SES_FROM_NAME、SHARE_SES_REGISTER_TEMPLATE_ID 和 SHARE_SES_RESET_PASSWORD_TEMPLATE_ID。两个模板编号必须为不同正数。异步投递失败不切换供应商，不记录地址、验证码和上游正文。

### 腾讯 SES 注销邮件

将以下示例合入 `shared/backend.env`，模板编号换成同地域已审核的值。凭据通过服务端私有环境注入。注册与找回模板必填，三个注销模板可以分别配置。所有已配置的模板编号必须是互不相同的正整数。

```dotenv
SHARE_EMAIL_PROVIDER=tencent-ses
SHARE_SES_REGION=ap-guangzhou
SHARE_SES_FROM_ADDRESS=noreply@notice.example.com
SHARE_SES_FROM_NAME=YuanHub
SHARE_SES_REGISTER_TEMPLATE_ID=101
SHARE_SES_RESET_PASSWORD_TEMPLATE_ID=202
SHARE_SES_CLOSURE_CODE_TEMPLATE_ID=303
SHARE_SES_CLOSURE_REQUESTED_TEMPLATE_ID=404
SHARE_SES_CLOSURE_COMPLETED_TEMPLATE_ID=505
```

- 注销验证码模板只用 `{{code}}`，有效期文案应与 `share.vcode.expire` 一致。未配置时发码接口返回 HTTP 503，不占用 60 秒限发。注册和找回仍可用。
- 申请通知模板只用 `{{deadline}}`，与 SMTP 共用北京时间格式，如「12 月 26 日 15:20（北京时间）」。完成通知模板无变量。任一通知模板缺失时只记对应邮件的投递失败日志。
- 注销模板编号缺省、留空或设为 0 均表示未配置。部署环境文件不接受空值，未配置时省略该项或填 0。

### HTTP、探针与调度

- HTTP 使用 server.address、server.port（SERVER_ADDRESS、SERVER_PORT），缺省绑定所有 IPv4 接口的 8080 端口。仅本机使用时显式设置 localhost。前端表单 30 KiB，multipart 总量 50 MiB、单文件 12 MiB、最多 50 个 part。业务媒体另有 10 MiB 配置。请求日志记录方法、路由模板、耗时、状态、请求号、慢请求标志及适用的错误分类，不回显请求号。收到停机信号后默认最多等待 30 秒。
- 管理口 management.server.port 默认与应用同端口，-1 关闭，独立端口可另设 management.server.address。槽位使用 MANAGEMENT_SERVER_PORT 和 MANAGEMENT_SERVER_ADDRESS 并限制回环。仅公开 /actuator/health 及 probes.enabled 控制的 /liveness、/readiness 子路径。存活不查依赖，就绪默认检查服务状态、两个 Mongo 库、Redis 与工作目录可用空间。成功返回 HTTP 200 和 `{"status":"UP"}`，失败返回 503，不暴露细节。
- logging.file.name 默认 ./logs/latest.log，留空仅输出控制台。logging.logback.rollingpolicy 下 max-file-size 默认 10 MB，按本地自然日或大小滚动，max-history 默认 30 天，clean-history-on-start 默认 true。各槽位单独设置 LOGGING_FILE_NAME。JSON 同时写 stdout。`YUANHUB_LOG_LEVEL` 支持 info（默认）、warn、error，启动时读取。筛选命令与故障处理见[日志与排查](deploy/troubleshooting.md)。
- springdoc.api-docs.enabled 控制 /v3/api-docs，另开 springdoc.swagger-ui.enabled 提供 /swagger-ui 和 /swagger-ui.html。两者默认关闭，local 和 template 开启。Swagger UI 静态资源随包交付，规范仅包含现有系统接口注解。
- share.scheduling.enabled（SHARE_SCHEDULING_ENABLED）默认开启，测试配置关闭。每个进程串行运行 7 项任务，关闭时同时停用 Beta 启动维护、两类 SSE 心跳和版本统计定时刷写。停止时不再领取任务，关闭订阅，等待在途操作。HTTP、当前维护任务和邮件共用默认 30 秒排空时限。正常 TERM 退出 0，超时报错退出 1。启动维护完成前和停止接收连接后，管理口可能无响应，发布方只接受就绪 200 UP。

### 媒体存储

- SHARE_MEDIA_DIR、SHARE_AVATAR_DIR、SHARE_XINZHI_DIR 和 SHARE_PORTRAIT_DIR 分别映射 /media、/avatar、/xinzhi 和 /portraits。SHARE_PRIVATE_MEDIA_DIR 必须独立于上述所有目录。切换前须挂载原持久卷，默认相对目录随工作目录改变。临时文件和正式文件在同一卷，要求支持硬链接。
- COS 默认关闭。启用时配置 SHARE_COS_ENABLED 及同前缀 REGION、BUCKET、SECRET_ID、SECRET_KEY。ENDPOINT 可省略，PUT_URL_TTL_SECONDS、GET_URL_TTL_SECONDS 默认 600、300。CONTRIBUTION_DIRECT_UPLOAD 默认开启，仅在 COS 启用时有效。具体权限和生命周期见 [私有材料留存与盘点](../backend/private-retention.md)。普通上传不写 COS。支持诊断直传和授权下载。共建支持本地私图和 COS 直传，沿用图片不会延长原图保留期。过期共建直传首次 60 秒后清理，后续固定延迟一小时，仅 COS 启用时执行。

## 各模块的对外行为

公开读取按媒体类型协商响应，普通 OPTIONS 返回允许的方法，预检和未授权响应不附加路由的 Allow。分享使用 private, no-store。静态错误按资源目录内的相对路径提示，账房保留同序条目的查询顺序。双斜杠路径返回 400，直接 GET /error 返回 500。库存和密探目录的 HEAD 与 GET 同样公开，关卡目录的重复布尔参数取首值。管理探针支持 Actuator JSON 与普通 JSON，启用探针时根健康响应列出 liveness 和 readiness 两组。

### 身份与版本

- POST /user/login 接收 email、password，仅匿名可用。POST /user/refresh 和 /user/logout 接收 refresh_token。主库读 maa_user，Hub 库写 login_session 并按需建 expires TTL 索引，Redis 执行固定窗口限流。路由用 Authenticated 或 `Option<Authenticated>` 读取已经验证的主体。GET 请求的 Beta 检查复用该请求已核验的账号状态。非 GET、外部令牌和 SSE 后续复查仍重新查询账号。高风险操作须额外调用 fresh_user。
- server/build.rs 只读取本地 Git 的分支、提交和时间。GET /version 仅在 X-Release-Metadata 匹配 YUANHUB_RELEASE_METADATA_TOKEN 时输出构建信息。GET /version/clients 还要求登录并通过账号选择检查。

### 账号注销与恢复

- 仅 Rust 提供[注销接口](../frontend/docs/api-contract.md#24-自助注销-yuanhub-账号)。先让全部流量切到支持注销的 Rust 实例，再开放前端入口。旧 Rust 与 Kotlin 不识别冷静期，存在待处理账号时不能回切或混用。回退应用前保留支持注销的鉴权与清理服务，避免旧版本重新开放访问。
- 身份库 `maa_user.closure` 缺失表示正常。自动建索引时创建稀疏索引 `closure_state`（`closure.state` 升序）。申请会使旧会话失效。业务库必须支持事务，启动时始终创建 `account_closure_guards.expiresAt` 的 TTL 索引（`closure_guard_expiry`），让管理授权与注销申请使用同一个已存在的集合互斥。授权记录的互斥键一天后过期。撤销注销前重查并永久撤销全部连接与分享。注销邮件使用 SMTP 或[腾讯 SES 模板](#腾讯-ses-注销邮件)。申请和完成通知失败不回滚状态。
- 调度开启时每 60 秒补做凭据撤销并认领到期账号。`share.account-closure.paused`（`SHARE_ACCOUNT_CLOSURE_PAUSED`）默认 `false`。设为 `true` 时仍补做凭据撤销，暂停认领和删除。关闭调度时两项都停止，注销截止时间始终生效。恢复调度及存储访问后自动续跑，认领租约为 5 分钟。失败按用户 ID 和步骤排查，不手动清除状态或提前释放邮箱。
- `SHARE_MEDIA_CLEANUP_PAUSED` 只暂停诊断和共建上传的定时清理。注销仍会按归属清理申请人本人的诊断附件和投稿原图。[迁移期间](../backend/private-retention.md#迁移时暂停自动清理)须将两个开关都设为 `true`。
- 按档案级联删除，归还内测名额，清理偏好、凭据、诊断和未绑定上传。共建只保留采纳事实。私密反馈及其附件沿用结单后一年留存和独立清理流程，管理审计、协议选择事件及退役分享摘要保留。旧版仅有摘要的上传回执不按猜测关联。Redis 验证码与限流键自然过期。
- 业务库 `account_closures` 在删除身份行前写入，只有旧用户主键 `_id`、`requestedAt`、`completedAt`。备份恢复前保全最新记录，在隔离环境按原主键核对两库和媒体，重放相同申请并核实清理结果后再恢复访问。若备份早于申请或只恢复了部分数据，先隔离并人工核对原主键及申请时间，普通调度不会自动识别丢失的申请。禁止按邮箱、昵称或同名档案匹配。

### 注册与文档确认

- 文档元数据 JSON 与账号选择签名使用 Jackson 字节写出规则，补充平面字符编码为大写 UTF-16 代理对转义。文档正文的 SHA-256 仍按未转义的 UTF-8 计算。注册条件不满足时也返回 `Cache-Control: private, no-store`。
- 启用后，先通过 /user/registration/start 和 /display 获取回执，发送验证码和提交注册时携带 confirmation。注册与选择写入要求主库支持事务。默认建立 maa_user 的用户名索引和邮箱唯一索引，关闭自动建索引时仍要求已有完整邮箱唯一索引。/user/info 和 /user/search 受 crossUserVisibility 限制。
- 启用文档后，注册流程与展示凭据仍有效时，同请求重放核对流程上的 `submission` 签名、注册事件、账号和密码。已提交的旧流程缺少签名时不再创建用户，可通过 /user/registration/result 核对结果。选择同号同文冲突后回查所属事件与请求摘要。两者均不会再次消费验证码或重做已提交的写入。

### 管理权限与内测

- GET /v1/admin/access/me 查询本人权限。管理接口复用 application::admin::Authorization 的 require_permission。角色替换和审计共用 Hub 事务。share.perf.permission-cache-ttl-seconds 默认 60，share.perf.beta-cache-ttl-seconds 默认 30，非正值禁用相应缓存。
- GET /v1/beta/status 公开，GET /v1/beta/me 需登录。报名与候补属于当前活动。YUANHUB_BETA_CAMPAIGN_ID 默认 yuanhub-beta-202609，YUANHUB_BETA_CAPACITY_HARD_LIMIT 默认 100000。YUANHUB_BETA_LOCAL_TEST 默认关闭，启用时活动标识必须以 yuanhub-beta-local 开头。
- 授予资格与创建通知共用 Hub 事务，成功提交后才给接收人推送通知 ID。本地重置在重置事务中清理对应活动的资格通知。事务失败不撤销先前已提交的报名或配置。调度开启时在就绪前初始化本地活动并立即维护，之后每次完成 30 秒后再维护。
- 自动建索引开启时，启动即建立报名、队列和快照索引，失败则拒绝启动。关闭时仍在首次事务前核验两项唯一约束。帖子、公告和媒体的普通单字段索引按 Kotlin 的字段路径命名，不自动删除或重命名旧索引。

### 站内通知

- 登录后使用 GET /v1/notifications 分页，参数为 page、pageSize、unreadOnly、side（manage 或 personal）。GET /v1/notifications/unread-count 查询未读数。PATCH /v1/notifications/{id}/read 和 PATCH /v1/notifications/read-all 标记已读。仅处理最近 180 天内的本人可见通知。反馈卡按管理侧板块权限或个人侧提交人身份投影。失权时隐藏正文、摘要和动态，保留收件人计数与已读操作。
- GET /v1/notifications/events 用登录请求头订阅本人事件。每 15 秒心跳，300 秒轮换。每用户最多 8 条、进程最多 4096 条连接，超限返回 HTTP 429。每用户缓存最近 64 个事件供现有连接消费。连接落后超过缓冲上限时关闭。事件只在本进程发送，重连通过列表补齐。

### 子账号与分享

- /v1/accounts 使用登录主体和 Beta 权限。支持列表、创建、改名、面板和记账偏好、今日统计。切换游戏先 POST game-check，再携带返回的版本作为 If-Match 请求 PATCH game。有分享时先撤销，再重新预判。DELETE /v1/accounts/{accountId} 在同一 Hub 事务清档、撤销该档案的普通连接并退休旧分享码，提交成功后发布 account_deleted。用户级匹配连接保留。
- GET /v1/accounts/{accountId}/events 只订阅本人当前档案，每 15 秒心跳，无历史重放。保留 Beta 的 `Cache-Control: no-store` 和流的 `Cache-Control: no-cache, no-transform`，同时发送 `X-Accel-Buffering: no`。每人每档案 8 条连接，账号流进程总计 4096 条，每个档案缓冲 64 帧，超限返回 429，落后时断开。
- /v1/accounts/share/v2 使用 account_id 和带双引号的 If-Match。/user/share-revocation 下的 verify、prepare、confirm、receipt 可在选择受限或 Beta 关闭时凭当前会话撤销。并发确认只等待已领取的撤销结果，仍在处理时通过 receipt 核对。密探公开视图、标签和星石公开视图已接。签名绑定 share.info.public-base-url、share.info.domain、签名配置和功能版本，整体替换前须与原站核对。
- prod、受控实例或存在 YUANHUB_JAR 或 YUANHUB_BINARY 时，复用工作目录 shared/state 下的 share-content-epoch、share-content.sha256 和 share-content.lock。共享锁采用 POSIX 记录锁。状态失效、封锁或模式不符时禁止扩权。启动时建同游戏名称唯一索引，保留旧索引待单独核验。首次保存重验记录时建过期和会话绑定索引。

### 站内反馈

- 登录后用 GET /v1/reports/access 读取可选板块。POST /v1/reports 提交，GET 同路径查询本人列表，GET /v1/reports/{id} 查看对话。追加消息用 POST /{id}/messages，改状态用 PATCH /{id}/status，均以 /v1/reports 为前缀。双重身份须传 actor_mode。
- 附件先用 feedback=true 上传，再按顺序把 media_ids 随工单或消息提交。下载仅走 GET /v1/reports/{id}/attachments/{mediaId}，私有卷不对外映射。
- GET /v1/admin/feedback/queue 查询处理队列，GET /v1/admin/feedback/{id} 打开管理详情并推进团队已读。仅超级管理员能看到提交人邮箱。玩家视图隐藏搁置，关闭仍用 DISMISSED。分类和授权入口分别为 /v1/admin/feedback-categories 与 /v1/admin/feedback-access。
- 工单、附件绑定、工作流和通知共用 Hub 事务，提交成功后投递通知 ID。开放反馈共用工单权限和附件校验。

### 集成与诊断

- 登录后通过 /user/integration-tokens 管理本人的集成令牌，GET /scopes 查看可选权限。明文只在签发时返回。externalAnalysis 关闭时仍可查看和撤销。令牌仅代表签发人，使用时重新核验当前权限。
- /open-api/feedback 使用集成 Bearer 凭证。队列、详情、事件、附件和最新审阅需 feedback:read，写入审阅需 feedback:analysis:write 和 ticket_updated_at。自动化读取不推进团队已读。
- POST /open-api/maayuan/diagnostics 使用已绑定子账号的 OpenAPI 连接码。要求 thirdPartyConnections、diagnosticsIntake、内测资格和账号选择。旧入口收 multipart，直传先发 /intents，再按签名头 PUT，最后向 /{eventId}/complete 发空 JSON 对象。直传未启用返回 HTTP 409 和 direct_upload_unavailable。配额按 UTC 切日。诊断三条上传路径的方法错误沿用全局 HTTP 200、业务 405。
- 网站 [奖励截图诊断](../frontend/docs/api-contract.md#奖励截图诊断) 通过 POST /v1/inventory/reward-screenshots/diagnostics 收取登录用户本人子账号的清单和单张 JPEG。要求 thirdPartyConnections 和 diagnosticsIntake 均开启，无需绑定连接码。管理端 GET /v1/admin/maayuan-diagnostics/events 按 feature 和游标增量读取。问题列表默认只含 MaaYuan，指定 reward_screenshot 单独查看网站截图。GET /open-api/maayuan-diagnostics/events 支持相同的分页参数。集成令牌读取奖励截图要求 MAAYUAN、diagnostics:read 且签发人当前为超级管理员。每次读取实时复核，权限查询失败拒绝访问。奖励截图不接受集成令牌写分析。
- 诊断新回执的 `requestHash` 按用户、档案、上传方式、原文及各文件独立加长度后计算 SHA-256。同一事件同文重放返回 duplicate，异文或摘要类型异常返回 409。旧回执缺少该字段时只按事件号返回 duplicate，不补写摘要。重试须保留清单原文字节和文件顺序。
- /open-api/maayuan-diagnostics 要求集成令牌显式包含 MAAYUAN 与对应诊断权限。原清单和写分析另核板块处理权。/v1/admin/maayuan-diagnostics 要求登录及板块处理权，日志仅此处可读。证据文件保留 30 天，清单和事件 90 天。
- /v1/operator/panel-contribution/submissions/{id}/images/{index} 及其 /url 只允许投稿人或有共建管理权限者读取，同时校验原投稿保留期。

### 偏好、更新日志和示例帖子

- 登录后按 desktop 或 mobile 读取、保存 /v1/nav/preferences/{mode} 和 /v1/today/preferences/{mode}。PUT 上限 4 KiB，首次 expected_version 为 0，冲突时重新读取。
- GET /v1/changelog 默认读取第一页 10 条。管理接口 /v1/admin/changelog 分开校验编辑和审核权限。正文按 media_id 核验公开图片，保留草稿或已发布版本已有的引用。审批发布使用送审快照。
- POST /v1/release/changelog-draft 只建草稿。X-Release-Changelog 单独匹配环境变量 YUANHUB_CHANGELOG_DRAFT_TOKEN，留空返回 404。按版本幂等，不接入发布脚本。
- /hub/post 依赖 samplePosts 和 crossUserVisibility。GET 公开，POST 需要登录。作者只返回用户标识及用户名。

### 媒体与帮助中心

- 登录后向 POST /v1/media/upload 提交 multipart 的 file，业务上限由 share.media.max-size 控制。普通上传受 publicMediaUpload 开关限制，更新日志编辑者可用。feedback=true 强制私有，purpose=help 优先，需帮助编辑权，只收图片，articleId 可省略。仅公开图片返回完整 URL。
- GET /v1/help/articles、/v1/help/articles/{id}、/v1/help/pages/{pageKey} 和 /v1/help/search?q= 仅返回未删除的公开版本。/v1/admin/help 下文章、历史、分类和选项都要求 help_center:write。修改文章传 expected_version，历史恢复只更新草稿。发布前检查 Markdown 图片网址、代码块和原始 HTML。
- [SHARE_MEDIA_CLEANUP_PAUSED](../backend/private-retention.md#迁移时暂停自动清理) 默认 `false`，设为 `true` 可单独暂停诊断及共建上传的定时清理。诊断清理首次延迟 60 秒，后续固定延迟一小时，包含过期媒体、旧事件、旧诊断工单和本地孤儿文件。feedback_retention 是独立离线程序，仅在整体切换后单独使用。默认或 inspect 输出计数，apply 只处理指定动作和单个对象。必须显式指定 RETENTION_HUB_MONGO_URI、RETENTION_EXPECTED_DATABASE 和两个媒体绝对目录。写入额外核对 RETENTION_OBJECT_ID 及 RETENTION_CONFIRM 与库、动作和对象的一致性。HTTP 服务不执行该程序。

### 关卡、账房与兑换码

- GET /v1/level/catalog 支持 game、cat_one、cat_two、q、include_archived 和 open_only。列表成功时返回弱 ETag，详情用 /{levelKey}。管理入口为 /v1/admin/level-catalog。
- GET /hub/ledger/catalog 公开。登录后使用 /hub/ledger/plan 和 /hub/ledger/purchases。已购量按子账号、游戏、礼包和限购批次同步，空批次仅记录，已核实批次由页面计算剩余额度。管理入口为 /v1/admin/ledger。
- GET /v1/redeem-codes 要求 game，可选 event_id。登录后传本人 account_id 可查已兑换状态。PUT 或 DELETE /v1/redeem-codes/{id}/redemption 使用 account_id 标记或取消。并发标记冲突后只回查本人档案、当前可用兑换码和已提交标记。管理入口为 /v1/admin/redeem-codes。
- 服务启动从同树编译资源补缺账房目录及计数器。目录缓存使用 share.perf.catalog-cache-ttl-seconds，方案上限使用 share.ledger.max-plans-per-user。

### 活动日历、成就和羁绊

- 登录后通过 /v1/activity-calendar 查询活动。subscriptions、private-items 按本人 account_id 区分游戏账号。奖励编辑、日历维护和建议审核分别检查权限。日历管理入口为 /v1/admin/activity-calendar。
- /v1/achievements 和 /v1/bonds 提供目录、档案、单条修改、批量修改、导出及导入。导入先请求 import/preview，确认时向 import/confirm 提交相同文件、策略、版本和预览令牌。每类档案每个账号只保留最近一次预览，10 分钟后失效，切换游戏会清除。预览仅存当前进程。
- 管理目录入口为 /v1/admin/achievement-catalogs 和 /v1/admin/bonds/catalog。旧成就资料存在兼容问题时可用 scope=legacy 导出，先处理旧资料再改目录。羁绊没有补报入口。
- 开放日历按 calendar:read 和绑定账号读取。

### 据点、年度回顾和本地示例

- 本人可通过 GET、PUT /v1/stronghold?account_id=… 读取和按修订号替换据点记录。提交后发送 stronghold 事件。
- GET /v1/year-review?account_id=…&year=… 需使用站内 JWT 并通过内测检查，仅查询本人账号。每年上海时间 12 月 24 日至 31 日（含首尾），所有已登录玩家可查询当年回顾。平台管理员和超级管理员全年可查询任何已开始的年份。按上海自然年统计，支持旅程、记录志、密探、白金币、库存余额、心纸、出金和抽数。心纸只展示收进量大于零的绝密密探（含 SP）前三名，按数量降序、密探 ID 升序排列。每位密探单独回放当年流水，首次明确列出的盘点只建立余额，收进量为登记奖励与后续盘点超出预期余额的部分之和。消耗、撤销返还和重置只影响余额。常驻池按批次创建日或单条获得日归年，单条未填日期按创建日归年。限时池按开池日归年。常驻池垫抽仅计入当年抽数，账号初始抽数不计。平均出金抽数（`pulls.average_gold_pulls`）只取回顾范围内抽数为正的五星事件，保留两位小数，没有样本时为 `null`。
- 记录志按操作计数。同一账号同一集合中，密探 V3 扫描相邻回执间隔不超过 30 分钟、密探手动校正、密探快照或库存记录相邻间隔不超过 10 秒时合并，跨日归入开始日，年初重新计数。已拥有、已觉醒和五星以上（阶段 25）的人数仅统计当前游戏图鉴内的密探，拥有和觉醒列表按品质降序、ID 升序展示。
- 年度回顾白金币收进（`reward_acquired`）含奖励、茱萸兑换和盘点增加，消耗（`recorded_spent`）含养成、星石、兑换、使用和盘点减少。只回放当年流水，首次列出白金币的盘点建立余额，同刻先算流水，再将盘点与推算余额的差额计入盘点所在月。收支统计忽略未列出白金币的盘点，明确列为零的盘点仍参与计算。推算余额为负或已撤销升级缺少到期返还流水时，下次盘点只重建余额。已撤销升级和重置仅影响余额。盘点增减分别汇总到 `adjusted_in` 和 `adjusted_out`，盘点减少大于零时列在 `spent_parts` 末项 `unspecified`。库存余额以截止日前最后一次列出白金币的盘点为准，加上此后至截止日的流水净额，盘点可早于当年。`inventory.snapshot_date` 表示该盘点或后续白金币流水的最近日期。没有有效盘点或推算余额为负时，`inventory.data` 为 `null`。
- 仅 local 且非 prod 注册匿名 GET、POST /demo 和 GET /demo/{id}，读写 MaaBackend.demo。示例创建和据点提交的 JSON 上限为 1 MiB。

### 招募档案

站内命令和导入确认按用户、账号和请求号查回执。同号同文返回原回执，异文 409。遇到写入或修订冲突，在失败事务外重新核对账号并查回执。底层事务竞争时，首次未命中再分别等 10、30、60 毫秒后重查，每次复核归属及摘要，不自动重做写入。没有回执时保留冲突，客户端应先核对结果，避免换号重复追加。

- GET /v1/recruitment/catalog?game=… 公开，支持弱 ETag。个人路径需要登录和内测资格。GET /v1/recruitment/{archive,events,batches,export} 传 account_id。翻页须保持筛选、顺序和档案版本一致。
- POST /v1/recruitment/commands 传 account_id、expected_revision、request_id、operation 和 data。提交结果不明时保持原请求重试。已启用且可见的卡池可以提前记录。目录和旧授权分别由 /v1/admin/recruitment-catalog 与 /v1/admin/recruitment-access 管理。
- POST /v1/recruitment/import/preview 和 /commit 支持完整备份与普通记录。预览只在当前进程保留 600 秒，最多 4096 份。确认时带回相同账号、文件、选项、预览令牌、文件摘要、目标版本和新的请求 ID。提交结果不明时原样重试。导出包含已删除记录，事件与批次各最多 20000 条，完整备份最多 5 MiB。导入请求体最多 16 MiB，普通记录展开的卡池快照累计最多 10 MiB。
- GET /v1/recruitment/sync/batches 传 account_id、limit（默认 20，范围 1–50）。POST /v1/recruitment/sync/undo/preview 和 /commit 在 7 天内撤销符合条件的上传批次。撤销请求体最多 4096 字节，两个接口各限每人每分钟 30 次。
- share.openapi.yuanassist-recruitment-sync-actions 默认 edit,delete,restore,progress,batch,order,conflict，设为 none 时使用旧版受限计划。同步预览、候选结果和回执沿用原有集合。站内撤销与开放同步共用批次和回执。

### 站内库存

`GET /v1/inventory/item-summary` 的 `key_resources` 返回已记录的白金币、符传、天机符传与茱萸数量。仅渠道含「派遣」的奖励流水可选填 `stamina_cost` 和对应的合计时长 `dispatch_hours`（每小时 9 至 10 点），未填的字段在列表和导出中省略。详见[库存交换协议](../frontend/docs/exchange-specs/inventory-v2.md)。

自动建索引开启时，`inventory_deleted_records` 同时建立外层记录号唯一索引和内嵌 `record.*` 索引。切换前需核对历史备份的内嵌归属和记录号唯一性，旧数据若有冲突会导致建索引失败。

- /v1/inventory 提供当前库存、流水、收藏、心纸修正、资源记账、奖励补记、时段统计和 V2 交换。普通查询直接读当前库存。导入按登录用户、子账号和记录号去重，导出默认生成绝对快照，include=current,rewards 追加历史奖励。
- 本人 JWT 可用 `PATCH /v1/inventory/records/{recordId}/entries?account_id=...` 一次修改已有获得记录的数量并重放库存。邮件领取记录不能单独修改。详见[修改获得数量](../frontend/docs/developers/api-inventory.md#修改获得数量本人-jwt)。
- 公开目录和版本图标使用 /v1/inventory/catalog。管理端 /v1/admin/item-catalog 需要 operator_catalog:write。编译引用同一工作树的 inventory/items.json，首次使用补缺失道具及未维护的图标链接。密探目录与公开图鉴共用首次播种、回填和缓存，预览与资源只读查询不播种。
- 库存 JSON 上限 32 MiB。密探升级、重置和星石完成复用库存版本。开放库存导入由服务端写入连接来源。

### 游戏邮箱

- 站内 /v1/inventory/mailbox-reserve 要求本人登录、Beta 权限与 account_id。GET 当前储备、GET /history、GET /daily-status 均只读，POST /sync 显式补算后重读。业务日按上海时间 05:00 切换，无独立定时器。
- PUT 按 expected_version 覆盖储备。自动累计配置省略保留、null 关闭，手动包含当日邮件时用 manual_today_included 指明 coins 或 tickets。保存和补算不增加库存。
- POST /claim 接受 expected_version、operation_id 和可选 selection。并发冲突后按归属和选择摘要核对流水与领取历史，命中返回当前储备。超时按原文重试，已删除的领取流水须显式恢复。批量领取和标准月卡导入均在各自的 Hub 事务中同步处理邮件、历史和库存。

### 管理端成长反推

四个 POST 均在 `/v1/admin/operator-growth/`，仅激活的超级管理员可用。按用户及接口每分钟限 `context` 20、`resolve` 40、`preview` 60、`export` 3 次。前三者审计只记操作名。导出还需用户 ID 在 `share.growth.export-users`（`SHARE_GROWTH_EXPORT_USERS`，逗号分隔，默认空）中，服务端重新匹配并核对图鉴后才返回单个 camelCase 规则，成功时审计记录图鉴 ID。禁止缓存，禁止把模型、请求样本和导出内容写入日志或交付物。

沿用 `share.mongo.hub-uri` 指定的私有 Hub。维护者独立安装版本，服务端每次读取 `operator_growth_model_states` 中的 `active`，按 version 读取 `operator_growth_models`，核对 payload 原文 SHA-256 后在进程内缓存一个版本。没有文件回退、安装或切换接口。模型缺失或摘要无效返回 503，旧会话返回 409，须重新获取 context。请求使用 snake_case，最多 110 条不同等级及突破阶段组合，业务输入无效返回 422。

### 图鉴图片

- 编译时引用同树的 `backend/src/main/resources/catalog-image-links.json`。`share.catalog.image-hosts`（`SHARE_CATALOG_IMAGE_HOSTS`）为逗号分隔主机名，默认 `patchwiki.biligame.com`。只允许 HTTPS、无用户信息且主机精确匹配的链接。管理端可用 `GET /v1/admin/item-catalog/image-hosts` 读取，须有 `operator_catalog:write`。
- 道具管理 multipart 的 item JSON 和响应使用 `icon_link`。密探管理 JSON 和响应使用 `xinzhiLink`、`portraitLink`、`portraitCrop`、`avatarLink`、`avatarCrop`。普通编辑省略或传 null 保留旧值，空白链接表示清除且不自动补回。已上传图片独立保留。公开目录按当前主机配置过滤直链。
- 两种裁切均使用有限的 x、y 和正的 w、h，可越界。立绘 feather 默认 0.18，范围 0–0.5。left、right 和 clipTop、clipBottom 各对均非负且和小于 1。头像 mask 支持 228x366（默认）或 192x192，custom 默认 false。非法输入返回 422，道具为 invalid_item_catalog_entry，密探为 invalid_image_link 或 invalid_image_crop。

### 密探目录和基础档案

同一进程内，密探 V2 按用户串行导入整批，V3–V5 和开放扫描按目标账号与记录号排队。同号同文按已有记录返回，V2 计入 duplicates，扫描按条返回 unchanged 或 review。异文沿用 V2 的 409 和扫描的 rejected。升级、重置、星石完成与同步也按各自操作标识排队。进程间仍依靠 Mongo 的事务、唯一约束和持久化回执。

- GET /v1/operator/catalog 公开读取图鉴，支持弱 ETag。首次使用时引用同一工作树的 operator/operators.json，空库播种，旧库仅补缺失的形态、奇闻资料、默认直链与裁切和本地图片关联。管理端 /v1/admin/operator-catalog 需要 operator_catalog:write。头像、心纸和立绘沿用 share.avatar.dir、share.xinzhi.dir、share.portrait.dir。立绘预览依赖 share.portrait.normalizer-dir 下的现有运行环境和处理程序。
- /v1/operator 下 current、annotations、organization、relationships 和 {operatorId}/milestones 读取或修改本人档案。个人接口使用登录态、Beta 和 account_id，关系规则目录使用 game，关系功能另查权限。当前校正需要 game、expected_revision 和 reason。combat_stats 支持部分更新、清空和观测签名，成长、奇闻或星石变化会使旧观测失效。
- POST /v1/operator/import 支持 V2 整批提交和 V3–V5 逐记录提交。V2 并发冲突后只回查，整批归属与记录正文匹配才返回重复成功。POST /v1/operator/import/preview 仅支持 V3–V5，只读已持久化目录，单次最多 4096 项，含完整标注快照生成的重置项。JSON 正文上限 32 MiB。带 document 的请求需提供 account_mapping，目标账号必须属于本人。
- GET /v1/operator/scan-reviews 按 account_id 列待复核项，DELETE 同路径另传 record_id 和 operator_id。GET /v1/operator/records 分页查看 V2 记录，DELETE /v1/operator/records/{recordId} 按接收顺序重放该游戏的剩余记录与校正。GET /v1/operator/export 传 account_id 或 scope=all，直接返回交换文档。默认 V2，保留独立化极和等级突破请选 version=5。
- GET /v1/operator/growth-targets 和 /heart-targets 按 account_id 读取本人养成目标和心纸目标。各自追加 /{operatorId} 后可 PUT 或 DELETE，写入带 expected_revision，删除通过查询参数传版本。养成目标支持部分修改和 targets=null 整组清除。心纸目标单独保存化极阶段及觉醒。
- GET、PUT /v1/operator/heart-pickups 返回各稀有度密探盘点后的库存余额和按业务日汇总的获得。普通金卡的目标差额和预计日计入这些获得，捡到的片数和速度仍截至盘点日。`items` 中的 `unowned` 标明还没抽到的密探，保留 `issue="operator"`。手动局部盘点只更新列出的密探，不把其他人标为漏扫。字段见[接口契约](../frontend/docs/api-contract.md)。
- /v1/operator/upgrades 与 /v1/operator/resets 都先 POST /preview，再 POST /execute，执行时带 Idempotency-Key 和原 preview_token。两类预览各最多 4096 条，分别有效 60 秒和 300 秒，进程重启后失效。升级由服务端计算道具和心纸，五铢钱只展示，SP 化极返回 422。重置须核对游戏内返还并传 confirmed_game_preview=true。
- 两类操作均可 POST /{id}/undo-preview 后 POST /{id}/undo。升级撤销传 account_id，重置撤销还需 game 和撤销预览返回的 preview_token。GET /v1/operator/resets 以 account_id、game、operator_id 和可选 cursor 查历史。库存和成长同事务写入。响应丢失时保留原请求与操作编号重试。
- 导入和删除重放会在原事务内清理失效的星石穿戴。升级、重置及撤销需要联写时也使用原事务。失败回滚当次事务，V3–V5 先前已提交的记录保留。开放扫描写入复核队列，提交后按条发布 operator_scan_import。

### 星石

- 登录后用 account_id 访问 /v1/star-state/current、/rebuild、/recovery-points 和 /v1/star-loadout/current。保存带代次和版本。/v1/star-loadout-presets/current 只按登录用户区分。恢复前保留安全副本，待继承的计划要先确认或放弃。
- 本地识别文件先 POST /v1/star/inventory-sync/preview，再带预览版本 POST /v1/star/inventory-sync。自动同步使用 /open-api/star/inventory-sync，范围扫描追加 /scoped。完整与范围扫描都替换整个背包。按批次查询回执，重试保留原批次和内容。/open-api/star/inventory 的读取与逐颗修改各自校验连接授权。
- GET /v1/star-state/completion-context 返回星石、瓶子余额和库存版本。POST /v1/star-state/completions 使用正文里的 account_id、三项版本及 operation_id。并发写冲突时有限等待并核对本人档案的同文回执。提交结果未知时以原请求重试或 GET /v1/star-state/completions/{operationId} 查回执。
- POST /v1/star/share/view 仅传 code。只公开授权游戏的脱敏背包，不返回实例编号、计划和穿戴。分享请求上限 2048 字节，其他星石 JSON 上限 32 MiB。
- 自动建索引开启时创建星石索引。非 test 启动时检查 star_completion，仅移除名称、唯一性及有序字段均符合历史误建定义的嵌套索引。

### 密探面板、共建和分享

- POST /v1/operator/panel/{preview,current,garrison-options} 使用所属游戏的站务整理的成长数据。支持空槽和全橙星石。缺规则、资料不完整或穿戴代次失配时查看 status、reason、missing_fields。镇守按目标返回候选，保留前端的角色去重和条件匹配。
- /v1/operator/panel-contribution 支持征集窗口、投稿、撤回、复用截图及站务审核。管理操作需 panel_contribution:manage。审核参考值不使用估算结果。
- /v1/operator/share 旧接口只读、复用或关闭。启用和换码走账号分享设置。推荐 POST /v1/operator/share/view，正文仅含 code。匿名查看不提供自动计算值，标签须由本人预览确认。

### 密探训练计划与执行

站内路径以 /v1/operator 为前缀，使用 JWT 和 Beta 校验，响应禁止缓存。除常用支出模板和待核对账号列表外，都要传 account_id。

- GET/PUT /training-workspace 和 /training-plans/{planId}/stamina-schedule 分别管理清单和体力日程，保存时传 expected_revision。开始、暂停和恢复使用 POST /training-plans/{planId}/lifecycle，移除或同时毕业使用 POST /training-plans/{planId}/members/{operatorId}/remove。POST /training-workspace/import-local 以 migration_id 去重，重试要保留原正文。
- GET/PUT /reserve-workspace 保存储备方案，切换游戏后旧方案只读。GET/PUT /custom-spend-templates 管理同一登录用户的共享模板，删除子账号不清理模板。
- GET/PUT /training-plans/{planId}/daily-tasks 传 date，分别查看、采用当日日程。PUT 同路径下的 /reserve 替换补足任务，PUT /{entryId} 记录完成情况。写入限当前清单和北京时间 05:00 切分的当天。遇到版本冲突先重新读取。
- /training-run 另需 operator_training_run:use。GET 查看，PUT 按储备方案版本新建或替换，DELETE 停止。新建还要开启 taskExecution 并通过工具用途检查。GET /training-run/review-accounts 列出待核对账号。批次状态为 uncertain 或领取满 30 分钟后，可 POST /training-run/batches/{execution_id}/resolve 提交 actual_runs。人工结算后剩余任务停止，奖励须另行导入。

### OpenAPI 连接和工具

- 新建 YuanAssist 预设连接时，确认权限须包含 `star:sync:write`（30003）。仅当旧连接明确标记为 `YUANASSIST`、基础权限齐全、缺少 `presetRevision` 且原授权上限含 `star:inventory:write`（30005）时，鉴权和列表才自动补入 30003。新建预设和保存权限都会写入 `presetRevision`，取消整包同步后不会自动恢复。
- `GET /user/open-api/permissions` 公开。登录后使用 `POST /user/open-api/token` 和 `GET /user/open-api/tokens`，每子账号最多五条。修改权限或撤销必须带列表中的完整 If-Match 版本。secret 和 first-sync 仅限本人，后者仅认绑定来源的已生效库存流水。
- `share.openapi.yuanassist-recruitment-paused` 默认 true，`share.openapi.yuanassist-recruitment-sync-write` 默认 false。旧同步仅延续已有配对，写入另核同配对历史回执。V2 单向上传仅有库存和密探两个入口，要求显式开启 dataSync、对应写权限及 Idempotency-Key。失败占位保留。同键同文遇到占位时有限等待并复核当前授权，确认成功后返回空 204，仍未接受返回 422。同键异文返回 409。
- 匹配连接在 `/user/operator-match/connections` 单独管理，停用时同时清除本人的历史重复项。成就目录使用独立的 `openapi.catalog-read-key`（环境变量 `YUANHUB_CATALOG_READ_KEY`）。
- `GET /open-api/calendar/broadcast` 用独立的 `openapi.calendar-broadcast-key`（环境变量 `YUANHUB_CALENDAR_BROADCAST_KEY`）提供双服活动摘要，留空时停用。密钥与玩家连接码、成就目录凭据分开配置。见 [AstrBot 活动播报接入与恢复](../tools/astrbot_plugin_yuanhub_calendar/README.md)。

### 战斗草稿与练度方案

`/v1/battle-drafts` 和 `/v1/battle-presets` 均需登录、内测准入和 `account_id`。GET 列表、POST 创建、PUT 或 DELETE `/{id}`，草稿另有 GET `/{id}`。每个游戏账号最多 100 份草稿和 50 个方案。更新传上次读取的 `revision`，版本冲突后重新读取。同一游戏下方案名称不可重复。

Rust 限制原始请求为 2 MiB，草稿的 `draft` 和方案整份 JSON 压紧后各限 1 MiB。槽位及重名保护依赖 Hub 库唯一索引，关闭自动建索引时须事先核实索引。

### 入战面板

`share.battle-panel.enabled`（`SHARE_BATTLE_PANEL_ENABLED`）为 true 时注册 `/v1/operator/panel/battle` 下的 7 个方法。默认关闭，local 默认开启。均需登录、账号选择检查和内测准入。保留 `share.battle-panel.rules`、`share.battle-panel.engine` 及对应的 `SHARE_BATTLE_PANEL_RULES`、`SHARE_BATTLE_PANEL_ENGINE`。启动只记录开关和规则是否为普通文件，不记录路径。引擎未内置，忽略 engine 路径。

- `GET /catalog` 与合法的 `POST /preview` 返回 503、`battle_rules_unavailable`。预览使用 application/json，成员结构错误先返回 422、`invalid_battle_panel`。每用户每分钟分别限 60、120 次。
- `/drafts` 支持 GET、POST，`/drafts/{id}` 支持 GET、PUT、DELETE。必传 `account_id`，保存带 `revision`。草稿独立于计算，按代号鸢面板格式校验，每账号独立 100 份。首次创建前在 Hub 的 `battle_panel_drafts` 建唯一索引 `battle_panel_draft_slot`，需具备建索引权限。预览和草稿请求原文限 2 MiB，草稿内层限 1 MiB。

## 部署与排查

1. 首次切换用[手动打包工作流](../.github/workflows/backend-rs-cutover.yml)从同一提交生成 Rust 离线包和备用 Kotlin JAR。按[构建清单](deploy/build-manifest.md)核对版本、平台与摘要。日常发布由[集中检查](../.github/workflows/release-check.yml)生成 Rust 单文件交付包。
2. [封存前只读核对](deploy/cutover-checklist.md#2-封存前只读核对)使用与程序共用的[索引清单](server/src/indexes.json)，分别核查目标数据和运行权限。若已[重新审批目标配置](../backend/deploy/offline-migration.md#一次性重新审批目标配置)，使用配套的 `stage-smoke.py` 核对新摘要并保留原始批次证据。
3. [切换清单](deploy/cutover-checklist.md)说明候选暂停自动重启、代理验收、恢复和回退条件。切换前须安装新版候选助手。
4. [故障排查](deploy/troubleshooting.md)说明如何按槽位查日志、定位启动失败、确认排空并处理未知提交。

### 普通面板规则离线维护

仅独立程序读取 PANEL_HUB_MONGO_URI，连接串必须显式指定目标库，无应用配置回退。规则包留在仓库外。与入战面板引擎无关。

1. `panel_rules_maintenance import <private-bundle.json>` 校验 1–10,000,000 字节的文件和已发布目录，建索引后在同一事务内只插入新版本，重复版本失败，成功后不自动激活。
2. `panel_rules_maintenance activate <game> <version>` 重新读取目标库版本，复核游戏和目录能力后更新对应活动指针。失败或提交结果未知时先核对数据库状态。

## 开发者比对工具

### 准备与运行

使用同一提交的两端程序，准备 JDK 21、Python 3.11+、`mongosh`、`redis-cli`、支持事务的独立 MongoDB 副本集和专用 Redis。为工具保留空闲的 DB 11、12。仅使用隔离数据库、专属键前缀与合成账号，禁止连接共享数据库。脚本会启动临时服务、写入夹具并清理测试资源。

```sh
# 从仓库根目录开始
(cd backend && ./gradlew bootJar)
cd backend-rs
cargo build --locked --release -p yuanhub-server
python3 -B parity/run.py public
```

默认选择 `backend/build/libs` 中唯一的 bootJar。可用 `--kotlin-jar "$KOTLIN_JAR"` 指定文件。报告位于 `parity/reports/<runid>.md`。仅剩工具识别的允许差异时仍会列出明细，退出码为 0。未匹配差异、中断或清理失败返回非零。

| 替换 `public` 的套件 | 检查范围 |
| --- | --- |
| `public`、`auth`、`account`、`beta`、`openapi` | 公开读取与缓存、登录、账号归属、内测及工具授权 |
| `content`、`media`、`ledger` | 内容、附件与诊断、公共目录和个人记录 |
| `inventory`、`operator`、`recruitment`、`drafts` | 事务、快照、导入、回执和草稿。招募可加 `--legacy`，草稿可加 `--panel-off` |
| `edges`、`boundaries`、`signatures` | 参数绑定、跨进程重放、事务和签名。签名检查需要 Cargo 离线依赖 |
| `rules`、`mail`、`redis`、`sse` | 规则文件、回环邮件、限流与事件流。规则可加 `--missing`。Redis 需 `htpasswd`，SSE 需足够的文件描述符和临时端口 |
| `proxy` | 使用 Docker 和 Nginx，按 `--proxy-part streams`、`http` 或 `growth` 选择检查范围 |

### 运行时和路由矩阵

以下命令在 `backend-rs/` 执行。专用构建仅供隔离工具使用，不能交付。保存副本后恢复标准程序。

```sh
cargo build --locked --release -p yuanhub-server --features parity-clock
cp target/release/yuanhub-server target/release/parity-runtime
cp target/release/yuanhub-server target/release/parity-matrix
cargo build --locked --release -p yuanhub-server
python3 -B parity/run.py runtime
python3 -B parity/run.py matrix
```

`runtime` 使用加速调度，`matrix` 比较应用路由和索引，可加 `--panel-off` 检查关闭入战面板时的路由。

### 回放、演练与基准

- `parity/realdata.py` 仅操作可销毁的隔离副本。准备两组相同的临时 Hub、Maa 库，名称为 `replay_<12 位小写十六进制>_` 加 `kt_hub`、`kt_maa`、`rs_hub` 或 `rs_maa`，仅使用隔离副本集 `rs0`。确认过期会话清理稳定、Redis DB 12 和 11 为空后，在本目录执行 `python3 -B parity/realdata.py snapshot --prefix <前缀>`。读取回放把 snapshot 换成 `run`，写入与换端回读换成 `write`，两者都追加 `--kotlin-jar <干净 bootJar>`。写入模式会改动存量档案、注入合成会话和诊断权限，并在停服后交换两端程序，保留对应数据库和本地媒体目录。启动维护与合成登录会改动临时库，重跑前使用 `restore` 删除并重建四个工作库。最后使用 `cleanup` 删除四个工作库与四个快照库。
- 切换演练使用 `python3 -B parity/rehearsal.py --kotlin-jar "$KOTLIN_JAR" --rust-commit "$RUST_COMMIT"`。提供标准构建内嵌的完整提交号、`htpasswd` 和空闲槽位端口。服务管理和代理使用替身，实际环境仍需独立核验。
- `python3 -B parity/bench.py --kotlin-jar "$KOTLIN_JAR"` 测量启动、内存、吞吐和延迟。用 `--warmup` 和 `--seconds` 设置预热与采样时长。
- 稳态基准使用 `python3 -B parity/bench_steady.py compare --kotlin-jar "$KOTLIN_JAR"`。短时检查用 `debug`，持续负载用 `soak`。Docker Desktop 可在 `debug` 或 `compare` 中加 `--docker-image "$RUST_IMAGE"`，配合本地 JDK 21 镜像和可访问隔离服务的容器网络。

构建基准镜像时在仓库根目录执行，`TARGET_PLATFORM` 选择 `linux/amd64` 或 `linux/arm64`。

```bash
docker buildx build --load --platform "$TARGET_PLATFORM" --progress=plain \
  --build-arg YH_GIT_ID="$(git rev-parse HEAD)" \
  --build-arg YH_GIT_TIME="$(git show -s --format=%ct HEAD)" \
  --build-arg YH_GIT_BRANCH="$(git symbolic-ref --short -q HEAD || git rev-parse HEAD)" \
  -f backend-rs/deploy/Dockerfile -t "$RUST_IMAGE" .
```

## MaaYuan 成就同步

连接码需单独授予 `achievement:sync:write`。启用同步后，客户端在每个板块扫描结束时调用
`POST /open-api/achievements/sync`。已有连接可在个人中心补齐 MaaYuan 同步权限。
接口由连接码确定账号，校验 `account_id` 和 `game`，只接受该板块匹配成功的 `records`。
任务结束时汇总回执并统一核对。手动停止或页面异常时，当前板块仅保存在本地，先前的提交不受影响。
每条记录包括 `achievement_id`、`status` 和可选的非负整数 `progress`。

- `completed` 表示有绣衣章，可将已放弃等原状态更新为已完成。
- 金框未领取只保存在客户端。收到旧客户端的 `pending` 时不改变状态或进度，计入未变化。
- 普通未完成用 `incomplete`，与已放弃或已完成等明确状态冲突时保留原记录。
- 不接受收藏、备注或完成日期。不会因漏扫而删除记录，也不降低已有进度。
- 回执包含 `account_id`、`updated`、`unchanged` 和以成就编号为键的 `conflicts`。
  冲突值为原状态、`unknown`、`invalid_progress` 或 `progress_regression`。
  已完成、已放弃与扫描未完成冲突时，返回按编号索引的 `review_revisions`。
  用户明确勾选后可单独提交 `incomplete`、原状态 `review_status` 和对应的 `review_revision`，不得附带进度。
  状态或单条版本变化时跳过并返回 `review_changed`。核对成功清除完成日期，保留进度、收藏和备注。
  手动导入备份仍按导入页面选择的策略处理。

公开的 `GET /open-api/achievements/scan-catalog?game=如鸢` 返回已发布的精简成就目录，支持 ETag 和条件读取。
完整目录 `GET /open-api/achievements/catalog` 继续要求独立只读 Key。

发布时先更新实际运行的服务端，再更新权限页面和 MaaYuan 客户端。

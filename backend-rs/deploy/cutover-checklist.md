# Rust 离线蓝绿切换清单

**当前禁止上线。** 2026-12-18 用户已确认 D71–D84。61 个本地提交暂不推送。第 54 轮已追平目录图片改动。第 48 轮已做本机代理比对，第 51 轮已用随机测试库和本机服务桩完成两次切换、一次回退及两个失败分支。实际部署、代理变更及 COS 操作另行授权。

启动、探针或切换失败时先按[日志与排查](troubleshooting.md)定位故障，保持维护并保留现场。

## 搬迁即切换

新机首次启动 Rust 绿槽，Kotlin 蓝槽仅作备用。全程外部维护。停写范围包括外发、自动清理、TTL、任务领取和在途提交。先办完账号独立，按[独立站停写搬迁](../../backend/deploy/offline-migration.md)交接两个独立库和私有附件。以下命令分机、分步执行，任何失败都要保持维护。新机路径尚未实机演练。

### 1. 新机离线安装

1. 按[安装与预检](#安装与预检)准备系统用户、权限和运行环境，设定 `BACKEND_ROOT`、`DEPLOY_USER`、`RUN_USER`、`RUN_GROUP`。另备 Java 21、GNU 工具和同一冻结提交的 Kotlin 部署目录 `KOTLIN_DEPLOY_DIR`。管理员预建空的部署根，导出上述变量，执行 `./bootstrap-blue-green.sh new-site`。只安装两套模板、守卫和目录，不启用服务或更改 sudo 权限。预先保护部署根，禁止运行用户写槽位或历史。新机 Kotlin 模板额外检查选中标记和封存的备用包。
2. 部署账号按[构建清单](build-manifest.md)准备 Rust 交付物和离线图像环境。另在 `releases/$RELEASE_VERSION/` 放同提交的 `app.jar`、`deploy-meta.json` 和带匹配环境的 `portrait-normalizer/`。元数据沿用 Kotlin 的 version、commit、jarSha256。独立取得并导出 `KOTLIN_JAR_SHA256`，两端版本、产品版本、完整提交一致。不要在新机启动 Kotlin 采集版本。
3. 本路径约定搬迁计划的目标 profile 为已审核的环境文件。把完全相同的字节放入 `shared/backend.env`，从独立审批记录导出 `TARGET_PROFILE_SHA256`。配置仅部署账号和运行组可读，初期不授运行身份写入或外发权限。按下表核对，排除额外的配置文件、命令行和变量别名覆盖。禁止把导出或装载凭据给应用。
4. 准备批准的文档包、`shared/features.env.next`、`APPROVED_FINGERPRINT` 和经核验的 `SHARE_HANDOFF` 文件路径。按[实例配置手册](../../backend/deploy/instance-features.md)从停机的原站交接分享记录，核对历史摘要，禁止重置代次。旧系统无保护记录时，改用该手册认可的历史证据。部署账号逐行执行下方命令。首次初始化中断保留现场，禁止覆盖重建。
5. 将目标 nginx upstream 接入部署根下的 `nginx/active.conf`，保持维护和受控探测。初始上游标为 down。按下文检查代理、模型、内存、Mongo 快照前提及独立管理端口。确认新机所有旧进程和自动拉起入口均已停用。

```bash
./blue-green-deploy.sh provision
python3 -I "$BACKEND_ROOT/shared/bin/feature-guard.py" initialize "$BACKEND_ROOT" "$APPROVED_FINGERPRINT" "$SHARE_HANDOFF"
./blue-green-deploy.sh prepare
```

| 配置 | 必查条件 |
|---|---|
| `SPRING_PROFILES_ACTIVE=prod`、`SPRING_DATA_MONGODB_URI`、`SHARE_MONGO_HUB_URI` | 顺序对应身份库和业务库。两条 URI 均显式写入本批各自的 `yuanhub_stage_` 库名，带身份时注明 authSource。逐项核对目标集群、角色和权限，禁止默认库和共享身份。 |
| `SHARE_PRIVATE_MEDIA_DIR` | 指向迁入的私有目录，核对路径映射、所有权和硬链接。另行核对 `SHARE_MEDIA_DIR`、`SHARE_AVATAR_DIR`、`SHARE_XINZHI_DIR`、`SHARE_PORTRAIT_DIR` 和外部对象存储。迁移脚本只复制一个私有目录。 |
| `SPRING_DATA_REDIS_HOST`、`SPRING_DATA_REDIS_PORT`、`SPRING_DATA_REDIS_DATABASE` | 使用独立实例和非零库号，此路径不混用 URL。清点限流、缓存、验证码与任务，保留必要的幂等回执。 |
| `SHARE_JWT_SECRET`、`YUANHUB_RELEASE_METADATA_TOKEN`、`YUANHUB_OPENAPI_STORAGE_KEY` | 新站使用独立签名和发布凭据，旧会话失效。需延续的连接密文须有对应解密配置。另核目录读凭据、邮件提供方及模板，禁止复制整套旧环境。 |
| `SHARE_PUBLIC_BASE_URL`、`SHARE_INFO_DOMAIN`、`SHARE_CORS_ALLOWED_ORIGIN_PATTERNS`、`YUANHUB_INSTANCE_PROFILE`、`YUANHUB_DOCUMENTS_SHA256` | 核对站点、来源、功能预设、工具权限、文档和分享历史。功能变量只放受管快照。 |

### 2. 封存前只读核对



在受控搬迁机完成 capture、restore、verify、select。撤回装载写权，保持计划中的目标身份只有读取权限。使用同一批次、同一 PyMongo 环境，设置 `MIGRATION_PYTHON` 为该解释器绝对路径，从仓库根逐行执行。只读脚本锁定批次，复核 selected target、输入摘要、目标配置中的两库名称、集合和数量、快照版本前提、至多 100 个子账号的身份归属和附件摘要。将输出的目标配置摘要与新机独立审批值核对。它不输出账号和路径，不注入会话，不调用服务。完整 BSON、索引、集合选项和附件集合仍由搬迁工具核验。

```bash
./migration.sh status "$B"
./migration.sh profile "$B"
"$MIGRATION_PYTHON" -I backend-rs/deploy/stage-smoke.py "$B"
```

此时禁止启动任一应用。启动建索引、维护、首次目录 GET 都可能写入。需要 HTTP 回放时只在另行授权的隔离副本进行，禁止把 parity 直接指向搬迁批次。发现差异或写入归属不明立即保留现场。仅持续证明无目标写入、无外发、无未决事务且批次允许时，可按搬迁手册执行 `./migration.sh rollback "$B" --confirm no-writes` 返回已独立的源侧。blocked 不得继续。

### 3. 封存、首次就绪和开放

1. 核实源站隔离、人员批准和恢复点。在授予目标运行写权或外发能力前，在搬迁机执行 `./migration.sh seal "$B" --confirm before-first-write`。再查 status 和 profile，必须为 `sealed target` 且配置与审批一致。此后永久禁止本批源侧回退。
2. 新机部署账号保留本批导出变量，另设受控的 `BACKEND_URL`，执行下面第一条。确认项为人工交接记录，脚本无法证明跨机封存。核查 `standby-blue`、两套进程均停、源侧仍隔离后，单独授权目标运行，核对队列和切换当日存储策略，再执行第二条。
3. release 只启动 Rust 绿槽，沿用下文 120 秒就绪、受保护版本、Beta、代理和独占检查。保持维护，核 `/v1/public/config`、`/v1/public/documents`、两份目录、旧分享与已关闭入口、私有附件、原账号重新登录和双向权限隔离。记录启动维护、唯一调度、受控首写和回执，复核连接及失败重试。全项通过并获批准后才开放。

```bash
TRAFFIC_FROZEN=yes MIGRATION_SEALED=yes STAGE_READ_CHECKED=yes ./blue-green-deploy.sh accept-handoff
TRAFFIC_FROZEN=yes RESTORE_POINT_VERIFIED=yes KOTLIN_QUEUE_CHECKED=yes COS_POLICY_CHECKED=yes ./blue-green-deploy.sh release
```

### 4. 新站改起 Kotlin

已封存后只允许在同一目标库、相同附件和批准配置上恢复服务。排空并核清启动维护、队列和首写结果，确认 Kotlin 能回读已有写入。处于 standby、正常运行的 Rust 或经证明已停的 stopped 状态时，执行下面命令。仍在 stopping、异常退出或有未决提交时禁止强行切换。复查蓝槽就绪、受保护版本、代理及上述开放清单。

```bash
TRAFFIC_FROZEN=yes ROLLBACK_RECONCILED=yes ./blue-green-deploy.sh rollback-kotlin
```

## 安装与预检

1. 适用于已有受管 Kotlin 蓝绿实例。冻结其他发布、配置任务和自动拉起入口，核对两个槽及旧服务名、旧排空任务、持久卷、磁盘和内存预算。确认 systemd 可提供本次退出状态、可读 cgroup v2、nginx 已包含部署根下的 `nginx/active.conf`。保留旧守卫、原单元、包、功能历史及锁文件，不在本轮接入现有发布链。
2. 在已批准的主机上，管理员设定绝对路径 `BACKEND_ROOT`、独立的非特权 `DEPLOY_USER`、`RUN_USER` 和运行主组 `RUN_GROUP` 后执行 [bootstrap-blue-green.sh](bootstrap-blue-green.sh)。安装[模板](yuanhub-backend@.service)为 `yuanhub-rust@.service`，守卫为 `shared/bin/rust-feature-guard.py`。脚本不授予 sudo 权限。部署账号需预先获准无交互启停两套指定槽位、检查 nginx 配置及重载 nginx。运行账号只能读取批准快照、槽位和交付物，允许写入原日志及业务卷。共享 state、history 等目录须继承运行组。
3. 部署账号按[构建清单](build-manifest.md)导出本批变量，设置 `BACKEND_ROOT` 与受信 HTTPS 代理入口 `BACKEND_URL`。执行 `./blue-green-deploy.sh prepare`，校验清单、二进制、TSV、资源、模型与离线环境，不操作服务。仅在切换当天进入下一节。

## 切换前核对代理和私有配置

1. 只在本机使用 [nginx 比对配置](../parity/proxy.conf)。参考两个快速代理的 HTTP/1.1、转发头、关闭响应缓冲与缓存、写入先收全请求且不重试。快速读取的短超时不适用于长连接。核实两路事件路径绕开短超时、禁用压缩与缓冲，读超时覆盖 15 秒心跳和 TERM 排空（本机取 75 秒）。重连后重新读取账号与通知。
2. 核实入口的 `client_max_body_size` 与允许的最大业务正文。本机以 50 MiB multipart 封套为界，另有 12 MiB 单文件和 10 MiB 媒体限制。若需要保留后端 JSON 错误，应让代理允许更大封套，或单独配置代理 413 响应，同时核对其他大请求路径和客户端错误处理。转发 Range、条件请求和 ETag，避免错误页拦截。
3. 就绪探针直连目标槽位的独立管理端口，必须同时检查 HTTP 200 和顶层 status 为 UP。应用口或反代同路径可能返回 HTTP 200、业务 404。代理只用于切流后带发布头复核版本。
4. 确认私有 Hub 已安装目标成长版本并校验活动指针。导出名单默认为空，只保留获准的用户。切换包不附带模型或导出文件。
5. 核对原槽与新槽的 JWT 签名、文档、功能、分享状态和媒体卷。分享版本同时绑定 `share.info.public-base-url` 和 `share.info.domain`，逐项核对两端解析后的值，空值也须一致。用切换前的登录态复读同一档案的分享设置，未修改时版本应相同。首次续期可能处于重试窗口，核对新 access 与会话身份，保留实际返回的 refresh。

## 切换顺序

1. 先在外层开启维护，只保留受控探测。停止接收新写入、停止外部任务领取、排空在途上传。撤销开放令牌只影响后续请求，第 44、45 轮已验证在途上传仍能提交。确认后执行 `TRAFFIC_FROZEN=yes ./blue-green-deploy.sh quiesce`。脚本核对旧槽受保护的 `/version`，记录 Kotlin 包摘要、环境、功能、文档与分享状态，同步停机。Kotlin 退出 143 仍须另查邮件队列。
2. 确认无旧进程和在途任务，备份并验证恢复点。**X3 只在切换当天**将诊断图片与日志两个前缀的 COS 生命周期从 15 天改为 30 天，不提前改。核对已有对象可用性，清单和事件保留 90 天。脚本不接触 COS 或数据库。以下变量是人工核对结果，不能替代实际操作。
3. 执行 `TRAFFIC_FROZEN=yes RESTORE_POINT_VERIFIED=yes KOTLIN_QUEUE_CHECKED=yes COS_POLICY_CHECKED=yes ./blue-green-deploy.sh release`。只启动另一颜色的 Rust 槽位。蓝槽应用口与管理口为 8080、18080，绿槽为 8081、18081，均绑定本机回环。依次读取共享环境、独立的 `rust-slots/<颜色>.env` 和同槽功能快照。仅此实例启动调度，启动维护也可能写库。
4. 按 D83 轮询管理口 `/actuator/health/readiness`，单次最多 4 秒，总限 120 秒。服务进程正常时连接拒绝继续等待，只有 HTTP 200 且 JSON 顶层 status 为 UP 才通过。核对发布凭据保护的版本、完整提交、功能、分享及文档，检查 `/v1/beta/status` 后才更新上游、检查配置、重载并通过代理复核版本。代理须允许受控探测穿过维护页并转发发布头。
5. 保持维护，检查调度唯一性、媒体、入战能力、SSE 重连回读及受控首写回读。liveness 和规则文件存在性不能代替这些检查。确认后再人工开放。运行中就绪变为 503 或不可达时撤流。保留 `history/rust.*` 记录及两个槽引用的发布目录。本脚本不自动回收历史。

## 失败和一条命令回退

第 51 轮本机带账号长连接停 Kotlin 时，管理口约 30 秒返回 503，再进入连接拒绝。两次切换从停发到版本复核约 37–38 秒，回退约 8 秒。不要用新进程启动耗时估算整个维护窗口，还要另留备份、恢复点验证和业务回读时间。客户端在旧流关闭后重新订阅，回读账号与通知，再用受控写入检查新事件。确认旧流断开不代表事件已补发。

**前提**是已摘流停写、排空外部请求，确认无新增写入或已核清全部提交结果，Kotlin 原槽、归档、配置及批准状态保持不变。第 45 轮 D84 已验证 Kotlin 可回读并保留 Rust 新增的注册 `submission` 和诊断 `requestHash`。旧端注册重试仍按原逻辑返回 409，诊断回执按事件号判重。该证据不覆盖其他数据迁移。提交未知时保持停写并查回执，重试保持原账户、请求号和正文。

```bash
TRAFFIC_FROZEN=yes ROLLBACK_RECONCILED=yes ./blue-green-deploy.sh rollback-kotlin
```

[切换脚本](blue-green-deploy.sh)先核对停机前保存的 Kotlin 快照。若 Rust 在运行，同步排空并停止它，重新核对各槽停机后启动原 Kotlin 槽，按相同就绪、受保护版本、Beta 与代理探测切回。回退后仍需回读并人工解除维护。脚本不还原数据库，不自动切回。代理检查或重载失败时还原上游文件，另核实际生效状态。

就绪超时后先查停止记录及选中标记。仅在确认新槽正常排空、标记为 `stopped-<颜色>`、核清启动维护及业务提交后，才按上述前提回退。若仍是 `stopping-<颜色>`，即使端口已关闭也不得直接拉起 Kotlin。

**D82 停机判定。** TERM 发给整个控制组。Rust 默认 30 秒供 HTTP、SSE、当前维护和邮件共用，外层 TimeoutStopSec 为 65 秒，改动须共同核对。记录原主进程、控制组、停止命令结果、ActiveState、Result、ExecMainPID、ExecMainCode、ExecMainStatus、MainPID 和 ControlPID。只有本次进程正常退出 0、inactive、success 且控制组排空才记作 Rust 已停止。退出 1、failed、信号终止、状态缺失或残留进程均阻断。启动或探测失败时尝试同步停下仍存活的新槽，保留失败状态，禁止强行标为已停止。服务模板对异常退出 5 秒后自动重启，脚本经 systemctl stop 停机不触发重启。出现未完成停机标记时先核账、查日志和进程，禁止跳过失败检查。

## 功能和分享保护

[feature-guard.py](feature-guard.py)按 Rust 编译内置的 TSV 核验所有键、类型、顺序依赖、策略、可见性和保护声明，重新计算受控预设、输入指纹与完整及公开修订。验证批准文档、分享代次、关闭视图、摘要和历史下限。启动时核对选中槽、清单摘要、可执行文件、功能快照与进程环境。原 `state/active-slot` 保留 Kotlin 回退槽，切换期以 `state/rust-selected` 和实际进程、代理三者核对，选中标记本身不证明就绪。

每条命令在同一把 `state/feature-deploy.lock` 上持非阻塞排他 flock。命令间的备份窗口由运维冻结其他发布。切换只接受已初始化且未过渡的批准状态，拒绝 applying 或分享过渡日志，不做初始化、功能升级或配置发布。原有配置变更须独立走冻结输入、seal、核验、advance 排空 POSIX 读租约、再核验、promote、unseal 协议。只允许匹配批准指纹的 resume，摘要异常保持封锁，禁止清日志、替换锁或回写旧代次。独立配置发布、历史回收和自动恢复仍待另行适配与演练。

## Mongo 前提

第 50 轮起密探现状 GET 使用 Mongo 快照会话（`snapshot(true)`），要求 MongoDB 5.0 及以上的副本集。切换前只读核对生产 Mongo 版本与拓扑；若为多成员副本集，另核写入默认 writeConcern 为 majority，避免用户写后立即读不到自己的修改。不满足时阻断切换，改回只读事务后再比对。

## 新站 MongoDB 安全基线

新站开放前须满足：启用认证，Rust 与备用 Kotlin 各用最小权限身份，容器端口只绑定 127.0.0.1 或内网，安全组不放行数据库端口。

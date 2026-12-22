# Rust 离线蓝绿切换清单

**首次切换走单独审批的离线交付流程。** 打包不会启动服务。部署、代理及对象存储变更分别审批。切换稳定且回退期结束后，再把 Rust 接入正式发布链路。

启动、探针或切换失败时先按[日志与排查](troubleshooting.md)定位故障，保持维护并保留现场。

## 迁移与首次切换

目标实例首次启动 Rust 绿槽，Kotlin 蓝槽仅作备用。切换期间对外保持维护状态，暂停写入、外发、自动清理、TTL 和任务领取，等待在途提交结束。完成账号隔离后，按[独立站停写搬迁](../../backend/deploy/offline-migration.md)交接两个独立库和私有附件。正式切换前先在隔离环境演练。依次在指定实例执行以下命令，任一步失败都应保持维护状态。

### 冻结与离线取件

1. 冻结完整提交和两个版本。冻结提交须手动触发一次完整 Rust 检查。在 Backend Rust CI 选指向冻结提交的分支或标签，核实实际 SHA，保留 Clippy、测试和 release 编译记录。
2. 按[构建清单](build-manifest.md)核准两个 Actions 变量，在 main 手动触发 **Backend Rust offline cutover**，输入冻结提交的 40 位小写 SHA。核对成功运行的摘要，独立记录输入 SHA、两个版本、run ID、attempt、目标平台、运行库和全部摘要。不要只看工作流所在分支的提交。
3. 下载同一 run 和 attempt 的 artifact，在本机空目录展开外层 ZIP。把受信运行记录中 `SHA256SUMS`、清单、JAR 三个摘要分别导出为 `EXPECTED_SUMS_SHA256`、`EXPECTED_MANIFEST_SHA256`、`KOTLIN_JAR_SHA256`。在文件所在目录执行下方命令。逐项核对清单中的提交、版本、批次、UTC 时间、空功能列表和平台，确认备用元数据匹配。任何不符都拒收，重跑后整套重新取件。
4. 将完整 artifact、运行摘要和审批记录另存到**运维离线备份位置**，核对备份可读且摘要一致。Actions 保留 90 天。转运后在目标端重复核验再使用包内脚本。
5. 切换窗口开始前，人工暂停所有会自动触发 `backend-release` 的发布任务，停止常规 JAR 的人工投递，核实没有排队或执行中的投递。该工作流当前只接受 dispatch，仍须冻结调用方。窗口内不调用常规发布入口，备用 JAR 只通过下文的同目标回退流程启用。

```bash
set -eu
printf '%s  SHA256SUMS\n%s  build-manifest.json\n%s  app.jar\n' \
  "$EXPECTED_SUMS_SHA256" "$EXPECTED_MANIFEST_SHA256" "$KOTLIN_JAR_SHA256" | shasum -a 256 -c -
shasum -a 256 -c SHA256SUMS
test ! -e yuanhub-rust
tar -xzf yuanhub-rust.tar.gz
cmp build-manifest.json yuanhub-rust/build-manifest.json
python3 -I -m json.tool build-manifest.json
python3 -I -m json.tool deploy-meta.json
```

Linux 上可用 `sha256sum -c` 代替 `shasum -a 256 -c`。目标机须支持 x86_64 Linux、glibc ≥ 2.34、OpenSSL 3，核对 `ldd -r yuanhub-rust/yuanhub-server` 无缺失库或未解析符号。按受信记录导出[部署输入](build-manifest.md#部署输入)，其中 `EXPECTED_TARGET=x86_64-unknown-linux-gnu`、`EXPECTED_RUNTIME='glibc>=2.34, OpenSSL 3'`。将目标端解压后的 `yuanhub-rust/` 规范绝对路径设为 `PREBUILT_DIR`，将其下 `deploy/kotlin/` 设为 `KOTLIN_DEPLOY_DIR`。后续部署脚本从 `$PREBUILT_DIR/deploy` 执行。

### 1. 目标实例离线安装

1. 按[安装与预检](#安装与预检)准备系统用户、权限和运行环境，设定 `BACKEND_ROOT`、`DEPLOY_USER`、`RUN_USER`、`RUN_GROUP`。另备 Java 21、GNU 工具和同一冻结提交的 Kotlin 部署目录 `KOTLIN_DEPLOY_DIR`。管理员预建空的部署根，导出上述变量，执行 `./bootstrap-blue-green.sh new-site`。只安装两套模板、守卫和目录，不启用服务或更改 sudo 权限。预先保护部署根，禁止运行用户写槽位或历史。新机 Kotlin 模板额外检查选中标记和封存的备用包。
2. 部署账号按[构建清单](build-manifest.md)预置离线图像环境。在部署根的 `releases/$RELEASE_VERSION/` 放本批 `app.jar`、`deploy-meta.json` 和包中 `portrait-normalizer/` 的独立副本，为备用副本接好匹配的 `.venv`。两端版本、产品版本、完整提交一致。不要在新机启动 Kotlin 采集版本。
3. 本路径约定搬迁计划的目标 profile 为已审核的环境文件。把完全相同的字节放入 `shared/backend.env`，从独立审批记录导出 `TARGET_PROFILE_SHA256`。配置仅部署账号和运行组可读，初期不授运行身份写入或外发权限。按下表核对，排除额外的配置文件、命令行和变量别名覆盖。禁止把导出或装载凭据给应用。
   迁移冻结期间在审批配置中设置 `SHARE_MEDIA_CLEANUP_PAUSED=true`，核对 Rust 和 Kotlin 均支持该开关。槽位仍会启用其他调度，不能依靠关闭全局调度暂停清理。缺少保护时不得启动。若已选定的配置仅需追加正式文档、清理保护和 COS，按[一次性重新审批](../../backend/deploy/offline-migration.md#一次性重新审批目标配置)复核，禁止原地改写。以 `migration.sh profile` 返回的文件为准。详见[自动清理说明](../../backend/private-retention.md#迁移时暂停自动清理)。
4. 准备批准的文档包、`shared/features.env.next`、`APPROVED_FINGERPRINT` 和经核验的 `SHARE_HANDOFF` 文件路径。按[实例配置手册](../../backend/deploy/instance-features.md)从停机的原站交接分享记录，核对历史摘要，禁止重置代次。旧系统无保护记录时，改用该手册认可的历史证据。部署账号逐行执行下方命令。首次初始化中断保留现场，禁止覆盖重建。
5. 将目标 nginx upstream 接入部署根下的 `nginx/active.conf`，保持维护和受控探测。初始上游标为 down。按下文检查代理、模型、内存、Mongo 快照前提及独立管理端口。确认目标实例所有旧进程和自动拉起入口均已停用。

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
| `SHARE_JWT_SECRET`、`YUANHUB_RELEASE_METADATA_TOKEN`、`YUANHUB_OPENAPI_STORAGE_KEY` | 目标实例使用独立签名和发布凭据，旧会话失效。需延续的连接密文须有对应解密配置。另核目录读凭据、邮件提供方及模板，禁止复制整套旧环境。 |
| `SHARE_PUBLIC_BASE_URL`、`SHARE_INFO_DOMAIN`、`SHARE_CORS_ALLOWED_ORIGIN_PATTERNS`、`YUANHUB_INSTANCE_PROFILE`、`YUANHUB_DOCUMENTS_SHA256` | 核对站点、来源、功能预设、工具权限、文档和分享历史。功能变量只放受管快照。 |

### 2. 封存前只读核对

**目标数据和运行权限都要核清。缺少索引、定义冲突、旧索引残留、重复键、权限不足或未能核实的项目，任一差异未解除都不得封存。** 修复须另行审批，禁止临时修改已核验的批次。修复后重新按搬迁手册准备和核验批次，恢复备份后也要重新检查。

在隔离的迁移环境完成 capture、restore、verify、select。撤回装载写权，保持计划中的目标身份只有读取权限。使用同一批次、同一 PyMongo 环境，设置 `MIGRATION_PYTHON` 为该解释器绝对路径，从仓库根逐行执行。只读脚本锁定批次，复核 selected target、输入摘要、目标配置中的两库名称、集合和数量、快照版本前提、至多 100 个子账号的身份归属和附件摘要。将输出的目标配置摘要与新机独立审批值核对。它不输出账号和路径，不注入会话，不调用服务。完整 BSON、索引、集合选项和附件集合仍由搬迁工具核验。

```bash
./migration.sh status "$B"
./migration.sh profile "$B"
"$MIGRATION_PYTHON" -I backend-rs/deploy/stage-smoke.py "$B"
```

重新审批后，使用支持同一审批记录的 `stage-smoke.py`。脚本同时检查原计划、原配置、原状态副本和新配置路径及摘要。输出的 `TARGET_PROFILE_SHA256` 须与独立批准的新摘要一致。旧脚本报输入变化时停止，不得删改证据或替换冻结包内文件。

[搬迁工具](../../scripts/migration.py)比对原库与恢复库的集合选项、索引和数据，另查邮箱唯一性。[索引核对工具](check-indexes.py)按冻结提交的 [Rust 清单](../server/src/indexes.json)检查新程序会用到的定义。两项均须完成。核对命令从仓库根执行，使用上面的 PyMongo 环境。通过受保护的环境变量 `YH_INDEX_IDENTITY_URI`、`YH_INDEX_BUSINESS_URI` 分别显式传入两个不同的 `yuanhub_stage_` 暂存库连接。每次执行前核实库名、集群、身份与本批审批记录一致，工具不会读取应用配置或证明目标归属。

1. 在已选中的目标上使用只读身份运行下方第一条，需能查看自身授权、列索引和读取唯一键所在集合。逐项比对有序键、唯一性、稀疏、TTL、部分过滤等选项。在过滤范围内按唯一键聚合，只报告重复组数。缺失字段按 null 处理，稀疏索引排除未收录的文档。数组键、聚合超限或读取失败均阻断，须另行核实。预留全表扫描时间，禁止开启写入。
2. 换用**隔离副本**和与封存后等效的服务身份，运行第二条，核对授权范围与拟授角色一致。自动建索引关闭时追加 `--auto-off`，此选项只调整所需权限。第三条使用隔离副本的离线规则导入身份，仅需业务库连接。不得为了核对而提前给目标授写权。
3. 分别保留每条命令的退出状态和脱敏结果。默认 `--check all` 合并检查当前身份的数据与两类操作权限，仅适合权限合并的隔离核对。工具通过 `connectionStatus` 读取有效权限，不执行建删索引或写数据。权限结果只覆盖索引相关动作，另需核对业务读写、事务和其他维护权限，并在独立副本演练启动与首用。

```bash
"$MIGRATION_PYTHON" -I backend-rs/deploy/check-indexes.py --check data
# 改用隔离副本的等效服务身份
"$MIGRATION_PYTHON" -I backend-rs/deploy/check-indexes.py --check service
# 改用隔离副本的规则导入身份
"$MIGRATION_PYTHON" -I backend-rs/deploy/check-indexes.py --check import
```

清单按库、执行批次和集合组织。`action` 同时是 MongoDB 所需权限，`inspect`、`inspectIfAutoOff` 分别列出额外检查和关闭自动创建时的检查权限。未标 unique、sparse 表示普通非唯一、非稀疏索引，未标 TTL、部分过滤表示无限期、无过滤。身份库优先沿用存在的 `alias`。核对时区分以下情况。

- `startup` 按启动批次创建。关闭自动创建仍执行 `always` 项。业务库 `sub_accounts` 必须有按 `userId, game, name` 升序的唯一索引，禁止残留 `idx_sub_user_account_name_unique`，否则跨游戏同名建档可能返回 409。Rust 不自动删除这个旧索引。
- `first-use` 在相应功能首次使用时创建，`actor=import` 仅用于离线规则导入。已有同名索引仍需核对发出创建命令的权限。
- `cleanup` 在非 test 环境检查星石历史索引。仅名称、唯一性和有序字段名匹配时会尝试删除，此时才需要 dropIndex。发现残留先处理，不能等启动时清理。

此时禁止启动任一应用。启动建索引、维护、首次目录 GET 都可能写入。需要 HTTP 回放时仅使用隔离副本，禁止把 parity 直接指向搬迁批次。发现差异或写入归属不明立即保留现场。仅持续证明无目标写入、无外发、无未决事务且批次允许时，可按搬迁手册执行 `./migration.sh rollback "$B" --confirm no-writes` 返回已独立的源侧。blocked 不得继续。

### 3. 封存、首次就绪和开放

1. 核实源站隔离、人员批准和恢复点。在授予目标运行写权或外发能力前，在搬迁机执行 `./migration.sh seal "$B" --confirm before-first-write`。再查 status 和 profile，必须为 `sealed target` 且配置与审批一致。此后永久禁止本批源侧回退。
2. 目标实例的部署账号保留上述环境变量，另设受控的 `BACKEND_URL`，执行下面第一条。确认项为人工交接记录，脚本无法证明跨机封存。核查 `standby-blue`、两套进程均停、源侧仍隔离后，单独授权目标运行，核对队列和切换当日存储策略，再执行第二条。
3. release 只启动 Rust 绿槽，沿用下文 120 秒就绪、受保护版本、Beta、代理和独占检查。保持维护，核 `/v1/public/config`、`/v1/public/documents`、两份目录、旧分享与已关闭入口、私有附件、原账号重新登录和双向权限隔离。记录启动维护、唯一调度、受控首写和回执，复核连接及失败重试。全项通过并获批准后才开放。

```bash
TRAFFIC_FROZEN=yes MIGRATION_SEALED=yes STAGE_READ_CHECKED=yes ./blue-green-deploy.sh accept-handoff
TRAFFIC_FROZEN=yes RESTORE_POINT_VERIFIED=yes KOTLIN_QUEUE_CHECKED=yes COS_POLICY_CHECKED=yes ./blue-green-deploy.sh release
```

### 4. 目标实例回退到 Kotlin

已封存后只允许在同一目标库、相同附件和批准配置上恢复服务。排空并核清启动维护、队列和首写结果，确认 Kotlin 能回读已有写入。处于 standby、正常运行的 Rust 或经证明已停的 stopped 状态时，执行下面命令。仍在 stopping、异常退出或有未决提交时禁止强行切换。复查蓝槽就绪、受保护版本、代理及上述开放清单。

```bash
TRAFFIC_FROZEN=yes ROLLBACK_RECONCILED=yes ./blue-green-deploy.sh rollback-kotlin
```

## 安装与预检

1. 适用于已有受管 Kotlin 蓝绿实例。冻结其他发布、配置任务和自动拉起入口，核对两个槽及旧服务名、旧排空任务、持久卷、磁盘和内存预算。确认 systemd 可提供服务退出状态、可读 cgroup v2、nginx 已包含部署根下的 `nginx/active.conf`。保留旧守卫、原单元、包、功能历史及锁文件。
2. 在已批准的主机上，管理员设定绝对路径 `BACKEND_ROOT`、独立的非特权 `DEPLOY_USER`、`RUN_USER` 和运行主组 `RUN_GROUP` 后执行 [bootstrap-blue-green.sh](bootstrap-blue-green.sh)。安装[模板](yuanhub-backend@.service)为 `yuanhub-rust@.service`，守卫为 `shared/bin/rust-feature-guard.py`。脚本不授予 sudo 权限。部署账号需预先获准无交互启停两套指定槽位、检查 nginx 配置及重载 nginx。运行账号只能读取批准快照、槽位和交付物，允许写入原日志及业务卷。共享 state、history 等目录须继承运行组。
3. 部署账号按[构建清单](build-manifest.md)导出本批变量，设置 `BACKEND_ROOT` 与受信 HTTPS 代理入口 `BACKEND_URL`。执行 `./blue-green-deploy.sh prepare`，校验清单、二进制、TSV、资源、模型与离线环境，不操作服务。仅在切换当天进入下一节。

## 切换前核对代理和私有配置

1. 代理启用 HTTP/1.1 并传递必要的转发头。写入先收全请求且不重试。两路事件流禁用压缩、缓冲与缓存，读超时须覆盖心跳和停机排空时间。重连后重新读取账号与通知。
2. 核实入口的 `client_max_body_size` 与允许的最大业务正文。应用默认以 50 MiB multipart 封套为界，另有 12 MiB 单文件和 10 MiB 媒体限制。若需要保留后端 JSON 错误，应让代理允许更大封套，或单独配置代理 413 响应，同时核对其他大请求路径和客户端错误处理。转发 Range、条件请求和 ETag，避免错误页拦截。
3. 就绪探针直连目标槽位的独立管理端口，必须同时检查 HTTP 200 和顶层 status 为 UP。应用口或反代同路径可能返回 HTTP 200、业务 404。代理只用于切流后带发布头复核版本。
4. 确认私有 Hub 已安装目标成长版本并校验活动指针。导出名单默认为空，只保留获准的用户。切换包不附带模型或导出文件。
5. 核对原槽与新槽的 JWT 签名、文档、功能、分享状态和媒体卷。分享版本同时绑定 `share.info.public-base-url` 和 `share.info.domain`，逐项核对两端解析后的值，空值也须一致。用切换前的登录态复读同一档案的分享设置，未修改时版本应相同。首次续期可能处于重试窗口，核对新 access 与会话身份，保留实际返回的 refresh。

## 切换顺序

管理员须先用当前版本的安装脚本安装 root 持有的 `/usr/local/sbin/yuanhub-candidate`，仅允许部署账号通过 sudo 无交互执行该助手的 hold、resume 和指定槽位组合。助手只管理本次候选的 `/run/systemd/system/<单元>.d/90-yuanhub-candidate.conf` 并执行 daemon-reload，无需给部署账号任意写入单元的权限。新站首次启动及回退也遵守此条件。

1. 先在外层开启维护，只保留受控探测。停止接收新写入、停止外部任务领取、排空在途上传。撤销开放令牌只影响后续请求，在途上传仍可能提交。确认后执行 `TRAFFIC_FROZEN=yes ./blue-green-deploy.sh quiesce`。脚本核对旧槽受保护的 `/version`，记录 Kotlin 包摘要、环境、功能、文档与分享状态，同步停机。Kotlin 退出 143 仍须另查邮件队列。
2. 确认旧进程退出、在途任务结束，备份并验证恢复点。在切换窗口核对诊断图片和日志的对象生命周期，确保有效期覆盖 30 天，并核实已有对象可用。清单和事件保留 90 天。脚本不会替代存储策略检查，以下确认变量只能在实际核验后设置。
3. 执行 `TRAFFIC_FROZEN=yes RESTORE_POINT_VERIFIED=yes KOTLIN_QUEUE_CHECKED=yes COS_POLICY_CHECKED=yes ./blue-green-deploy.sh release`。只启动另一颜色的 Rust 槽位。核对目标槽位的应用与管理端口均绑定回环地址。依次读取共享环境、独立的 `rust-slots/<颜色>.env` 和同槽功能快照。仅此实例启动调度，启动维护也可能写库。
4. 轮询管理口 `/actuator/health/readiness`，单次最多 4 秒，总限 120 秒。服务进程正常时连接拒绝继续等待，只有 HTTP 200 且 JSON 顶层 status 为 UP 才通过。核对发布凭据保护的版本、完整提交、功能、分享及文档，检查 `/v1/beta/status` 后才更新上游、检查配置、重载并通过代理复核版本。代理须允许受控探测穿过维护页并转发发布头。
5. 保持维护，检查调度唯一性、媒体、入战能力、SSE 重连回读及受控首写回读。liveness 和规则文件存在性不能代替这些检查。确认后再人工开放。运行中就绪变为 503 或不可达时撤流。保留 `history/rust.*` 记录及两个槽引用的发布目录。本脚本不自动回收历史。

## 失败和一条命令回退

维护窗口应覆盖停机排空、备份、恢复点验证、启动及业务回读。客户端在旧流关闭后重新订阅，回读账号与通知，再用受控写入检查新事件。仅凭旧流断开无法确认已补发事件。

**前提**是已摘流停写、排空外部请求，确认无新增写入或已核清全部提交结果，Kotlin 原槽、归档、配置及批准状态保持不变。确认 Kotlin 能回读并保留 Rust 新增的注册 `submission` 和诊断 `requestHash`。旧端注册重试仍按原逻辑返回 409，诊断回执按事件号判重。其他迁移字段须单独核对。提交未知时保持停写并查回执，重试保持原账户、请求号和正文。

```bash
TRAFFIC_FROZEN=yes ROLLBACK_RECONCILED=yes ./blue-green-deploy.sh rollback-kotlin
```

[切换脚本](blue-green-deploy.sh)先核对停机前保存的 Kotlin 快照。若 Rust 在运行，同步排空并停止它，重新核对各槽停机后启动原 Kotlin 槽，按相同就绪、受保护版本、Beta 与代理探测切回。回退后仍需回读并人工解除维护。脚本不还原数据库，不自动切回。代理检查或重载失败时还原上游文件，另核实际生效状态。

Rust 和 Kotlin 候选在选中前暂停自动重启并核实 `Restart=no`。代理版本复核通过、主进程仍与启动记录一致后才移除临时配置并核实 `Restart=on-failure`。启动、就绪、重载或代理复核失败均先撤销选中，写入 `stopping-<颜色>`，无论服务状态如何均同步 stop，取消待执行的重启。失败时保持外层维护，不自动启动原槽。代理已重载时不要根据磁盘文件推断实际流向。

仅在确认新槽正常排空、标记为 `stopped-<颜色>`、核清启动维护及业务提交后，才按上述前提回退或重新部署。若仍是 `stopping-<颜色>`，即使端口已关闭也不得直接拉起 Kotlin。保留临时配置供核查，同槽再次部署会重新设置并验收。重启主机会丢失 /run 配置，禁止借重启绕过核查。

**停机判定。** TERM 发给整个控制组。Rust 默认 30 秒供 HTTP、SSE、当前维护和邮件共用，外层 TimeoutStopSec 为 65 秒，改动须共同核对。记录原主进程、控制组、停止命令结果、ActiveState、Result、ExecMainPID、ExecMainCode、ExecMainStatus、MainPID 和 ControlPID。只有目标进程正常退出 0、inactive、success 且控制组排空才记作 Rust 已停止。退出 1、failed、信号终止、状态缺失或残留进程均阻断。保留失败证据，禁止强行标为已停止。

## 功能和分享保护

[feature-guard.py](feature-guard.py)按 Rust 编译内置的 TSV 核验所有键、类型、顺序依赖、策略、可见性和保护声明，重新计算受控预设、输入指纹与完整及公开修订。验证批准文档、分享代次、关闭视图、摘要和历史下限。启动时核对选中槽、清单摘要、可执行文件、功能快照与进程环境。原 `state/active-slot` 保留 Kotlin 回退槽，切换期以 `state/rust-selected` 和实际进程、代理三者核对，选中标记本身不证明就绪。

每条命令在同一把 `state/feature-deploy.lock` 上持非阻塞排他 flock。命令间的备份窗口由运维冻结其他发布。切换只接受已初始化且未过渡的批准状态，拒绝 applying 或分享过渡日志，不做初始化、功能升级或配置发布。原有配置变更须独立走冻结输入、seal、核验、advance 排空 POSIX 读租约、再核验、promote、unseal 协议。只允许匹配批准指纹的 resume，摘要异常保持封锁，禁止清日志、替换锁或回写旧代次。切换脚本不负责独立发布配置、清理历史或自动恢复。

## Mongo 前提

密探现状查询使用 MongoDB 快照会话（`snapshot(true)`），需要 5.0 或更高版本的副本集。切换、恢复或调整拓扑后，核对数据库版本、成员角色及应用连接生效的读写关注。多成员部署还须核实默认写关注为 `majority`。不满足时阻断切换，改用只读事务后重新比对。

## MongoDB 安全基线

开放流量前，启用认证，Rust 与备用 Kotlin 各用最小权限身份，容器端口只绑定 127.0.0.1 或内网，安全组不放行数据库端口。

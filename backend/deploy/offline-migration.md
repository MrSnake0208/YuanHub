# 独立站停写搬迁与写前回退

根目录 `migration.sh` 支持从共享账号库只读复制到独立站，也支持两个独立库停写后整库搬迁。两种模式都使用独立的目标账号库、业务库、私有附件目录和预先准备的部署配置。脚本输出部署候选的路径，不会改线上服务、权限、DNS、Nginx 或 systemd。既有蓝绿发布脚本不会自动读取此路径。

## 前提

1. 逐项核准来源和复制范围，禁止在真实线上环境直接照抄演练步骤。关闭 YuanHub 入口，停止任务、外发、自动清理和其他写入，排空在途事务和注册流程。单独核对 TTL、队列、Redis、登录态和工具任务。包括注册记录在内，源和目标的 TTL 都可能造成漂移。不能证明应冻结的数据停写时保持维护。共享模式下 MAA 作业站可继续运行和写入 `maa_user`。
2. 在一台受控机器上使用 Python 3.11+、PyMongo 4.9 至 4.x、MongoDB Database Tools。两个附件目录须可从这里访问，源只读，目标使用尚不存在的新目录。准备独立只读导出身份和仅能装载空目标库的身份，走受控加密连接。使用支持文件锁、原子替换和 fsync 的加密本地卷。批次文件含未加密的 gzip 数据、清单、配置和临时凭据，禁止入库或放进静态目录。按批准的保管期另行处置。
3. 每批使用独立的 0700 目录。目录名作为批次号。创建 0600 的 `plan.json`，下例中 URI 仅示意。每条 URI 必须带库名，使用凭据时明确指定 authSource。四个库名互不相同，目标库名以 `yuanhub_stage_` 开头。`yuanhub_test_` 仅供 TestMongo 夹具使用。禁止系统库，`MaaBackend` 仅允许出现在 `source.sharedIdentity`。脚本无法仅凭名字识别其他共享库。确认未授予额外访问权限。
4. 两份 profile 均须是事先复核的普通文件，包含对应站点的配置或配置清单。核对部署产物、库名、附件根、独立密钥和功能开关。初次选择只固定文件摘要。仅下述重新审批会解析目标配置。把源码目录、批次目录、附件和配置分开。目标库仅供本批使用，装载期间禁止其他进程连接写入。

```json
{
  "source": {
    "sharedIdentity": "mongodb://source.invalid/MaaBackend",
    "business": "mongodb://source.invalid/HubBackend",
    "media": "/mnt/source/private",
    "profile": "/secure/source.env"
  },
  "target": {
    "identity": "mongodb://target.invalid/yuanhub_stage_identity_001",
    "business": "mongodb://target.invalid/yuanhub_stage_business_001",
    "media": "/mnt/target/private-001",
    "profile": "/secure/target.env"
  }
}
```

## 选择账号来源

- **共享库只读复制**。按上例填写 `source.sharedIdentity`。默认库名必须是 `MaaBackend`，另有获准的共享库名时，在同层显式填写 `sharedIdentityDatabase`，须与 URI 库名完全相同。共享源须支持 MongoDB 快照会话，使用支持快照读的副本集，目标账号库须支持事务。源库已启用认证时，用专用只读身份，须能按集合名过滤查询集合定义、列索引和读取下列四个集合，禁止授予写入、建索引或修改分析配置的权限。源库未启用认证时无法靠身份限权，只读由脚本的集合白名单和无写入实现保证，执行前须先用最新备份完成一次隔离演练。脚本不授予或审计权限。
- **已独立的账号库**。将示例中的 `sharedIdentity` 换成 `"identity": "mongodb://source.invalid/YuanIdentity"`，去掉 `sharedIdentityDatabase`。此模式要求账号库也完全停写，沿用整库导出。两种来源互斥，均装载到 `target.identity`，保留原 UID、索引和同库事务边界。

共享模式只读取 `maa_user`、`yuanhub_choices`、`yuanhub_choice_events`、`yuanhub_registration`。四表须存在，允许空集合。集合定义在服务端按白名单过滤，脚本不整库导出共享库，不向源写入标记、索引或配置。每表一个 `identity.<集合名>.bson.gz`，首个 BSON 保存集合选项和索引，后续为按 `_id` 排序的原始文档。缺少完整的邮箱唯一索引、定义不兼容或恢复后不一致时停止。

`maa_user` 用单次快照读复制全部账号，包括未使用过 YuanHub 和已禁用的账号，保留整条文档。以 `atClusterTime` 为分界，`capture` 和后续 `status` 显示 UTC 开始时间、快照时间戳、导出量、导出前后源端数量和差值。数量变化仅供参考，同数量也可能有改密等更新。无法取得快照时停止。三个 `yuanhub_*` 集合在导出前、归档时和捕获结束时比对原始 BSON 摘要，后续仍复查冻结状态。此后核验账号只看归档和目标，不追读作业站的新写入。

两站自快照分界后独立注册、改密、找回和变更状态，不做同步。切换前另行落实旧会话失效、独立签名配置及缓存隔离，新站用户重新登录。默认业务库整库归档包含仍存在的 `login_session`，脚本不会注销会话或清理 Redis。

### 旧版首次迁入与重新登录

以下布尔选项分别写在 `plan.json` 的 `source` 内，默认均为 `false`。每项须按实际来源单独核准，首次捕获前确定，已有批次不得中途修改。

- `"legacyIdentity": true` 仅适用于 `sharedIdentity`。先从原部署版本和有权查看四表定义的身份确认旧系统从未使用本站协议与注册集合。四表中必须仅有 `maa_user`，任一其他表存在即停止。脚本在目标端建立三个空集合及事件、注册查询和过期索引，逐项核对空表定义。不会补写接受、年龄或注册记录。后续复查发现源端出现其中任一集合时停止。
- `"resetLoginSessions": true` 要求源端有 `login_session` 和 `expires` 的零秒 TTL 索引。业务归档排除该集合，目标按原定义和索引重建空表。源会话仅记录逐条摘要和过期时间到受限批次，新增、改写或提前消失均中断核对，仅允许按源库时间已过期的记录消失。原撤销记录按原保留期处理。必须更换 JWT 签名密钥并隔离缓存，不得将旧令牌带入新站。此选项不清理工具授权或其他集合，其他 TTL 仍需逐项核查。
- `"legacyBusinessIndexes": true` 只适用于存在 `hub_media`、缺少 `feedbackTicketId` 同名及同键索引且不存在 `share_revocations` 和 `battle_panel_drafts` 的旧库。仅在全新目标恢复时增加该媒体索引和这两个空集合，建立撤销绑定及过期索引、草稿槽位唯一索引。源业务归档保持原结构，核对时将这些固定增量计入预期定义，其他索引、集合选项和业务原文仍须一致。已有撤销或草稿集合时禁止使用本选项。

旧版操作标记仅允许在 `legacyIdentity` 模式单独审批。先在已验证的隔离副本核对原始记录、操作来源和关联资源。不得将未匹配 UID 自动转为例外。确认为历史系统操作后，可在捕获前填入 `source.legacyActorProofs`，默认空数组。每项为小写 SHA-256，输入依次为目标业务库名、集合名、字段路径、标记值（各按 UTF-8 编码并以 NUL 结尾），再接完整原始 BSON 文档。数组字段路径不含下标。使用脚本的 `actor_proof` 计算，清单只保存在受限批次内。

只识别 `LEGACY_ACTOR_FIELDS` 中的路径。账号主键、合法 ObjectId、普通用户归属、私有媒体和带敏感业务绑定的图片均不得豁免。公开帮助图片还须人工核对上传审计及文章引用。未匹配、未用完、重复或跨目标复用的凭证均阻断，禁止改写历史记录以通过核验。

## 分步操作

每次只执行一行，查验结果再进入下一步。`B` 表示同一个批次的绝对路径，`MIGRATION_PYTHON` 可指定装有 PyMongo 的解释器。命令行确认仅记录操作意图，不能证明外部已停写。

| 命令 | 成功结果 |
| --- | --- |
| `./migration.sh status "$B"` | 查看上次落盘的阶段和候选侧，初始为 new source |
| `./migration.sh capture "$B" --confirm offline-independent` | 按所选账号模式捕获，归档停写业务库，记录 SHA-256 并核对冻结数据和附件 |
| `./migration.sh restore "$B" --confirm offline-independent` | 先检查源、归档、空库和附件目标，再映射库名装载并复制附件，不覆盖旧库 |
| `./migration.sh verify "$B" --confirm offline-independent` | 核对原始 BSON、数量、索引、集合选项及附件路径和 SHA-256。共享模式逐表按 _id 逐文档比对归档与目标。全量检查业务 UID 归属 |
| `./migration.sh select "$B" --confirm offline-independent` | 复查双方并记录目标候选。用 `./migration.sh profile "$B"` 取配置路径供人工核对，此时不得启动写入或外发 |

`verify` 和 `select` 用目标 `maa_user._id` 核对业务库。ObjectId 对应十六进制 UID，普通字符串原样匹配，拒绝空值和形似 ObjectId 的字符串账号主键。覆盖子账号、私有档案、分享归属、Beta、令牌、媒体、通知、反馈、角色和审计等集合的 `userId`、`ownerUserId`、操作人、提交人、授权主键、组合键、`login_session.user` 及嵌套消息和修订记录。脚本中列明系统操作人例外。缺失按集合报告受影响文档数，不打印 UID，禁止选中目标。此检查不验证签名、令牌可用性或权限是否仍应授予。

只支持普通集合和有 _id 索引的文档。视图、系统集合和不兼容索引须单独处理。附件不跟随符号链接，目标使用私有权限，交接前核对运行身份的读取权限。全量核对需要多次读取两端数据，演练小样本耗时不能用于估算停机窗口。

### 一次性重新审批目标配置

仅适用于已选定的受控生产配置需要补齐协议、附件清理保护和 COS 的情况。人员须独立确认新旧完整文件的 SHA-256、对象存储只读权限及文档包，确认双方仍隔离、没有目标写入、外发或未决事务。任何数据修复、数据库切换或原配置修改均不适用。

1. 保留计划和原文件。另建受限目录，在其中的 `shared/backend.env` 逐字节复制以换行结尾的原配置。两个配置均用独立的 0600 普通文件，放在批次与附件目录之外。在同级 `documents/<摘要>.json` 放置已批准的正式文档包。
2. 仅追加 `YUANHUB_DOCUMENTS_SHA256`、`SHARE_MEDIA_CLEANUP_PAUSED=true` 及 `SHARE_COS_` 前缀的八项设置。分别为 `ENABLED=true`、`REGION`、`BUCKET`、`SECRET_ID`、`SECRET_KEY`、`PUT_URL_TTL_SECONDS=600`、`GET_URL_TTL_SECONDS=300` 和 `CONTRIBUTION_DIRECT_UPLOAD=true`。配置开关不会授予上传权限。密钥只放受限文件。两端配置守卫、功能快照和云端实际权限须另行核对。
3. 从独立审批记录取得两个摘要。使用同时能只读访问计划两侧及归档的迁移环境执行以下命令。

```sh
./migration.sh reapprove "$B" --confirm reapprove-no-writes \
  --profile "$CANDIDATE" --original-sha256 "$ORIGINAL_PROFILE_SHA256" \
  --approved-sha256 "$TARGET_PROFILE_SHA256"
./migration.sh status "$B"
./migration.sh profile "$B"
```

工具在批次锁内核对原始输入和配置差异，通过后用硬链接保留原状态为 `state.before-reapproval.json`，再复核两侧数据和附件、共享账号归档及业务归属。批次卷须支持硬链接。发现数据漂移时保留原状态副本并将批次锁为 `blocked`。成功时原子替换状态文件，保留 `selected target`，输出新摘要，`profile` 指向候选。原计划、配置、数据库和附件保持不变。

中断时先核对阶段与配置路径。仅当状态尚未切换且已有副本与当前状态仍为同一文件时可复用副本。禁止覆盖证据或手改状态。

新记录同时绑定原输入、原状态副本、候选绝对路径和内容摘要。保留全部文件直到交接结束。旧版工具会拒绝新记录。换用配套的只读核查脚本，按[封存前检查](../../backend-rs/deploy/cutover-checklist.md#2-封存前只读核对)核对新摘要、数据及权限。重新审批不会启动服务、封存或授予写权。

### 选择一个终点

- **写前回退**。仅在持续证明目标没有运行写入、外发和未决事务时执行 `./migration.sh rollback "$B" --confirm no-writes`。核验源端冻结部分，若已选中目标还会核验目标。成功后 profile 指回原配置，状态为 rolled-back。隔离目标并另行确认恢复源端权限和入口。共享模式可另行授权丢弃目标账号副本，原库保留作业站的全部后续写入。脚本不会反向同步、删库或删除附件。
- **交给目标**。确认装载已结束、旧端完全隔离、撤销临时写权并保留复核所需只读权限。在给目标任何运行写权或外发能力**之前**执行 `./migration.sh seal "$B" --confirm before-first-write`。返回 sealed target 并复核后，另行授权目标运行。封存后脚本永久拒绝本批回退。出现首写、外发或状态不明时，只能在新权威侧修复，不允许重置批次绕过限制。

失败时先查看 status。修复可逆原因后从上次确认步骤续办。restore 只复用本批已开始且完全一致的库或附件。部分导入、数据差异或写入归属不明时保留现场，隔离残留并经确认后换新目标和新批次。不可手改 state.json。状态文件不是跨主机写锁，外部写入授权、网络切换、验收和开放入口仍需独立执行。

已选中目标后，若复核发现数据差异，状态会锁定为 blocked。即使后来内容恢复一致，也不可继续封存或回退。保持维护，人工查清写入归属。

## 本地演练

在仓库根目录设置 `MIGRATION_PYTHON` 为装有 PyMongo 的解释器绝对路径并导出，再进入 backend 执行：

```sh
./gradlew integrationTest --tests 'com.lhs.share.testinfra.MigrationRehearsalMongoTest' --console=plain
```

仅使用 TestMongo 随机库和 build 下的模拟附件、配置。覆盖独立库搬迁、共享库白名单、旧版空表初始化、重新登录与会话漂移、源数据与定义不变、快照后注册和状态更新、冻结集合漂移、归档损坏、归属缺失、配置重新审批与证据保留、写前回退、封存及提前写入。只读核查脚本在演练中核对配置摘要后拒绝测试库名。此演练不启动真实应用，不测试生产流量、生产权限、跨机容量和第三方服务。

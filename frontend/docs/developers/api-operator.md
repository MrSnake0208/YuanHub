# 密探及养成 API

第一次为第三方应用接入？从[第三方应用密探数据接入指南](/developers/use-cases/operator-read)开始，先用自己的测试账号调试，再为每位应用用户分别连接，并复制完整集成需求给 AI。

状态：Token 受限扫描正式支持，旧 V2 兼容保留；完整 V5 备份使用站内 JWT。版本与字段说明见[密探 V5](../operator-growth-data-exchange-protocol-v5.md)及其继承的[V4](../operator-growth-data-exchange-protocol-v4.md)、[V3](../operator-growth-data-exchange-protocol-v3.md)。

## 公开扫描目录

`GET /open-api/operator/catalog` 无需 Token 或 Beta 资格，返回顶层 `OPERATORS`、`PROFESSIONS`、`catalog_schema_version`、`catalog_version`，无 `data` 包装。支持 gzip 和条件读取。将响应中的 `ETag` 原样保存并通过 `If-None-Match` 回传，收到 HTTP 304 时复用本地目录。数据库或组装失败返回 HTTP 503。完整字段、顺序及别名规则见[公共目录交换规范](../exchange-specs/catalogs.md#3-maayuan-完整扫描目录)。

`discs[].desp_aliases` 是可选字符串数组，仅在非空时输出，位于 `aliases` 之后，用于客户端按描述反查未解锁命盘；缺失按空数组处理，识别后上传标准 `ot_name`。管理员可在密探目录编辑器中每行维护一个描述别名：最多 20 项，每项去首尾空白后最多 256 字符，按 NFKC、去空白及去除非字母数字和非汉字字符后的归一键去重。同一密探内不得与其他命盘的描述或描述别名归一后相等或双向包含，空描述不参与包含判断，跨密探不校验；冲突返回 422 `invalid_disc`。管理更新省略或 null 保留，`[]` 清空，原位改名沿用 OCR 别名保留规则。公开 `/v1/operator/catalog` 不增加此字段。

## Token 读取和旧版兼容

使用 `Authorization: Bearer <OPENAPI_TOKEN>`，不传账号 query。

| 方法与路径 | Scope | 参数 / 请求 | 成功响应 |
|---|---|---|---|
| `GET /open-api/operator/account` | 有效 Token | 无 | `ApiResult.data` 绑定账号 |
| `GET /open-api/operator/current` | `operator:read` | 可选 `game`，仅允许绑定游戏 | `ApiResult.data` 当前密探档案数组 |
| `GET /open-api/operator/annotations` | `operator:read` | 无 | `ApiResult.data` 养成状态标注 |
| `POST /open-api/operator/import` | `operator:write` | 原始密探 V2 JSON | `ApiResult.data` 导入统计 |
| `GET /open-api/operator/export` | `operator:export` | 无版本参数 | 原始密探 V2，无 data 包装 |

`current` 是当前档案读取 DTO，不是可原样导入的完整交换备份。读取 annotation 不代表允许写 annotation。V2 export 的 `X-Operator-Exchange-Warning` 提醒独立化极与突破信息损失；给它追加 `version=5` 不会获得 V5。

```bash
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/operator/current"
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/operator/annotations"
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/operator/export" -o operator-v2.json
```

## 公共密探目录

`GET /v1/operator/catalog` 无需 Token。当前 HTTP 响应使用 `ApiResult` 包装，密探列表位于 `data.operators` 数组，按每项 `id` / `name` 为当前档案补充名称；目录加载失败或 ID 未找到时保留原始 ID。当前目录 DTO 的列表字段是 `operators`，不要将旧交换规范示例中的 `entries` 直接当作 HTTP 目录字段，也不要与 `/open-api/operator/current` 的 `data[].entries` 映射混淆。

每项可带 `xinzhiLink`（含品质底框的 HTTPS 成品图）、`xinzhi`（透明 PNG 相对路径）和 `xinzhiSha256`。优先展示链接，失败后使用透明 PNG 并按品质添加底框。管理员新增、更新密探时可填写 `xinzhiLink`，传空字符串清除，省略或传 `null` 保留。上传文件独立维护。

立绘和头像分别使用 `portraitLink`、`avatarLink`（允许主机上的 HTTPS 地址）及 `portraitCrop`、`avatarCrop`。管理端新增或更新时可同时提交链接和裁切对象。省略字段或传 `null` 时更新保留原值，链接传 `""` 切回本地图。上传、删除文件不改变链接。

- 裁切对象的 `x`、`y` 表示左上角，`w`、`h` 表示正宽高。以原图宽高为 1，允许越界，超出区域透明。
- `portraitCrop` 还包含左右留白 `left`、`right`，上下留白 `clipTop`、`clipBottom` 和单侧羽化宽度 `feather`（0–0.5，默认 0.18）。留白非负，两个相对边之和小于 1。
- `avatarCrop.mask` 可为 `228x366` 或 `192x192`。若 `custom` 为 `true` 且有匹配的专属遮罩，则用它替代共享遮罩。
- 展示时依次使用链接图、上传文件、可用的静态图和原占位。分享、截图导出与画布合成继续读取本地 `portrait`、`avatar` 等资源。

管理编辑器用 `POST /v1/admin/operator-catalog/portrait/preview` 生成透明 PNG，再通过 `PUT /v1/admin/operator-catalog/{operatorId}/portrait` 保存确认过的文件。两个接口均需 JWT 和 `operator_catalog:write`，multipart 字段为 `file`。预览响应为 `image/png`，错误和运行环境见[后端 README 的密探立绘说明](https://github.com/MrSnake0208/YuanHub/blob/main/backend/README.md)。

## Token 自动采集

| 方法与路径 | Scope | 请求 | 成功 data |
|---|---|---|---|
| `POST /open-api/operator/scan-import/preview` | `operator:scan:write` | 原始 V3/V4/V5 文档 | `myshare-operator-import-preview@1`，逐项差异、状态和 warnings |
| `POST /open-api/operator/scan-import/commit` | `operator:scan:write` | 相同原始文档 | 逐项提交统计、结果和 warnings |

只接受一个来源账号、`operator_snapshot`、`source_kind=scan`、`snapshot_scope=listed`。来源 ID 可以是本地引用，服务端强制映射到绑定账号。不能提交浏览器 `document/account_mapping/confirm_review` 包装体，不能通过扫描写主观 annotation、manual 攻生或展示偏好，不扣库存。

```bash
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  -H 'Content-Type: application/json' --data-binary @operator-scan-v5.json \
  "$BASE_URL/open-api/operator/scan-import/preview"
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  -H 'Content-Type: application/json' --data-binary @operator-scan-v5.json \
  "$BASE_URL/open-api/operator/scan-import/commit"
```

先检查 preview 的逐项结果，再提交原始文件；preview 不提供绕过后续校验的授权。`review/unavailable` 分区不等于可靠采集；一次请求成功不代表所有分区均写入。缺少突破或未知化极不能从等级或旧31猜测。

为便于排查，YuanHub 会在 V3/V4/V5 导入审计中记录提交通道、OpenAPI 连接 ID、`User-Agent` 和客户端名称及版本；请如实填写 `producer.platform` 和 `producer.version`。

采集导入（含浏览器导入 `source_kind=scan` 文件）在缺少命盘标记或目标时，按图鉴归一后的实际词条匹配旧命盘，保留旧顺序及未覆盖的旧盘。无法可靠匹配时，仅跳过命盘分区并返回 `review`，`warnings` 包含 `disc_alignment_requires_review`（`field=disc_loadouts`）和具体原因；其他可靠分区仍可保存。此保护不受 `confirm_review=true` 绕过。非采集备份恢复和手动 PATCH 保持原有数组顺序语义。详细规则见后端 [命盘目标与采集对齐说明](https://github.com/MrSnake0208/YuanHub/blob/main/backend/docs/operator-disc-targets.md)。

## JWT 完整备份与恢复

要求普通 JWT、账号归属和当前 Beta 资格。完整备份使用 V5，服务端 export 默认仍为 V2。

| 方法与路径 | 参数 / 请求 | 成功响应 |
|---|---|---|
| `GET /v1/operator/export` | `account_id` 或 `scope=all`；`version=2|3|4|5` | 原始所选版本 JSON |
| `POST /v1/operator/import/preview` | 原始 V3/V4/V5 或下述包装 | `ApiResult.data` 预览 |
| `POST /v1/operator/import` | 旧 V2，或原始/包装 V3/V4/V5 | `ApiResult.data` 提交结果 |

```json
{
  "document": "REPLACE_WITH_V5_DOCUMENT_OBJECT",
  "account_mapping": {"SOURCE_ACCOUNT_ID":"REPLACE_WITH_OWNED_ACCOUNT_ID"},
  "confirm_review": false
}
```

这是包装结构示意，`document` 实际必须是对象，不能直接发送占位字符串。映射目标必须归当前用户，复核后才使用 `confirm_review=true`。密探 preview/commit 不使用招募协议的 `preview_token`。

```bash
curl --fail-with-body -H 'Authorization: Bearer REPLACE_WITH_USER_JWT' \
  --get --data-urlencode 'account_id=REPLACE_WITH_OWNED_ACCOUNT_ID' \
  --data-urlencode 'version=5' "$BASE_URL/v1/operator/export" -o operator-v5.json
```

## 错误

401 凭据无效；403 Scope/Beta/账号边界；404 账号不存在；409 幂等或 revision 冲突；422 结构、目录、账号映射、化极/突破/分区语义错误。查看领域 `error.code`、`operator_id`、`field_path`，并检查返回项的 rejected/review/partial 状态。完整快照可能重置未列出客观或主观内容，绝不能用残缺采集伪装完整备份。

## 站内面板共建

`/operator?contribute=1` 打开面板共建，`contribute=<密探 ID>&contribute_game=<游戏>&item=<目标 ID>` 可定位目标。指定的密探已移出名单时，页面提示并回到未选中密探的总览。提交前校对 URL 中的游戏、密探和目标。窗口在切换路由或浏览器窗口重新获得焦点时刷新。倒计时和收集日期按北京时间显示，最后收集日取截止时刻前 1 毫秒所在的日期。推荐项和投稿的养成快照读取「我的密探」当前游戏账号的记录。

面板共建使用 `/v1/operator/panel-contribution` 下的站内 JWT 接口，沿用密探名册的 Beta 准入。总览的 `upload_mode` 为 `cos` 时，浏览器经 `/submissions/uploads` 获取签名，用不带站内凭据的 PUT 直传 COS，再用 `/submissions/direct` 提交 `uploaded_assets`。`server` 模式走 multipart。同一批失败重试时保留图片、目标及请求 ID，PUT 失败后重试会申请新签名。增删或替换草稿图片后，下一次提交生成新的请求 ID。站务以 `panel_contribution:manage` 管理征集名单、手动进度和核对队列。接口、字段和权限见[后端面板共建契约](https://github.com/MrSnake0208/YuanHub/blob/main/backend/docs/operator-panel-rules.md#面板共建-api)。

投稿人和站务看图时先请求 `/submissions/{id}/images/{index}/url`。有签名 URL 时直接交给 `<img>`，图片加载失败会重新取一次签名。URL 为空时通过授权接口读取本地图片。回执在活动结束后仍可从直达链接打开。

完整清单共 125 项，由等级 100 项、突破 9 项和修为 16 项组成。玩家拍图前卸下主辅星，每次提交等级（`level`）、修为（`xiuwei`）、星级（`star`）、漆园蝶（`oddity`）各一张。修为目标默认留空修为截图，其余目标默认留空等级截图。工作台将该类排在第一位，其余三类分别从本人同一游戏、同一密探最近含该类截图的投稿沿用，可删除或替换。站务可从同批截图勾选多个实际对应的目标。

总览接口中的 `operators[].reusable_images` 提供各类可沿用来源。`operators[].latest_submissions` 从本人同一游戏、同一密探的未撤回投稿中按直接投稿目标取最新一份，每项包含 `target_id`、`status` 和 `suggested_ids`，按投稿时间和 ID 降序排列。格子优先显示已确认进度，其余按覆盖该格子的第一条投稿摘要计算状态和是否可交。`my_submissions` 提供总数 `total`、待核对数 `pending` 和最近一份仍需补拍的回执 `latest_reshoot`。仅当目标仍在征集名单内、尚未确认且本人随后没有覆盖该目标的未撤回投稿时，此回执才用于页头提醒。`GET /submissions?page=…` 分页用于浏览历史，仍可查看已撤回回执。

`POST /submissions/{id}/withdraw` 撤回本人的待核对投稿，返回 `status: "withdrawn"` 和 `withdrawn_at`。投稿保留在历史中，撤回后排除出审核队列、总览目标状态和可沿用来源。

`reused_images` 为可选的 `{ kind, submission_id, index }` 对象数组，四类均可沿用，每类最多一张。`index` 是来源投稿中从 0 开始且类别匹配的下标。`image_kinds` 按顺序描述本次上传的 `images` 或 `uploaded_assets`。沿用与新传合计恰好四张、每类一张，且至少新传一张。浏览器将新截图优化为 WebP，长边最长 2560 像素，目标约 400 KiB，硬上限 3 MiB。回执中的 `image_kinds` 和布尔数组 `image_reused` 与读图下标对齐，沿用在前，新上传在后。旧 `panel` 或未标类别的截图按 `level` 返回和显示，保留原下标和张数。

客户端随投稿附上 `cultivation` 快照，无记录时为 `{}`。`level`、`elite`、`stage`、`level_breakthrough_stage`、`awakened`、`oddity_attack`（攻击蝶）和 `oddity_hp`（生命蝶）均可省略或给 null。两个蝶值均为非负整数，上限为 `2147483647`。站务按截图校正养成，点击「重算参考值」时将该对象作为 `POST /reviews/{id}/reference` 的请求体。接口只读，返回 `hp` 和 `attack`，没有可用参考时省略 `data`。缺失的蝶值按 0 处理，原快照缺值时审核摘要显示「蝶未填」。采用投稿时，`PUT /admin/reviews/{id}` 可带校正的 `cultivation`。

站务的化极星级、节点通过 `(星级 - 1) × 6 + 节点 + 1` 转为 `stage`。待核对时，已确认的对应项在格子中禁选。如果这份投稿的 `suggested_ids` 和 `target_id` 合并去重后都在 `confirmed_ids` 中，可直接点「仅复核」。客户端向 `PUT /admin/reviews/{id}` 传 `decision: "duplicate"` 和空 `target_ids`，服务端用投稿的 `target_id` 记录复核。

核对写入返回 409 时，客户端刷新队列，保留队列滚动位置并切到下一份待核对投稿。总览返回 `can_manage: false` 时关闭放大图并退出站务视图。

投稿校验失败时，从 `ApiResult` 的 `status_code: 400` 和 `message` 读取错误。选定目标已从名单移除时，`status_code` 为 409，按提示刷新。

## 站内登录面板计算

`POST /v1/operator/panel/preview` 和 `/current` 使用站内 JWT 并沿用 Beta 准入，无需管理员角色。前者接收本人账号、密探养成和本人星石实例草稿；后者最多 100 个不同密探 ID。面板计算由后端执行，客户端不提供系数，结果包含攻击/生命、状态、原因、缺失字段和规则版本。公开分享只向已登录的查看者返回已授权条目的自动计算结果；匿名查看只显示手填或采集值。

自动计算仅支持橙色星石。配装含非橙色星石时，`status` 为 `incomplete`，`reason` 为 `quality_unsupported`，`missing_fields` 指向对应槽位（如 `loadout.main1`）。已登录的分享查看者会收到相同的计算结果。

整十级有两档合法突破而记录缺失时，面板按未突破估算，不写回养成。结果仍为 `calculated`，额外返回 `assumed_fields`（例如 `["level_breakthrough_stage","loadout.main1"]`）；无估算时省略。

### 觉醒默认值

觉醒是五星后的可选阶段。面板请求中 `huaji.awakened` 省略、null 或 false 均按未觉醒计算；只有 true 叠加觉醒加成。前端仅在五星显示可选开关，默认关闭，不要求用户确认未觉醒。普通 stage25 和 SP 的第5星对应同一前置阶段。

已确认觉醒（含旧 starLevel31）的有效阶段为五星；前端降星会清除觉醒，后端拒绝明确的低星+觉醒组合。PATCH 省略字段仍表示保留已有记录，不能据此清除已经保存的觉醒。此次不需要重导私有规则或迁移用户数据库。

## 连接码面板计算

发送 `Authorization: Bearer <OPENAPI_TOKEN>`，需要 `operator:panel:read` 及当前 Beta 准入。YuanAssist 预设须由本人确认，旧连接请核对实际权限。账号由连接码确定，请求体不得含 `account_id`（即使为 `null`），否则返回 HTTP 400 `invalid`。

| 接口 | JSON 请求 | 成功 `data` | 每个连接码的限额 |
|---|---|---|---|
| `POST /open-api/operator/panel/current` | `{"operator_ids":["char_001_yangxiu"]}`，1–100 个不同密探 ID | 密探 ID 到面板结果的映射 | 20 次 / 60 秒 |
| `POST /open-api/operator/panel/preview` | 与[站内预览请求](https://github.com/MrSnake0208/YuanHub/blob/main/backend/docs/operator-panel-rules.md#登录计算-api)相同，移除 `account_id` | 单个面板结果 | 60 次 / 60 秒 |

两者只计算、不保存；结果与站内接口一致，成功响应带 `Cache-Control: no-store`。无效凭据返回 401，缺少权限返回 403；面板字段不符合既有计算规则时返回 422。超限返回 429 及 `Retry-After`。泰山府镇守搜索仅在站内开放。

## 独立作业匹配连接（多子账号，只读）

个人中心「应用与数据连接 → MaaYuan 作业匹配」卡片可添加独立连接；已有连接可直接复制连接码、访问作业站或停止连接。复制失败时提供手动复制，首次加载失败时可重新加载。每个用户只有一个有效连接码，重复创建返回原码；历史多个连接仅保留最早创建的码有效，其余新码失效，停止连接会一并删除历史重复记录，防止旧码重新生效。并发首次创建通过固定用户记录 ID 保证唯一。重新创建会更换公开连接编号。一个连接只读本人全部游戏子账号，包括以后新建或改过游戏的档案；与原有绑定单个账号的 OpenAPI Token 分开存储和鉴权，不能用于写入接口，也不能扩权。入口支持 `/user/profile?connect=operator-match`。

管理接口使用站内 JWT，所有响应 `Cache-Control: no-store`：

| 方法 / 路径 | 结果 |
| --- | --- |
| `POST /user/operator-match/connections` | 创建，返回 `connection_id`、`token`（`ymatch_` 前缀） |
| `GET /user/operator-match/connections` | 本人的连接列表，仅 `connection_id`、`created_at` |
| `GET /user/operator-match/connections/{id}/secret` | 主动获取本人连接码 |
| `DELETE /user/operator-match/connections/{id}` | 立即撤销，不删除账号或档案 |

外部调用使用 `Authorization: Bearer <作业匹配连接码>`，沿用 `ApiResult` / snake_case：

| 方法 / 路径 | data |
| --- | --- |
| `GET /open-api/operator-match/accounts` | `{connection_id, accounts: [{id, name, game}]}` |
| `GET /open-api/operator-match/accounts/{accountId}/roster` | `{version: 1, connection_id, account, updated_at, operators}` |

每次请求重新校验连接与 Beta 资格，档案读取额外校验 `(userId, accountId)`。不保存「当前所选账号」，新增子账号无需换连接码；已删除、他人的账号一律 404。原有单账号 Token 不接受为匹配连接。

`operators` 按密探稳定 ID 索引，每项包含：`owned`、`level`、`elite`、`stars`、`panel`、`discs`（各套实际命盘的名称数组）、`main_stars`、`assist_stars`（当前佩戴名称，保留重复）。

- 化极由 YuanHub 现有 canonical 规则解析普通/SP/旧 31 等记录，再投影整星；未知保留 null。等级未知不当 0，已记录的修为 0 保留。
- `OperatorService.current` 合并 `*` / `universal` 和游戏专属记录，返回账号的实际游戏。命盘只取实际 `discs`，不读取目标配置，不拼盘。
- 星石从当前背包实例与佩戴槽位解析，仅 generation 一致时投影；不导出完整背包或目标。缺失佩戴无法证明满足要求。
- `panel` 返回 `status/attack/hp/reason`；已授权连接可读取其所属账号的计算结果，只有计算服务返回 `calculated` 才有数值。有 `assumed_fields` 时，数值为按未突破估算。配装含非橙色星石时返回 `incomplete / quality_unsupported`。缺规则或缺输入不回退为零，也不使用可能过期的扫描/手动面板，不导出计算系数。
- 撤销阻止后续服务器读取，不能远程抹除接入方已缓存的副本。作业站提供「断开并清除本地档案」。

部署顺序：YuanHub 后端 → Share 后端 → 两站前端。生产默认上游 `https://api-hub.maayuan.com`；Share 服务端受控配置 `yuanhub.matcher.base-url` 可指定本地开发上游，客户端不能指定目标 URL。YuanHub 前端 `VITE_SHARE_URL` 仅控制打开作业站的链接。


### 密探匹配导入的兼容字段

roster 继续使用 `version: 1`，旧字段含义不变；每个密探增补：

- `disc_loadouts: [{id, name, discs: string[]}]`：命盘方案标识、名称与实际词条，不输出目标命盘；接入方选择一套后导入，不能跨方案拼接。
- `star_slots: {main1, main2, main3, support1, support2, support3} | null`：固定六槽，值为当前佩戴名称或空槽 `null`，允许同名星石。没有该密探佩戴记录、背包与佩戴 generation 不一致、或实例无法解析时整个字段为 `null`；不得将其解释为空装备。

这两个字段复用既有只读养成授权。攻击/生命仍要求连接归属校验通过且结果为 `calculated`，不回退到扫描或手填数值。接入方需在导入前展示缺失字段，导入为一次快照复制，不回写 YuanHub。旧接入方可忽略新增字段；新版分享站读取旧响应时可使用原 `discs`，但不能从 `main_stars` / `assist_stars` 推测空槽位置。

## 储备方案自动刷历练

自动刷历练仅向平台管理员和超级管理员预览。连接码须同时具备「按储备方案自动刷历练」`operator:training-run:write` 和「库存数据写入」`inventory:write`。刷取接口校验前者和连接码所有者的当前管理员权限，奖励导入接口校验后者。通过 `GET /open-api/operator/training-run` 读取绑定账号计划，在 `POST /open-api/operator/training-run/batches` 领取 1–6 次同层历练，最后向 `PUT /open-api/operator/training-run/batches/{execution_id}/result` 上报实际次数。结果未知时上报 uncertain 并等待玩家在储备页面确认。奖励走已有库存导入，固定使用 `myshare:<execution_id>`。字段、错误处理及重试规则见[完整执行计划契约](https://github.com/MrSnake0208/YuanHub/blob/main/backend/docs/operator-training-run.md)。


### 单次派发

网页新建刷取计划时可通过 `connection_id` 选择具备执行权限的普通连接。绑定后仅该连接可用 `POST /open-api/v2/operator/training-run/dispatch` 领取，传唯一 `Idempotency-Key`，每次只派一项一次。成功正文仅含 `group_id`、`stage_level`、`ticket`。重复领取不会重发指令。丢包时由本人核对。

30 分钟内以同一连接向 `POST /open-api/v2/operator/training-run/result` 提交 `{ticket,status,actual_runs}`。完成传 `completed` 和 1，未开始或不确定传 `not_started` 或 `uncertain` 和 0。成功 204、业务失败 422，均为空体。不确定时必须由本人核对。关闭领取后仍可结算已领批次，关闭普通连接后只允许网页收尾。奖励入库另需上传权限。

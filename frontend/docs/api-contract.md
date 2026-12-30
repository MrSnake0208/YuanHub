# YuanHub 前端 API 契约

本文包含站内和管理员接口。第三方应用接入见[公开 API 参考](./developers/api.md)。
> 后端继续演进后，以源码与 Swagger 为最终依据，并同步更新本文顶部 commit。

## 1. 基础约定

### 1.1 地址与调试

- 后端本地地址：`http://localhost:8080`，无 context-path。
- 前端通过 `YuanHub/.env` 中的 `VITE_API_BASE` 配置 API 地址；未配置时使用当前站点地址。
- Swagger UI：`http://localhost:8080/swagger-ui/index.html`。
- OpenAPI JSON：`http://localhost:8080/v3/api-docs`。
- `SHARE_CORS_ALLOWED_ORIGIN_PATTERNS` 从配置读取允许的来源，开发默认 `*`。生产应逐一配置已核实的网页来源。

### 1.2 JSON、时间与字段命名

- 普通请求使用 `Content-Type: application/json`；头像和反馈附件上传使用 `multipart/form-data`。
- Jackson 全局采用 `SNAKE_CASE`，普通请求和响应字段使用 `snake_case`。
- 示例中 `<RFC3339>` 表示带时区的时间戳，`YYYY-MM-DD` 表示日历日期。调用前请替换为实际值。
- `Instant` 响应通常为 UTC；查询参数 `from`、`to` 接受带时区的 RFC 3339 时间。
- 密探 v3 交换文档严格使用 [`operator-growth-exchange-v3.schema.json`](./schemas/operator-growth-exchange-v3.schema.json) 中的字段名。
- 少量历史 DTO 有显式字段名，不遵循全局转换：
  - 密探 v2 导入 entry 使用 `subProf`、`starLevel`、`starStones`；
  - 管理端目录写请求使用 `subProf`、`starStones`、`spOf`，`specialOddityName` 与 `special_oddity_name` 均可读取；
  - 对应响应仍按全局规则输出 `sub_prof`、`star_level`、`star_stones`、`sp_of`。

### 1.3 响应与错误

普通成功响应包装：

```json
{
  "status_code": 200,
  "data": {}
}
```

普通业务失败包装：

```json
{
  "status_code": 400,
  "message": "错误提示"
}
```

库存、统一账号、密探及其 OpenAPI 的领域错误使用同一 envelope；库存/账号可带 `record_id`、`entry_id`，密探还可带 `operator_id`、`field_path`，无值字段可能省略：

```json
{
  "error": {
    "code": "schema_validation_failed",
    "message": "错误说明",
    "record_id": null,
    "entry_id": null,
    "operator_id": null,
    "field_path": null
  }
}
```

注意：

- 前端必须优先以 `status_code` 判断普通包装的业务成功，不能只看 `response.ok`。用户、帖子、账房等传统端点的业务失败可能仍是 HTTP 200，但响应体 `status_code != 200`。
- 库存、账号、密探和 OpenAPI Token 的专用异常处理通常会让 HTTP 状态与错误状态一致。
- 未认证访问 `/v1/inventory/**` 返回 HTTP 401 的库存错误包装；其他 JWT 端点通常返回 HTTP 401 的普通包装。
- 库存和密探导出直接返回交换文档，不套 `ApiResult`。
- SSE 返回 `text/event-stream`，不套 JSON 包装。

常见领域状态码：

| HTTP | 含义 |
|---|---|
| 400 | JSON 无效或传统端点参数/业务校验失败 |
| 401 | JWT/OpenAPI Token 缺失、无效或过期 |
| 403 | 权限不足、账号映射越权 |
| 404 | 账号、记录、密探、关卡、Token 或方案不存在；部分越权查询也统一返回 404 |
| 409 | 幂等键冲突、revision 冲突、关卡业务键冲突、重复记录内容冲突、资源上限 |
| 422 | 库存/密探/关卡 Schema、字段语义或查询参数校验失败 |
| 429 | OpenAPI Token 或账房方案数量达到上限等限额错误 |

### 1.4 认证类型

#### 登录 JWT

请求头：

```http
Authorization: Bearer <access-token>
```

- access token 有效期：21600 秒（6 小时）。
- refresh token 有效期：604800 秒（7 天）。
- refresh token 签发后 5 分钟内刷新会复用原 refresh token，否则轮换。弱网重试可取回已签发的后继凭据。已有登录下次刷新时自动升级，改密撤销各设备旧会话。
- `/user/login`、`/user/register`、`/user/sendRegistrationToken` 和 `/user/registration/*` 以匿名方式调用，不携带 JWT。
- 网页仅对绑定本人身份的普通连接、匹配连接、集成令牌三个只读列表，在同一登录会话内遇到 401 时尝试静默续期一次。这些列表不缓存。取密钥、改权限、停止连接、联动任务、调阅联系信息及账号选择不因 401 自动重放。

#### 第三方 OpenAPI Token

请求头格式相同，但 token 来自 `POST /user/open-api/token`：

```http
Authorization: Bearer <open-api-token>
```

- OpenAPI Token 绑定一个统一子账号，由 scopes 控制能力。
- Token 当前无自动过期时间，删除 Token 或删除绑定账号时立即撤销。
- 每个子账号最多 5 个 OpenAPI Token。
- OpenAPI 数据接口不能使用普通 JWT 代替 OpenAPI Token。

### 1.5 公开接口

无需 JWT 的主要接口：

- `GET /`、`GET /version`
- 用户登录、注册、验证码、密码重置、刷新和持 refresh token 登出。跨账号查公开资料另受 `crossUserVisibility` 控制
- `GET /v1/public/documents`、公开文档正文与 `POST /user/registration/*` 的注册流程
- `GET /hub/post/**`
- `GET /v1/inventory/catalog`
- `GET /v1/operator/catalog`
- `GET /v1/level/catalog`、`GET /v1/level/catalog/{levelKey}`
- `GET /v1/changelog`
- `GET /avatar/**`
- `GET /user/open-api/permissions`
- `/open-api/**` 在 Spring Security 层公开，但控制器内部强制验证 OpenAPI Token

## 2. 用户接口（/user）

### 2.1 登录与注册

#### POST /user/login

匿名接口。

请求：

```json
{
  "email": "xx@example.com",
  "password": "password"
}
```

成功 `data`：

```json
{
  "token": "<access-token>",
  "valid_before": "<RFC3339>",
  "valid_after": "<RFC3339>",
  "refresh_token": "<refresh-token>",
  "refresh_token_valid_before": "<RFC3339>",
  "refresh_token_valid_after": "<RFC3339>",
  "user_info": {
    "id": "user-id",
    "user_name": "用户名",
    "activated": true,
    "following_count": 0,
    "fans_count": 0
  }
}
```

常见失败：401 `用户不存在或者密码错误`；401 `用户未启用`。

#### 文档与注册

网页先匿名读 `GET /v1/public/documents`。仅明确返回 `enabled=false` 时使用旧注册格式。失败或未识别的版本须重试读取，不能按未启用提交。已启用时返回生效的 `terms`、`privacy`、可能的 `upcoming`、已公开的 `history`、受理联系方式及执行时间。匿名 HTML 为 `/documents/S`、`/documents/P` 和追加 `/versions/{id}` 的历史页。JSON 正文为 `GET /v1/public/documents/{kind}/versions/{id}`。文档、申请和确认路径都不带查询参数。所有引用只在内存中使用，禁止写进 URL、持久缓存或日志。

1. 仅新注册在发码前展示隐私说明和全文链接，由用户主动声明已满 18 周岁。匿名 `POST /user/registration/start` 不传个人信息，返回 `flow`、只读的 `lookup`、`notice` 与 `expires_at`。核对显示版本后 `POST /user/registration/display` 提交 `{flow,notice}`，返回 `{terms,privacy,receipt}`。
2. `POST /user/sendRegistrationToken` 提交 `{email,confirmation}`。`confirmation` 包含 `flow`、上述展示回执 `notice`、`adult:true`、从 0 开始的 `generation` 和客户端随机生成的 `request_id`（16 至 80 个英数字、下划线或连字符）。同一次受理保留请求编号，成功后将代次加一。60 秒内另行发码返回 429。相同申请、代次和请求编号的重试只返回上次受理结果。邮箱是否已注册不改变受理回复。
3. `POST /user/register` 使用下表所列基础字段，附 `confirmation`，其中代次为最近已受理值，使用新的请求编号并明确 `accept_terms:true`。年龄与协议两项均不预选。隐私说明没有第三个勾选框。邮箱、申请、发码代次和用途共同限定验证码，验证码有效期 600 秒，成功或错满 5 次后失效。
4. 申请 15 分钟有效。换邮箱时 `POST /user/registration/cancel` 提交 `{flow}` 并清除旧验证码和选择。创建结果不确定时仅 `POST /user/registration/result` 提交 `{lookup}`。状态为 `completed`、`not_confirmed`、`expired` 或 `unknown`，只在 `completed` 时进入登录。回执查询最长保留至申请开始后 24 小时，不自动重放注册。

| 注册基础字段 | 约束 |
|---|---|
| `email` | 接收验证码的邮箱 |
| `user_name` | 4 至 24 个字符 |
| `password` | 8 至 32 个字符 |
| `registration_token` | 本次验证码 |

成功 `data` 为 `MaaUserInfo`。未接入文档的旧实例发码只传 `email`，注册只传四个基础字段，60 秒内合并投递。禁发邮件时不会将验证码或邮箱写入日志。

#### 存量账号与后续选择

- 本人 JWT 读 `GET /user/choices`。迁入前仍有效的账号可返回 `continuing=true`，不等于 `accepted` 或 `adult`。沿用原范围无需提交确认。未撤回且代次不变的普通更正也不重复要求。只有 `restricted=true` 才暂停普通云端使用。`review` 仅影响列出的用途，反馈不附加设备信息时仍可提交文字。
- 需要查看变更时先 `POST /user/notice/start` 提交 `{upcoming:false}`，预告版用 `true`。展示对应说明后 `POST /user/notice/display` 原样提交 `{terms,privacy,challenge}`。回执绑定本人当前会话和版本，15 分钟内有效。
- 只有用途说明变化时，由本人点击「查看用途更新」。页面显示变更后按下述协议提交 `action=notice_displayed` 和展示回执 `notice`，不得夹带 `adult` 或 `accept_terms`。它只登记说明展示，不写入协议接受、年龄声明或业务授权。仅打开个人页不会提交记录。
- `POST /user/choices/decisions` 在 `If-Match` 原样携带上次响应的 `version`，包括引号。正文 `{action,request_id}`。当前版 `confirm` 附展示回执 `notice`，按需附 `adult:true` 和 `accept_terms:true`。预告版 `accept_upcoming` 需要对应回执和 `accept_terms:true`。`cancel_upcoming`、`withdraw` 和 `underage` 无需再次展示或接受。
- 409 表示条件、版本或选择变化，先刷新对应记录。422 表示提交条件不满足。服务无法核实状态时返回 503。不要自动替玩家补选、跨会话重试或用旧接口扩大授权。撤回后仍可停止工具和撤销分享。文档及部署约束见[文档发布包](../../backend/deploy/document-bundle.md)。

### 2.2 密码与 Token

| 方法与路径 | 认证 | 请求 | 成功 data |
|---|---|---|---|
| `POST /user/password/reset_request` | 公开 | `{email}` | 无业务数据 |
| `POST /user/password/reset` | 公开 | `{email,active_code,password}` | 无业务数据 |
| `POST /user/refresh` | 公开 | `{refresh_token}` | 与登录成功相同 |
| `POST /user/logout` | 当前 refresh token，建议同时携带当前 access token | `{refresh_token}` | 撤销本设备会话 |
| `POST /user/update/password` | JWT | `{original_password,new_password}` | 无业务数据 |

补充规则：

- 邮箱不存在或重置验证码无效均返回 401。注册、重置与注销校验共享邮箱预算，每 120 秒最多 16 次；登录另计，成功后清除该邮箱的登录计数。超限返回 429 和 Retry-After。
- `new_password` 长度 8..32。
- 当前密码错误、缺少原密码或 10 分钟内修改过于频繁均返回业务错误。

### 2.3 用户信息

| 方法与路径 | 认证 | 参数/请求 | 成功 data |
|---|---|---|---|
| `GET /user/info` | `crossUserVisibility` 开启时公开 | query `userId` | `MaaUserInfo` |
| `GET /user/search` | JWT 且 `crossUserVisibility` 开启 | query `userName,page=1,size=10` | `MaaUserInfo[]` |
| `POST /user/update/info` | JWT | `{user_name}` | 无业务数据 |

- 搜索按字面量匹配已激活用户，关键词 2..48 个字符，page ≥ 1，size 为 1..50。
- 用户名长度 4..24；重名返回 400 `用户名已存在,请重新取个名字吧`。

关闭 `crossUserVisibility` 后，即使查询本人 ID，普通资料和搜索也不可用。本人私有资料、获权站务处理与持码查看各自校验。反馈继续支持本人提交和获权处理，禁止发布、更新公开状态和合并涉及公开工单的记录。可按权限取消公开。历史记录不批量改写。

### 2.4 自助注销 YuanHub 账号

以下接口仅 Rust 服务支持。使用本人 JWT，无需内测资格，不带查询参数。成功结果在 `ApiResult.data` 中，时间为 UTC RFC3339。

| 方法与路径 | 请求 | 成功 data |
|---|---|---|
| `GET /user/closure` | 无 | `state` 为 `open` 或 `cooling`，另含 `email_masked`、`accounts:[{name,game}]`、`share_count`、`connection_count`。冷静期附 `requested_at` 和 `deadline`，两个计数均为 0 |
| `POST /user/closure/code` | 无 | `{}`。只发往账号绑定邮箱，60 秒内重复申请返回 429。SES 未配置注销验证码模板时返回 HTTP 503 和 `error.code=closure_mail_unavailable`，提示「注销邮件暂未开通，请联系站务」，不占用限发时间 |
| `POST /user/closure` | `{password,code}` | `{state:"cooling",requested_at,deadline}`。先验密码，再核销六位注销专用邮箱码 |
| `DELETE /user/closure` | 无 | `{state:"open"}`。截止前可直接撤销，已撤销可重复调用 |

有管理角色或反馈处理授权时，查询附 `blocked_reason:"admin_role"`，发码和申请返回 HTTP 409 和 `data.blocked_reason`，需先移除权限。申请成功后所有旧会话失效，分享码、普通连接码、作业匹配连接和集成令牌永久撤销。取消注销后需自行重新创建。

冷静期固定 72 小时。重新登录和刷新仅在冷静期内附加 `data.closure_deadline`。登录后仅能查询和撤销注销、刷新、登出及匿名使用公开接口（含找回密码），其余受保护接口返回 HTTP 403 和 `error.code=account_closing`。到达截止时间即不能登录、刷新或撤销。清理完成后邮箱释放，同邮箱重新注册会分配新 ID。

## 3. 统一子账号（/v1/accounts）

> 一个子账号代表一个游戏账号，库存、密探、特别关注、养成目标和 OpenAPI Token 共用。

所有 CRUD 与 SSE 均需 JWT。

| 方法与路径 | 请求 | 成功 data |
|---|---|---|
| `POST /v1/accounts` | `{name,game?}` | 账号对象 |
| `GET /v1/accounts` | 无 | 账号对象数组，按创建时间升序 |
| `PATCH /v1/accounts/{accountId}` | `{name?,game?,operator_panel_auto_fill?}`，此处 game 只能保持当前值 | 更新后的账号对象 |
| `POST /v1/accounts/{accountId}/game-check` | `{name?,game}`，提交拟保存值 | 当前 `name,game` 与 `requires_revocation,version,revocation_version` |
| `PATCH /v1/accounts/{accountId}/game` | 同预判输入，`If-Match` 带最新 `version` | 更新后的账号对象 |
| `DELETE /v1/accounts/{accountId}` | 无 | `true` |
| `GET /v1/accounts/{accountId}/events` | `Accept: text/event-stream` | SSE 流 |

账号对象：

```json
{
  "id": "acc_0123456789abcdef0123456789abcdef",
  "name": "大号",
  "game": "代号鸢",
  "operator_panel_auto_fill": true,
  "created_at": "<RFC3339>",
  "updated_at": "<RFC3339>"
}
```

规则：

- `name` 长度 1..64、不可为空白。同一用户在不同游戏可使用同名账号；创建、改名或更换所属游戏时，若目标游戏内已有同名账号，返回 409 `account_name_conflict`。
- `game` 只允许 `代号鸢`、`如鸢`；创建时缺省为 `代号鸢`。
- PATCH 至少提供一个字段。更改所属游戏先预判重名、已有业务记录、未结批次和单档连接。有残余授权时由本人单独确认撤销，向账号分享 v2 发送 DELETE，版本取 `revocation_version`。撤销成功后另点保存，重新预判再改游戏。变更输入需重查，超时不自动重放。
- `operator_panel_auto_fill` 是每个游戏账号独立的面板自动补全设置，新账号与缺少该字段的旧账号均默认 `true`；PATCH 缺失或 `null` 保留原设置，`false` 明确关闭。改名、切换账号与密探导入不会重置此设置；它不属于密探 JSON 备份。页面入口为密探页「更多 → 自动补全面板」。
- 每个用户最多 10 个子账号，超限为 409 `account_limit_reached`。
- 删除账号会级联删除库存、密探、特别关注、标注、目标及全部绑定 Token，不可恢复。
- 账号不存在或不属于当前用户统一返回 404 `account_not_found`。

### 3.1 账号 SSE

浏览器原生 `EventSource` 不能设置 Authorization，前端使用带 JWT header 的 `fetch` 读取流。连接不补发历史事件；服务端约每 15 秒发送 keepalive comment，并在首次连接建议 3000ms 重连。

当前事件名：

#### operator_scan_import

由 OpenAPI 密探自动采集 commit 产生：

```json
{
  "event_id": "uuid",
  "account_id": "acc_xxx",
  "operator_id": "char_001_yangxiu",
  "record_id": "scanner:record-id",
  "status": "accepted",
  "revision": 2,
  "stale": false,
  "observed_status": "valid",
  "warnings": [],
  "blocking_errors": [],
  "occurred_at": "<RFC3339>"
}
```

#### inventory_import

由 OpenAPI 库存导入产生；`records[].acquisition_channel` 已包含在最新事件中：

```json
{
  "event_id": "uuid",
  "account_id": "acc_xxx",
  "accepted": 1,
  "duplicates": 0,
  "history_only": 0,
  "superseded": 0,
  "records": [{
    "record_id": "producer:record-id",
    "record_type": "reward_delta",
    "entity_type": "item",
    "acquisition_channel": "派遣-洛阳",
    "entries": [{"id":"baijinbi","count":20}]
  }],
  "occurred_at": "<RFC3339>"
}
```

#### operator-upgrade

由快捷提升 execute 成功产生：

```json
{
  "account_id": "acc_xxx",
  "transaction_id": "transaction-id",
  "operator_id": "char_001_yangxiu",
  "dimension": "level",
  "from": 80,
  "to": 90,
  "consumed": [],
  "operator_revision": 3,
  "inventory_revision": 8,
  "occurred_at": "<RFC3339>"
}
```

## 4. 库存接口（/v1/inventory，交换协议 v2）

> 面向第三方开发者的交换规范、Schema 和可复制示例统一见 [`exchange-specs/`](./exchange-specs/README.md)。

除 catalog 外均需 JWT；`user_id` 由 JWT 确定，私有查询必须传 `account_id`。

### 4.1 查询、导入与导出

| 方法与路径 | 参数/请求 | 成功 data/响应 |
|---|---|---|
| `GET /v1/inventory/catalog` | 无，公开 | `{format,version,catalog_version,entities}` |
| `POST /v1/inventory/import` | 完整库存交换文档 v2 | `{accepted,duplicates,history_only,superseded,warnings}` |
| `GET /v1/inventory/current` | `account_id` 必填；`entity_type=item\|agent` 可选 | 当前库存数组 |
| `GET /v1/inventory/item-summary` | `account_id` 必填 | `{inventory_kind_count,inventory_recorded,inventory_has_full_baseline,key_resources}` |
| `GET /v1/inventory/draw-resources` | `account_id` 必填，`agent_ids` 可选（逗号分隔） | `{account_id,game,inventory_revision,balances,earliest_backfill_at}`；传密探 ID 时只返回所选心纸的余额和补录边界 |
| `POST /v1/inventory/draw-resources` | `{account_id,game,operation_id,expected_inventory_revision,action,channel}`；道具用 `ticket_id`、`quantity`，密探心纸用 `entity_type: "agent"` 和 `entries`；可选 `occurred_at` | 单笔库存记录；获得为 `reward_delta`，使用与兑换为内部 `resource_delta` |
| `GET /v1/inventory/acquired` | `account_id,entity_type,from,to` 均必填 | 时段获得量，区间 `[from,to)` |
| `GET /v1/inventory/records` | `account_id` 必填；`entity_type,from,to,cursor,limit,kind,details` 可选 | `{items,next_cursor}` |
| `DELETE /v1/inventory/records/{recordId}` | query `account_id` | `true`，删除后重放剩余记录 |
| `GET /v1/inventory/export` | `account_id` 或 `scope=all`；`include,from,to` 可选 | 原始交换文档，无 ApiResult |

库存摘要的 `key_resources` 按物品 ID 返回已记录的非负数量，包含白金币 `baijinbi`、符传 `fuchuan`、天机符传 `tianjifuchuan` 和茱萸 `zhuyu`。白金币只计实际库存。缺少 `zhuyu` 时即使已有完整盘点也按未知处理。

库存记录的 `from` 含起点，`to` 不含终点；`kind=delta` 只返回非盘点流水。传 `details=true` 时，盘点返回上一条匹配盘点的 `previous_snapshot_at` 和各项的 `previous_count`。按账号、对象类型和非空盘点来源匹配；本次来源为空时不限制上一条的来源。上一条没有对应项时，`previous_count` 为空。

符传快捷记账规则与操作边界见[库存记账说明](./inventory-reward-recovery.md#符传快捷记账)。价格由服务端校验：两种符传常规均为200白金币/张，月卡商店仅普通符传1600白金币/10张。兑换扣币与增券在同一事务完成；`operation_id` 用于原样重试，库存版本过期返回409。内部 `resource_delta` 不接收交换导入，导出通过当前库存快照保留余额。

`action: "use"` 支持 `fuchuan`、`tianjifuchuan` 与 `baijinbi`。两种符传的 `channel` 固定为 `"use"`。白金币使用的 `channel` 填写用途（例如「兑换体力」），必须包含非空白内容且最多 64 字。该操作按 `quantity` 扣减白金币，记录的 `acquisition_channel` 为「白金币使用 · 用途」，其中用途会去掉首尾空白。同一 `operation_id` 更改用途会返回 409 `record_conflict`。`ticket_id: "baijinbi"` 仅适用于 `use`。

默认 `entity_type: "item"`。手动扣心纸传 `entity_type: "agent"`、`action: "use"` 和 `entries: [{id, quantity}]`（1–100 条、不重复），不用 `ticket_id` 和顶层 `quantity`。`channel` 填写 1–64 字用途。补录时间和完整字段说明见[站内抽卡资源记账](./developers/api-inventory.md#站内抽卡资源记账本人-jwt)。

`current` 单项：

```json
{
  "user_id": "user-id",
  "account_id": "acc_xxx",
  "entity_type": "item",
  "full_baseline_at": "<RFC3339>",
  "entries": {
    "baijinbi": {"count":100,"listed_baseline_at":null}
  },
  "updated_at": "<RFC3339>"
}
```

`acquired` 响应：

```json
{
  "account_id": "acc_xxx",
  "entity_type": "item",
  "from": "<RFC3339>",
  "to": "<RFC3339>",
  "acquired": {"baijinbi":120}
}
```

`records.items[]` 包含：

```json
{
  "account_id": "acc_xxx",
  "record_id": "producer:record-id",
  "record_type": "reward_delta",
  "entity_type": "item",
  "acquisition_channel": "派遣-洛阳",
  "stamina_cost": 20,
  "dispatch_hours": 2,
  "effective_at": "<RFC3339>",
  "received_at": "<RFC3339>",
  "stock_effect": "applied",
  "transaction_id": null,
  "entries": [{"id":"baijinbi","name":"白金币","count":20}]
}
```

- `limit` 默认为 50，范围 1..100。
- 记录按 `effective_at` 倒序，使用不透明 `next_cursor` 翻页。
- `include` 默认为 `current`，也可为 `current,rewards`；附带 rewards 时可用 `from/to` 限制区间。

#### 奖励截图诊断

`POST /v1/inventory/reward-screenshots/diagnostics?account_id=<子账号 ID>` 使用网站登录态，只接受本人子账号。要求 `thirdPartyConnections` 和 `diagnosticsIntake` 均开启，无需绑定第三方连接码。每张图一份 `multipart/form-data`，请求上限 2 MiB。先放 `manifest`（application/json，最多 64 KiB），再放一个 `files`（image/jpeg，最多 512 KiB）。不传原文件名。

```json
{
  "schema_version": 1,
  "event_id": "a185efca-029e-463b-85cc-cab6372fc8da",
  "occurred_at": "<RFC3339>",
  "feature": "reward_screenshot",
  "reward": {
    "version": "templates-v1",
    "source": "dispatch",
    "original": [1800, 1200],
    "crop": [300, 0, 1200, 1200],
    "size": [1200, 1200],
    "cells": [
      {"row": 0, "col": 1, "box": [260, 500, 120, 120], "code": "reward_count_changed", "score": 0.95, "entity_id": "example", "name": "示例道具", "count": 3, "final_count": 4}
    ]
  }
}
```

`event_id` 为 UUID，`occurred_at` 为 RFC 3339 时间。模板版本 `version` 最多 40 个字母、数字、点、下划线或连字符。`original` 和 `size` 分别为原图和 JPEG 宽高。`crop` 按原图像素标记游戏窗口，纵向保留全高。`box` 按上传 JPEG 像素标记问题格，两种框都按左、上、宽、高排列。JPEG 等比缩小或保留原尺寸，单边最多 4096 像素，最多 4194304 像素。

- `source` 为派遣 `dispatch` 或据点情报 `intel` 时，`cells` 含 1～64 个不重复的问题格。行列从 0 开始，最多 64 行，派遣 5 列、据点情报 4 列。`score` 为 0～1，识别数量 `count` 为正整数。
- `reward_unknown_heart` 表示心纸认不出，问题主体为 `heart`。`reward_unknown_item` 表示道具认不出，问题主体为 `item`。两者均可带读到的 `count`，不得带 `entity_id`、`name` 或 `final_count`。
- 两种数量问题均带识别对象 `entity_id` 和 `name`。`reward_count_blank` 不带 `count`，可带正整数 `final_count`。`reward_count_changed` 要求两者都有且不同，`final_count` 为非负整数。移除自动填入的整条奖励或仅保留原有手填量时记 0。同名多格全部移除时各记 0。切换来源自动移除、撤销截图和清空不触发此类上报。
- 整张没认出须由玩家逐张确认。此时 `source` 为 `unknown`，`crop` 为整图，`cells` 为空数组，`reward.failure` 为 `no-reward`、`too-small` 或 `decode-failed`。服务端归类为 `reward_unrecognized`。

成功直接返回 HTTP 200 和 `{status,event_id}`，状态为 `accepted`、`accepted_without_images` 或 `duplicate`。沿用诊断配额和重编码，图片保留 30 天，事件与清单保留 90 天。发送失败不影响入簿，不产生反馈工单或通知。

具有诊断管理权限的登录用户可用 `GET /v1/admin/maayuan-diagnostics/events?feature=reward_screenshot&pageSize=50` 读取事件。必填 `feature`，每页 1～100 条，默认 50。可选 `after`（RFC 3339，严格晚于此收件时间）或 `cursor`（上一页的 `next_cursor`），不可同时传。按收件时间和事件 ID 升序返回，`data` 含 `items[{id,created_at,summary}]`、`next_cursor` 和 `has_more`。处理完每个非空页后保存游标，空页保留上次游标。用同一前缀下的 `/events/{eventId}` 读取完整 `manifest.reward` 和图片引用，`/events/{eventId}/media/{assetId}` 读取私有图片。

集成令牌通过 `GET /open-api/maayuan-diagnostics/events` 使用相同的参数和分页结构。令牌须包含 `MAAYUAN` 和 `diagnostics:read`，且每次读取奖励截图时签发人仍是超级管理员。只有满足这些条件的令牌可用 `feature=reward_screenshot` 读取问题和事件列表，以及对应的问题详情、事件详情（含 `manifest.reward`）和图片。普通诊断令牌仍可读取三类 MaaYuan 事件。无奖励截图权限或无法核验超管身份时，指定该功能与指定无效功能的结果相同，按 ID 读取与不存在的结果相同。奖励截图不支持集成令牌写分析。

### 4.2 密探特别关注

| 方法与路径 | 参数 | 成功 data |
|---|---|---|
| `GET /v1/inventory/agent-favorites` | query `account_id` | `{account_id,agent_ids}` |
| `PUT /v1/inventory/agent-favorites/{agentId}` | query `account_id`，无 body | `{account_id,agent_id,favorite:true}` |
| `DELETE /v1/inventory/agent-favorites/{agentId}` | query `account_id`，无 body | `{account_id,agent_id,favorite:false}` |

- 三个接口只接受普通 JWT，不接受 OpenAPI Token，PUT/DELETE 幂等。
- `agent_ids` 去重并按完整 ID 升序返回，不代表发布顺序。
- 状态不进入库存的 current/acquired/records/export，也不进入库存交换档案；密探 v3 导出可另行包含 favorite。
- 常见错误：404 `account_not_found`；422 `invalid_agent_id`、`unknown_agent`。
- YuanHub 的库存页和密探页均已接入特别关注。

### 4.3 库存交换文档 v2

```json
{
  "format": "myshare-inventory-exchange",
  "version": 2,
  "exported_at": "<RFC3339>",
  "catalog_version": "catalog-demo",
  "producer": {"platform":"myshare","version":"5"},
  "accounts": [{"id":"acc_xxx","name":"大号"}],
  "records": [{
    "account_id": "acc_xxx",
    "record_id": "producer:record-id",
    "record_type": "reward_delta",
    "entity_type": "item",
    "acquisition_channel": "派遣-洛阳",
    "stamina_cost": 20,
    "effective_at": "<RFC3339>",
    "entries": [{"id":"baijinbi","name":"白金币","count":20}]
  }]
}
```

关键规则：

- 顶层不得携带 `user_id`；`records` 数量 1..1000。
- `record_type` 只允许 `reward_delta`、`stock_snapshot`。
- `entity_type` 只允许 `item`、`agent`。
- `stock_snapshot` 必须携带 `snapshot_scope=full|listed`；`reward_delta` 不携带该字段。
- `acquisition_channel` 可选，长度 1..64；推荐稳定值包括 `背包`、`据点情报`、`派遣` 及更细分的派遣渠道。
- 仅 `record_type=reward_delta` 且 `acquisition_channel` 包含“派遣”时可选填 `stamina_cost`，值为 0..2147483647 的整数。未填时请求、记录列表和导出均省略该字段。其他记录不得携带。
- 派遣奖励可选填合计时长 `dispatch_hours`，须为正整数且同时提供 `stamina_cost`，满足 `9 × dispatch_hours ≤ stamina_cost ≤ 10 × dispatch_hours`。未知时请求、列表和导出均省略，不能传 `null`。补记、修改数量和备份往返保留时长，同键重试须保持一致。先升级后端再升级前端。
- `reward_delta` 的 count 必须大于 0；快照 count 可为 0。
- 心纸手动库存使用 `record_type=stock_snapshot`、`entity_type=agent`。YuanHub 已通过库存页接入手动编辑。
- 新导入的 `agent` 条目必须属于目标账号的游戏版本；不匹配时整份文档返回 422 `agent_game_mismatch`。已接收的相同记录仍可幂等重传，既有历史记录不因账号改版自动删除。
- 库存页「操作历史」已接入手动奖励补录及 MaaY TXT / v2 JSON 奖励报告预览导入，复用 `POST /v1/inventory/import`；账号绑定、原始 ID 去重与重试说明见[库存奖励补录](./inventory-reward-recovery.md)。
- `full` 替换该账号对应实体类型的完整库存；`listed` 只覆盖列出的条目。
- 业务只信任 `id` 与 `count`；`name` 是展示冗余，不能通过库存文档修改公共目录。

## 5. 密探接口（/v1/operator）

除 catalog 外均需 JWT；领域错误为 `{error:{code,message,record_id?,entry_id?,operator_id?,field_path?}}`。

### 5.1 公共图鉴

#### GET /v1/operator/catalog

公开接口。成功 `data`：

```json
{
  "format": "myshare-operator-catalog",
  "version": 1,
  "catalog_version": "catalog-demo",
  "operators": [{
    "id": "char_001_yangxiu",
    "name": "杨修",
    "alias": null,
    "rarity": 5,
    "special_oddity_name": "免伤值",
    "oddity_schema": {
      "attack": {"name":"攻击力","max":500},
      "hp": {"name":"生命值","max":2600},
      "special": {"name":"免伤值","max":15}
    },
    "incomplete_fields": [],
    "prof": ["阳"],
    "sub_prof": [],
    "games": ["代号鸢","如鸢"],
    "discs": [],
    "sp_of": null,
    "avatar": "/avatar/char_001_yangxiu.webp"
  }]
}
```

- 公共图鉴不返回用户养成，也不返回目录 `star_stones` 模板。
- `avatar` 是相对路径，前端需拼接 API base URL。
- `xinzhiLink` 是可选的 HTTPS 心纸成品图。加载失败时使用 `xinzhi` 对应的透明 PNG 和品质底框，再失败则使用内置成品。
- `special_oddity_name` 可在存量迁移期为 null；此时 `incomplete_fields` 含 `special_oddity_name`。
- 奇闻稳定键始终为 `attack`、`hp`、`special`。上限：3 星 `300/1560/9`、4 星 `350/1820/11`、5 星 `500/2600/15`。

### 5.2 当前养成与记录

| 方法与路径 | 参数/请求 | 成功 data/响应 |
|---|---|---|
| `GET /v1/operator/current` | query `account_id` 必填，`game` 可选 | 当前养成数组 |
| `PATCH /v1/operator/current/{operatorId}` | query `account_id,game` 均必填；body 见下 | 更新后的 entry |
| `DELETE /v1/operator/current/{operatorId}` | query `account_id` 必填；仅允许公共图鉴已删除的 ID | `true`，清理当前账号各版本的旧养成并保留历史 |
| `GET /v1/operator/records` | `account_id` 必填；`game,from,to,cursor,limit` 可选 | `{items,next_cursor}` |
| `DELETE /v1/operator/records/{recordId}` | query `account_id` | `true`，删除后重放重建 |

密探记录按 `effective_at`、`record_id` 双降序排列。时间范围含 `from`、不含 `to`；未指定游戏时包含历史上没有 `game` 的记录。每次使用上一页返回的 `next_cursor` 并保持账号、游戏和日期条件一致，末页返回空游标。游标格式沿用旧版；若第一页来自发布前的版本且翻页处有多条相同时间的记录，重新从第一页读取才能保证同时间记录完整。无效游标返回 422。

当前养成 entry 主要字段：

```json
{
  "elite": 17,
  "star_level": 31,
  "level": 100,
  "discs": [],
  "star_stones": [],
  "disc_loadouts": [],
  "combat_stats": null,
  "revision": 3,
  "listed_baseline_at": null,
  "updated_at": "<RFC3339>"
}
```

PATCH 使用乐观锁，`expected_revision` 与 `reason` 必填：

```json
{
  "level": 100,
  "elite": 17,
  "star_level": 31,
  "disc_loadouts": [],
  "star_stones": [
    {"name":"攻击力","type":"main1","level":60}
  ],
  "combat_stats": {
    "manual_attack": 12000,
    "display_mode": {"attack":"manual"},
    "oddities": {"attack":{"current":500}}
  },
  "expected_revision": 2,
  "reason": "manual_correction"
}
```

- 可更新字段：`level`、`elite`、`star_level`、`disc_loadouts`、`star_stones`、`combat_stats`。
- `reason` 只允许 `manual_correction`、`local_migration`。
- `level` 范围 0..100，`elite` 范围 0..17。
- 普通密探 `star_level` 为 0..31；SP 密探为 0..5。
- `disc_loadouts` 最多两套；`star_stones` 是六槽完整替换，缺失保留，空数组清空。
- 六槽只允许 `main1..main3`、`assist1..assist3`。
- `combat_stats.display_mode.attack/hp` 各自支持 `null`（跟随账号）、`manual`（使用手填／采集）、`auto`（明确使用自动计算，不受账号补全开关影响）。内部字段缺失保留，显式 `null` 恢复跟随。跟随账号时逐项优先使用 `manual_*`，其次 `observed_*`；只有未录入且账号开启补全时才显示自动结果，`0` 视为已录入。自动计算暂不可用时保留录入值；切换来源、养成变化和账号开关均不覆盖或清除录入值。编辑中的来源选择与密探一起保存。
- 密探编辑器顶部面板按“生命在前、攻击在后”排列，桌面与手机一致；键盘焦点和读屏播报沿用同一顺序。
- `combat_stats.combat_input_signature` 及 `observed_inputs` 中的 `oddities_signature`、`equipped_star_stones_signature` 最多 256 字符。前端 PATCH 适配层将超长签名按 UTF-8 编码后计算 SHA-256，提交为 71 字符的 `sha256:<hex>`；短签名和本地完整配置指纹保持原样。优先使用浏览器 Web Crypto；HTTP 局域网访问等缺少 `crypto.subtle` 的环境使用等价的 JavaScript SHA-256 实现，化极、觉醒及面板观测保存仍可正常序列化。Web Crypto 已可用但执行失败时继续报错且不发出保存请求。
- entry 不存在时只允许 `expected_revision=0` 创建。
- revision 冲突返回 HTTP 409 `operator_revision_conflict`。
- `records.limit` 默认为 50，范围 1..100。
- DELETE current 校验本人子账号；仍在公共图鉴的 ID 返回 409 `operator_still_in_catalog`。清理包含旧通用版本，并记录清理事件，历史重放不会恢复已清理条目；不迁移 ID 或清理心纸库存。详见 [目录 ID 变更修复](./backend-operator-catalog-id-repair.md)。

### 5.3 主观标注与养成目标

| 方法与路径 | 参数/请求 | 成功 data |
|---|---|---|
| `GET /v1/operator/annotations` | query `account_id` | `{account_id,items}` |
| `PUT /v1/operator/annotations/{operatorId}` | query `account_id`；body `{growth_state?,note?,expected_revision}` | 标注对象 |
| `GET /v1/operator/growth-targets` | query `account_id` | `{account_id,items}` |
| `PUT /v1/operator/growth-targets/{operatorId}` | query `account_id`；body `{level?,elite?,star_level?,heart_paper?,targets?,expected_revision}` | 目标对象/删除结果 |
| `DELETE /v1/operator/growth-targets/{operatorId}` | query `account_id,expected_revision` | `true` |
| `GET /v1/operator/heart-pickups` | query `account_id,game` | 本人该游戏的心纸估算摘要 |
| `PUT /v1/operator/heart-pickups` | 同上，body 见下 | 更新后的同一批摘要 |
| `GET /v1/operator/heart-targets` | query `account_id` | `{account_id,items}` |
| `PUT /v1/operator/heart-targets/{operatorId}` | query `account_id`；body `{target_stage,awakening,expected_revision}` | 心纸目标对象 |
| `DELETE /v1/operator/heart-targets/{operatorId}` | query `account_id,expected_revision` | `true` |

标注对象：`{operator_id,growth_state,note,revision,updated_at}`。`growth_state` 只允许 `active`、`graduated`、`skip`；未返回的密探默认 `active`。`note=null` 明确清除备注，最长 1000 字符。

目标对象：`{operator_id,level,elite,star_level,heart_paper,revision,updated_at}`。字段缺失保留旧值；`targets=null` 明确删除整组目标并返回空 data，YuanHub 前端清除时应优先调用 DELETE。`level` 为 0..100，`elite` 为 0..17，`star_level` 为 0..31，`heart_paper` 为 0..1000000。所有写操作使用 `expected_revision` 乐观锁。

心纸估算返回 `{account_id,game,revision,join_date,today,items,after_scan,unclaimed_choices,rumor_set}`。仅限本人的子账号，游戏必须匹配。日期为 YYYY-MM-DD，统计日按上海时间 05:00 切换。读取不保存估算。

`after_scan` 按密探 ID 索引，包含所有稀有度及 SP 中有盘点基准且之后有变动的密探。每项 `{date,holding,gains}` 分别为最近盘点业务日、当前库存余额、按业务日索引的获得片数。仅统计生效时间严格晚于该密探库存基准、库存效果为 `applied` 或空的 `reward_delta`。升星消耗和撤销返还只影响余额。旧响应缺少 `after_scan` 时按空对象处理。

按密探 ID 索引的 `items` 只含适用金卡：

- `unowned` 为布尔值。仅当 `issue="operator"`、该子账号本游戏的名册已有至少一位密探、这位密探在名册中未拥有或没有条目，且没有招募或自选获得记录时为 true。已拥有但化极阶段未知、已领传闻但尚无盘点均为 false。旧响应缺字段按 false 处理。
- 单人补填片数使用 `entity_type="agent"`、`snapshot_scope="listed"` 的手动盘点，显式提交 `count=0` 可记录零片。手动局部盘点不把其他密探标为漏扫。
- `latest` 是最近覆盖本人的盘点（`record_id,date,holding,explicit`）。`as_of,total,duplicates,drawn,picked` 截至可用盘点日。`post_scan_gained` 是本次计入 `holding` 和目标差额的盘点后获得片数，有待核对的 `issue` 或旧响应缺字段时为 0。新增获得不改变 `basis`。接口的重复次数包含累抽自选，不含首次获得。页面显示和输入的「抽到 N 次」包含首次获得，合计为 `duplicates + 1`，新增次数不加一。
- 每位的 `rumor` 表示已领传闻奖励，顶层 `rumor_set` 表示已批量确认过。两者均为布尔值，旧存档缺字段按 false，旧接口缺字段时隐藏领取入口。`total = spent + holding - post_scan_gained`，`picked = total - duplicates × 80 - (rumor ? 10 : 0)`。速度、预计日使用扣减后的片数，扣后为负时提示核对次数。
- 推算次数和建议合计前先扣传闻奖励。没有计入的招募次数或手填值时，若扣后不足 80 片，或上个可用结算点为自动 0 次且相对上次总片数增长不足 80，返回 `duplicates=0,auto=true`。连续自动判定时，传闻奖励只能抵扣一次达到 80 片的增长。其余情况 `auto=false`，无法确定时次数和捡到的片数为空。
- `recent` 为 `{days,gained}` 或 null。以最后一个可用结算点为准，向前取相差不超过 90 个业务日的可用点。相邻点的 `total` 增量各自对 80 取余后相加为 `gained`，遇负增量就从后一个点起算。首尾业务日之差为 `days`，不足一天返回 null。
- `current,target,eta,days_per_piece,start,launched` 给出当前化极、目标差额、预计日期、速度和起算依据。`eta_from` 取 `as_of` 和最近一次计入的获得业务日中较晚的一天，旧响应回退到 `as_of`。差额为 0 时 `eta` 为空。`issue` 为空时可正常展示，`operator,bag,stage,holding,awaken,draws` 分别提示更新密探、重新盘点、确认阶段、核对持有、确认觉醒、核对次数。盘点后升星时，若 `total` 加上升星时已到账的获得足够则按当前阶段更新 `spent,holding`，否则返回 `issue="bag"`，保留上次捡取结果，`latest.holding` 仅代表盘点时持有数。冲突时不展示旧差额与预计日。
- `recorded,manual,pending,later,undated_choices,suggested,included_total` 分别给出按记录估算的次数、手填与新增、待核对次数、明确在盘点之后的次数、待核对的自选次数、建议预填合计以及勾选整批后的合计。预填不自动扣减。`range,candidate,missed,basis` 用于核对阶段、漏扫提示和并发校验。接口不返回出货明细。

顶层 `unclaimed_choices` 为 `[{pool_id,name,pulls,missing}]`。只列本游戏招募档案里允许累抽自选、结束日早于 `today`、自选尚未记全的池。按各池招募统计的 `known_total_pulls` 计算，`pulls` 为已达最高档（300、600 或 900），`missing` 为已达档数减去已填自选数。旧响应缺少这两个新增字段时，前端不显示相应提醒。

PUT 必传 `expected_revision` 和 `action`，初始版本 0。`join` 携带 `join_date`（null 清除）。单人动作带 `operator_id,basis`（原样传回本次读取值）。`draws` 带非负整数 `total` 和布尔 `included`（是否已包含待核对批次），`auto` 恢复按招募估算，`stage` 带候选范围内的 `stage`，`awaken` 带布尔 `awakened`，`holding` 确认当次持有。

「没漏」用 `draws` 写回当前 `duplicates`，`included=false`。`manual` 存在且 `since=0` 时视为已确认。撤销时，之前手填的用 `draws` 写回原合计，否则用 `auto`。

批量补次数用 `{action:"draws_batch",expected_revision,items:[{operator_id,basis,total}]}`。每批 1–200 位，密探 ID 不能重复。每项等同 `draws` 且 `included=false`，`total` 为非负整数，表示重复次数。允许已有或缺少招募次数的密探一起保存，要求 `auto=false`、`issue=""`、`pending=0`。输入或资格不符返回 422。

单人用 `{action:"rumor",expected_revision,operator_id,basis,claimed}`，`claimed` 为布尔值。沿用单人盘点依据校验，不改 `rumor_set`。批量用 `{action:"rumor_batch",expected_revision,ids}`，按版本全量替换名单，不传 `basis`，保存后 `rumor_set=true`。`ids` 是不重复的已拥有普通金卡 ID 数组，空数组表示都没领过。提交时须保留未展示但已领取的密探。

新增领取时按最新可用数据校验，要求 `issue` 为空且扣传闻前捡到至少 10 片，缺次数时看 `total`。不符合返回 422。已领取的可保留或取消，重新盘点不会清除领取状态。已领取但暂无盘点的密探仍返回 `rumor=true,issue="bag"`，没有 `latest`。

版本或任一依据变化返回 409 `heart_pickup_revision_conflict`，重读后重新核对。整批成功才保存，版本只加 1，发布一次 `operator_heart_pickup`。该账号、游戏的入坑日、每人最新核对与传闻领取状态随子账号一起备份和清除，不更改库存、招募、密探或交换档案。

心纸目标对象：`{operator_id,target_stage,awakening,revision,updated_at}`。这是心纸统计单独维护的目标，与上面的养成目标互不影响：`target_stage` 为化极阶段 `(星-1)*6+节点+1`，取值 1..25，25 即 5 星；`awakening=true` 表示目标为觉醒，此时 `target_stage` 必须为 25。PUT 为整体覆盖，`expected_revision=0` 表示新建；删除即恢复默认推算，写操作冲突返回 `heart_target_revision_conflict`。

### 5.4 快捷提升

| 方法与路径 | 请求 | 成功 data |
|---|---|---|
| `POST /v1/operator/upgrades/preview` | 提升请求 | 预览对象，不写数据库 |
| `POST /v1/operator/upgrades/execute` | 执行请求 + `Idempotency-Key` header | 密探更新与库存扣减结果 |
| `POST /v1/operator/upgrades/{id}/undo-preview` | `account_id` | 核对能否整笔撤销，冲突时返回中文原因 |
| `POST /v1/operator/upgrades/{id}/undo` | `account_id` | 恢复本次养成并退还库存，重复请求返回同一撤销时间 |

preview 请求：

```json
{
  "account_id": "acc_xxx",
  "game": "代号鸢",
  "operator_id": "char_001_yangxiu",
  "dimension": "level",
  "target": 90,
  "expected_operator_revision": 2
}
```

`dimension` 允许 `level`、`elite`、`huaji`、`awakening`。

等级和修为的 `target` 是绝对数值，最小为当前值加 1。等级上限为 100，修为上限由当前等级决定。预览计算到目标值所跨阶段的全部材料。

快捷觉醒使用 `dimension: "awakening", target: 1`，preview 的 `from/to` 为 `0/1`，并非化极阶段。仅普通 rarity=4/5、已拥有、`huaji.stage=25`、`awakened!==true` 可执行；否则返回 422 `awakening_not_available`。材料为对应 agent 心纸100、item `zhuangjinboli`1；`money_required=300000` 仅估算，不扣钱。确认执行沿用预览令牌、双版本、幂等键及同一事务，写入 `stage=25, awakened=true`。catalog 对普通紫/金密探返回 `huaji_capabilities.awakening_upgrade_supported=true`；旧后端缺失/false 时仅保留手动校正，不扣料。

等级提升勾选“已突破”时，preview 与 execute 请求均传入
`skip_breakthrough_materials: true`（省略时默认 `false`）。后端跳过当前等级的突破材料及对应铜钱提示，仍计算经验和随后跨过的突破阶段。该选项绑定预览令牌和幂等请求，
切换后必须重新预览。该字段仅影响 `level` 维度。

preview 返回：

```json
{
  "available": true,
  "dimension": "level",
  "from": 80,
  "to": 90,
  "requirements": [],
  "experience_required": 0,
  "experience_overflow": 0,
  "money_required": 0,
  "blocking_reasons": [],
  "operator_revision": 2,
  "inventory_revision": 7,
  "preview_token": "token",
  "expires_at": "<RFC3339>"
}
```

execute body 在 preview 请求基础上增加 `expected_inventory_revision`、`preview_token`；header `Idempotency-Key` 长度 1..128。成功返回 `{transaction_id,operator,consumed,inventory_revision,created_at}`，并产生 `operator-upgrade` SSE。

常见 409：`operator_state_stale`、`inventory_state_stale`、`insufficient_inventory`、`idempotency_conflict`。过期或不匹配的预览返回 422 `preview_expired`。

### 5.5 导入与导出

| 方法与路径 | 请求/参数 | 成功 data/响应 |
|---|---|---|
| `POST /v1/operator/import` | v2 文档，或 v3 浏览器导入包装 | v2 或 v3 commit 结果 |
| `POST /v1/operator/import/preview` | v3 浏览器导入包装 | v3 preview 结果，不写数据 |
| `GET /v1/operator/scan-reviews?account_id=...` | 当前子账号 | 每个密探仅返回最新待核采集项，含原始单密探 v3 文档与问题；旧待核字段不合并 |
| `DELETE /v1/operator/scan-reviews?account_id=...&record_id=...&operator_id=...` | 当前子账号与待复核项 | 关闭该记录及更早的同密探提醒，保留后续新结果；已被替换的记录无操作。不写养成，修正稿应先经 v3 preview/commit |
| `GET /v1/operator/export` | `account_id` 或 `scope=all`；`version=2|3` | 原始交换文档 |

v2 直接提交 `myshare-operator-exchange@2`；返回 `{accepted,duplicates,superseded,warnings}`。

v3 浏览器导入通常使用包装体：

```json
{
  "document": {"format":"myshare-operator-exchange","version":3,"accounts":[],"records":[]},
  "account_mapping": {"source-account":"acc_xxx"},
  "confirm_review": false
}
```

来源账号 id 已经是当前 JWT 用户所拥有的目标账号 id 时，也可直接提交原始 v3 文档；需要跨账号映射或确认 review 时使用上述包装体。

v3 preview 返回：

```json
{
  "format": "myshare-operator-import-preview",
  "version": 1,
  "accepted": 0,
  "partial": 0,
  "review": 0,
  "rejected": 0,
  "unchanged": 0,
  "items": []
}
```

v3 commit 计数和 `items` 结构相同，但不含 preview 顶层 format/version。`items[]` 包含 `account_id,operator_id,record_id,status,changes,warnings,blocking_errors,stale,target_revision,revision,observed_status`。

完整 v3 结构与语义以以下文件为准：

- [`operator-growth-data-exchange-protocol-v3.md`](./operator-growth-data-exchange-protocol-v3.md)
- [`operator-growth-exchange-v3.schema.json`](./schemas/operator-growth-exchange-v3.schema.json)
- [`examples/operator-growth-exchange-v3/`](./examples/operator-growth-exchange-v3/)

`version=3|4|5` 导出包含客观档案、annotation、favorite 与 targets；完整备份推荐 `version=5`，包含独立化极和突破。服务端默认仍为 `version=2`；Token export 固定 V2。

### 5.6 密探 BOX 与星石背包分享

| 接口 | 使用方式 |
| --- | --- |
| `POST /v1/operator/share/view`、`POST /v1/star/share/view` | 只读，正文仅 `{"code":"<code>"}`。背包和游客不发凭据。本站登录访客仅对 BOX 可选携带本站 JWT。旧 GET `/v1/{operator,star}/share/view/{code}` 使用相同投影 |
| `GET /v1/accounts/share/v2?account_id=...` | 本人 JWT、内测资格和档案归属。取回 `states,available_views,scopes,closed_at,custom_confirmed,requires_revocation,version` 等。只在确有可见视图时展示对应链接 |
| 同一根路径 PATCH、DELETE 和 POST 子路径 | 所有操作带 `account_id` 与原样 `If-Match: <version>`。PATCH 单项 `{scope,enabled,acknowledged}`。DELETE 全撤。POST `/regenerate` 换码，`/confirm-view` 提交 `{view,closed_at}`，`/preview-content` 取预览，`/confirm-content` 提交 `{preview}` |
| `POST /user/share-revocation/{verify,prepare,confirm,receipt}` | 本人 JWT 重验密码，单独撤销一个档案的全部分享。不要求内测资格，不返回码或已保存范围。超时只查回执 |

新链接使用 `/operator/share#code=...` 或 `/star/share#code=...`，启动时清址。读取、设置和撤销均禁缓存、重定向及自动重放。只有 `available_views` 中的视图可切换。无效或未获授权统一 404 `share_not_found`。功能关闭为 404 `feature_disabled`。409 后重新读取设置，由本人再次决定，禁止降级到旧写接口。

BOX 的 `display_panel` 只提供最终攻击与生命，缺失显示未知，0 原样保留。标签必须在 full 下单独预览并确认才可出现。背包的 `has_state=false` 表示尚未保存，true 且清单为空表示已保存但无可展示项。缺字段或配置未知时不要推断为关闭或未保存。完整字段、撤销时限与升级条件见[分享契约](../../backend/docs/account-sharing.md)。

### 5.7 配队入战面板

本节和 5.8 的接口在生产默认不注册；需配置私有引擎和规则文件后显式开启后端 `SHARE_BATTLE_PANEL_ENABLED`。

以下接口需要 JWT，并沿用站内内测访问策略。前端工具路线仍需 `operator_panel:use`。响应使用 `Cache-Control: no-store`，接口不读取或修改玩家账号。

- `GET /v1/operator/panel/battle/catalog`：返回试算可选项。
- `POST /v1/operator/panel/battle/preview`：提交配队草稿，`data` 返回试算结果列表。未知值为 `null`，非法输入返回 422，规则不可用返回 503。

前端使用接口返回的选项、输入提示和展示字段，不自带规则。既有试算及草稿字段保持兼容；先更新后端和私有运行组件，再更新前端。

### 5.8 入战面板云草稿

以下接口均需 JWT 和内测资格，必须携带本人游戏账号的 `account_id` 查询参数，响应 `Cache-Control: no-store`。

| 方法与路径 | 用途 |
| --- | --- |
| `GET /v1/operator/panel/battle/drafts` | 返回 `{limit:100,drafts:[{id,title,game,revision,updated_at}]}` |
| `POST /v1/operator/panel/battle/drafts` | 请求 `{draft}`，创建独立草稿 |
| `GET /v1/operator/panel/battle/drafts/{id}` | 返回摘要字段及 `draft` 正文 |
| `PUT /v1/operator/panel/battle/drafts/{id}` | 请求 `{revision,draft}`，按版本号更新 |
| `DELETE /v1/operator/panel/battle/drafts/{id}` | 只删除本人当前账号下的指定草稿 |

正文包含 `format:"yuanhub-battle-panel-draft", version:1, title, game:"代号鸢", rules_version, workspace`。`workspace` 保存队伍和试算输入，可以保存未填完的数值，完整计算校验由 preview 接口执行。最多 5 个不重复上阵密探，所有站位必须引用已保存成员；最多保留 130 个成员输入，正文不超过 1 MB。字段白名单见 [草稿模型](../src/utils/battlePanelDraft.js)。

跨用户／账号读取、更新或删除返回404；旧版本更新返回409 `battle_draft_revision_conflict`，达到数量上限返回409 `battle_draft_limit`，非法正文返回400 `battle_draft_invalid`。草稿与原配队表分集合保存，不改变名册养成或星石装备。客户端即时缓存并自动同步，冲突时保留未同步副本供用户选择。

### 5.9 泰山府镇守借主星

`POST /v1/operator/panel/garrison-options`：需要 JWT、Beta 准入和本人账号，只返回建议。请求形如：

```json
{"account_id":"a","targets":[{"operator_id":"char_001_yangxiu","stat":"attack","threshold":15000}],"max_options_per_target":8}
```

每次 1–40 个目标，`stat` 为 `attack` 或 `hp`，`threshold` 为正的 32 位整数。`max_options_per_target` 可省略，默认 8，范围 1–16。成功响应的 `data` 示例：

```json
{
  "rule_version": "panel_v1",
  "star_state_generation": 2, "star_state_revision": 11,
  "star_loadout_generation": 2, "star_loadout_revision": 7,
  "support_search_skipped": false,
  "stone_pool": [
    {"key":"天府|30|3","name":"天府","quality":"orange","level":30,"breakthrough_stage":3,"count":2}
  ],
  "results": [{
    "operator_id": "char_001_yangxiu", "stat": "attack", "threshold": 15000,
    "current_value": 14300, "status": "options", "reason": null,
    "options": [{
      "value": 15024, "attack": 15024, "hp": 63000, "change_count": 1,
      "stones": [{"key":"天府|30|3","name":"天府","quality":"orange","level":30,"breakthrough_stage":3}]
    }]
  }]
}
```

`stone_pool` 按 `name|level|breakthrough_stage` 合计账号所有规则支持、突破已记录的橙主星，不区分当前位置。`results` 与输入顺序相同。目标可佩戴的每个系列最多取三个最强 key，组合 1–3 颗不同系列的主星；辅星不变，`support_search_skipped=true` 表示换辅星可能影响攻血但未纳入搜索。

`current_value` 为原配计算值，不可算为 null。原配或某个方案按未突破估算时，在相应结果或方案上返回 `assumed_fields`。`current_pass` 包含零改动方案，`options` 表示有其它达标配装，`not_found` 表示当前范围未找到。原配主星含非橙或突破未知时，分别标记 `current_main_quality_unsupported` 或 `current_main_breakthrough_unknown`；此时若返回零改动方案，其 `stones: []` 表示原配规格待核，不能当作已确认不占星石。`unavailable` 表示资料待核或规则不可用。没有佩戴记录可正常搜索；已有佩戴记录与背包不同代时返回 `unavailable / generation_mismatch`。

每请求最多计算 60,000 次面板，剩余额度按尚未处理的不同目标均分，每目标至少 1,500 次。`reason: search_budget_exhausted` 可与 `current_pass`、`options` 或 `not_found` 同时出现：已返回的方案仍然达标，只是可能还有未找到的方案。照常使用 `options`；需要更多候选时可缩小批次再请求。

每个方案的 `stones` 列出最终配装的全部主星。`change_count` 是按 key 比较原配后需更换的颗数，同规格互换不计。候选按改动少、超出门槛少排序，并保留不同 key 的备选组合。同关按 key 累加所选方案的全部主星（含原配），总数不得超过该池条目的 `count`；跨关可复用，已完成关卡不占用。账号、养成或快照变化后重新请求。详见[后端面板契约](../../backend/docs/operator-panel-rules.md#泰山府镇守主星借用候选)。

## 6. 反馈工单与权限管理（/v1/reports）

反馈工单接口需要登录 JWT。个人反馈页面固定使用 mine=true，反馈工作台固定使用 mine=false；后端会按归一化后的 category 校验管理范围，不能依赖前端隐藏筛选项提供安全保障。

| 方法与路径 | 认证 | 请求 | 成功 data |
|---|---|---|---|
| POST /v1/media/upload | JWT | multipart field `file` | `{id,kind,name,url,mime,size,created_at}` |
| POST /v1/reports | JWT | {type,category,content,title?,public_consent?,media_ids?,client_info_consent?,diagnostics?} | 新工单 |
| GET /v1/reports | JWT | page,pageSize,status,type,category,mine,q,sortBy,sortOrder,product? | {reports,total,page,page_size,mine,...} |
| GET /v1/reports/unread-products | JWT | 无 | `{products: ["yuanhub", "maayuan", "yuanassist"]}` 的去重子集 |
| GET /v1/reports/{id} | JWT | 无 | 工单详情，含 viewer_is_reporter/viewer_can_manage；本人详情含 product |
| POST /v1/reports/{id}/messages | JWT | {content,media_ids?,actor_mode?} | 更新后的工单 |
| GET /v1/reports/{id}/attachments/{mediaId} | JWT | 无 | 原始文件二进制 |
| PATCH /v1/reports/{id}/status | JWT | {status,actor_mode?} | 更新后的工单 |
| GET /v1/reports/access | JWT | 无 | 当前用户的接收、管理板块，实际处理范围 operator_areas，负责分类 owner_areas 及超级管理员标识 |
| GET /v1/admin/feedback-access | 超级管理员或分类负责人 | 无 | 授权列表（含 revision、editable）；负责人只见自己分类上的部分 |
| POST /v1/admin/feedback-categories | 超级管理员 | `{label}`，1–24 字符且不能与现有名称重复 | `{key,label}` |
| PUT /v1/admin/feedback-categories/{key} | 超级管理员 | `{label}`，1–24 字符且不能与其他名称重复 | `{key,label}` |
| GET /v1/admin/feedback-access/users | 超级管理员或分类负责人 | q,page,size，q 非空，size 1..10 | 已激活用户候选 {id,user_name,email?,activated}[] |
| PUT /v1/admin/feedback-access/{userId} | 超级管理员或分类负责人 | 见下文 | 授权结果（按操作者范围返回） |
| DELETE /v1/admin/feedback-access/{userId} | 超级管理员 | expected_revision? | 无业务数据 |

`public_consent` 默认 false，与 `client_info_consent` 独立，私有详情会返回授权状态。未授权无需标题；授权后 `title` 必填（最多 120 字符），空标题返回业务 400。授权不自动发布。`PATCH /v1/admin/feedback/{id}/publish` 在既有管理权限之外要求明确授权，否则返回业务 403 且不写入。管理员不能代替用户授予授权。缺少字段的旧记录按未授权处理，历史公开内容不自动撤下，仍允许取消公开。新前端协议需要同时加载本次后端改动。

超级管理员沿用原候选搜索，可按邮箱和昵称检索；只有其候选结果含邮箱。负责人只能按完整邮箱（忽略大小写）或用户 ID 精确查找已激活成员，结果不含邮箱，第二页起为空。授权列表均不含邮箱。

超级管理员可在原授权请求中传 `owner_areas`：省略保留，空数组撤销全部负责人身份。负责分类自动计入当前用户的有效 `operator_areas`，不会写进目标的显式运营授权。`GET /v1/admin/access/me` 也返回 `owner_areas`。

负责人写入示例：`{"scope_areas":["YUANASSIST"],"operator_areas":["YUANASSIST"],"notification_areas":[],"expected_revision":"absent"}`。两个授权数组只替换范围内的部分，空数组表示撤销这一项。`notification_areas` 是实际接收新反馈提醒的分类，包含原先自动接收的运营板块；授权列表返回此字段供编辑。旧客户端的 `receive_categories` 仍表示单独订阅，超级管理员原请求可以不传新字段。编辑时回传列表中的 `revision`；首次为该范围授权用 `absent`。超级管理员可选传 `expected_revision`。冲突返回业务 409，重新读取授权后再改。负责人不能传岗位、兼容管理或负责人字段，也不能改自己、超级管理员或旧 DEVELOPER 记录。

站务详情与集成详情的兼容字段 `reporter_email` 始终为 null，旧参数 `include_reporter_email` 不生效。集成不提供工单设备或构建信息。只有能查看该工单的超级管理员可在工作台单次请求 `POST /v1/admin/feedback/{id}/reporter-contact`，提交 `purpose`（`FOLLOW_UP` 或 `ACCOUNT_SUPPORT`）与当前密码 `password`。服务端复核当前会话、工单期限、权限与密码，记录操作者、工单、事由、结果和时间。审计失败不交付。响应禁止缓存，页面切单、隐藏或展示满 30 秒后清空。

新工单的 `client_info_consent` 默认 false。只有本次勾选才保存请求 IP、UA 与 `diagnostics`（`product_version`、`frontend_commit`、`build_time`），收件满 30 天停止返回。旧请求未选时即使带版本字段也丢弃，不从其他记录补齐。该选择不授权公开或外部分析。不选、无附件也能提交文字。普通反馈在有效结单一年后停止访问，重开后清空原结单时间，旧记录不从更新时间推算。

`GET /v1/reports/access` 的 `available_categories`、`available_areas` 和 `available_work_areas` 来自同一份后端板块目录，普通用户与管理员一致。超级管理员新增板块后，后端生成不可变的 `CUSTOM_...` 标识；改名只改变展示名称，工单和授权仍引用原标识。板块目录变更冲突返回 409，普通管理员写接口返回 403。板块不提供删除接口，以保留历史工单归属。

旧授权字段 receive_areas/manage_areas 和旧反馈字段 area 继续兼容读取；新前端优先使用 receive_categories/manage_categories 与 category。

个人列表可传 `product=yuanhub|maayuan|yuanassist`。按与 `category` 相同的工作分类归属规则，`MAAYUAN` 属于 MaaYuan，`YUANASSIST` 属于 YuanAssist，其余分类（包括 `ACCOUNT`）属于 YuanHub。产品与搜索、状态、分类一起在分页前过滤，`total` 只统计匹配工单；诊断工单仍不进入个人列表。不传 `product` 保持原有范围；无效值或与 `mine=false` 并用返回业务 400。带产品参数的列表还返回 `image_count`、`file_count`、`message_count`。

`YUANASSIST` 是默认可见的内置板块，旧目录缺少该 key 时读时补齐；同名的其他 key 不改变。创建仍使用 `category`：YuanHub 传用户选择的板块，MaaYuan 与 YuanAssist 分别固定传 `MAAYUAN` 与 `YUANASSIST`。

反馈管理列表的每个 `reports[]` 项还会返回可空的用户消息边界：
`last_reporter_message_id`、`last_reporter_message_created_at` 和
`last_reporter_message_index`。它们分别是 `messages` 中最后一条
`sender_kind=REPORTER` 消息的真实 id、创建时间和零基数组索引；没有可可靠推导的用户消息时三者均为 `null`。
`updated_at` 是工单（包括管理员状态变更）的更新时间，不能作为用户消息已读判断依据；
`last_message_sender` 也不能替代 `last_reporter_message_*`。管理工作台请求列表时使用
`sortBy=updatedAt&sortOrder=desc`，仅影响排序，不改变上述边界的含义。

消息追加和状态变更的 `actor_mode` 只允许 `REPORTER` 或 `ADMIN`，它表示本次操作意图而不是权限凭据。
后端会重新校验：`REPORTER` 必须是工单提交人，`ADMIN` 必须拥有归一化后 category 的管理权限，越权返回业务
`status_code=403`。兼容期允许省略该字段，但只在身份唯一时推断；同时是提交人和管理员时缺省返回业务
`status_code=400`，非法值同样返回 400。YuanHub 的个人入口固定使用 `appendMyFeedbackMessage` /
`updateMyFeedbackStatus`，管理工作台固定使用 `appendManagedFeedbackMessage` / `updateManagedFeedbackStatus`，
页面参数不能覆盖包装函数注入的身份。

详情中的 `quota.pending_count` 和 `quota.can_append` 始终表示提交人连续补充配额；管理工作台是否可回复应使用
`viewer_can_manage && status == OPEN`。`viewer_is_reporter` 与 `viewer_can_manage` 可以同时为 true。管理员模式更新
`sender_kind`、管理员摘要和处理字段，并在实际变化时通知提交人；管理员处理自己的工单保留管理员语义，但不生成
自我通知。前端归一化消息时以 `sender_kind` 为准，只有该 canonical 字段缺失时才回退旧 `is_admin`。

反馈上传支持 JPG/JPEG、PNG、WebP、TXT、LOG、JSON、PDF、ZIP，单个附件最大 10 MiB；
每条消息的截图与普通文件合计最多 10 个，创建和追加仍只提交一个 `media_ids` 数组。
新建反馈、用户追加和管理员回复均可通过选择、拖拽或在正文输入框粘贴来添加图片和普通文件；
纯文本粘贴不会被附件逻辑拦截。
ZIP 的 `application/x-zip-compressed` 会归一化为 `application/zip`；TXT/LOG 可接受浏览器未声明 MIME、
`text/plain`、`text/x-log` 或 `application/octet-stream`，并统一保存为 `text/plain`；
服务端仍会复核扩展名、MIME、文件头或文本前缀。

上传响应的 `kind` 为 `IMAGE` 或 `FILE`。图片 `url` 是原有绝对公开地址；普通文件 `url=null`。
工单详情中图片继续位于 `messages[].images`，普通文件位于 `messages[].files`：

```json
{
  "id": "med_log",
  "name": "error.log",
  "mime": "text/plain",
  "size": 2048,
  "download_url": "/v1/reports/rpt_xxx/attachments/med_log"
}
```

历史消息缺少 `files` 时按空数组处理。普通文件不映射到 `/media/**`，下载接口会同时校验工单查看权限、
消息文件引用、媒体元数据和磁盘文件；成功响应带 `Content-Disposition: attachment`、`nosniff` 与
`Cache-Control: private, no-store`，403/404 错误继续使用 JSON `ApiResult`。前端必须通过带 JWT 的 Blob 请求下载，
不能把 Bearer Token 放入 URL 或使用普通匿名链接。

### 6.1 站内通知（/v1/notifications）

通知端点需要登录 JWT。后端响应使用 `snake_case`；YuanHub 的 `src/api/notifications.js` 在边界处统一归一化为
`id`、`kind`、`title`、`body`、`refType`、`refId`、`readAt`、`createdAt`，页面不得再次读取 snake_case 字段。

| 方法与路径 | 请求 | 成功 data |
|---|---|---|
| GET /v1/notifications | page,pageSize,unreadOnly | `{notifications,total,unread_count}` |
| GET /v1/notifications/unread-count | 无 | `{count}` |
| PATCH /v1/notifications/{id}/read | 无 | 已读后的通知对象 |
| PATCH /v1/notifications/read-all | 无 | `{updated}` |

通知 `ref_type=FEEDBACK` 且存在 `ref_id` 时，前端可显示关联反馈编号。`FEEDBACK_REPLY` 和
`FEEDBACK_STATUS_UPDATED` 只跳转当前用户反馈；`FEEDBACK_ASSIGNED` 和 `FEEDBACK_MESSAGE_FROM_REPORTER` 只有具备 `manageAreas` 或超级管理员能力时才跳转
反馈管理页。仅具备 `receiveAreas` 的用户仍可查看自己的通知及关联编号，但不会获得反馈管理或详情访问权限。

产品红点使用 `GET /v1/reports/unread-products`。服务端仅从当前用户未读的 `FEEDBACK_REPLY` 通知关联本人非诊断工单，按该工单当前产品去重；不受列表分页或筛选影响，已删除工单和单独的状态通知不产生产品红点。前端在进入页面、切换反馈路由、现有实时通知到达及标为已读后刷新，不轮询。

工单行仍从 `unreadOnly=true` 通知匹配 `ref_id`，区分新回复和状态更新。详情读取成功后只标记该工单的通知；标记失败时保留未读。通知未读总数仍以通知接口为准。

## 7. 密探公共图鉴管理（/v1/admin/operator-catalog）

全部接口需要 JWT 且用户 `status >= 2`；否则返回 403 `forbidden`。

| 方法与路径 | 请求 | 成功 data |
|---|---|---|
| `GET /v1/admin/operator-catalog` | 无 | 管理端目录数组 |
| `POST /v1/admin/operator-catalog` | 目录写对象 | 新目录对象 |
| `PUT /v1/admin/operator-catalog/{operatorId}` | 完整目录写对象 | 更新后的目录对象 |
| `DELETE /v1/admin/operator-catalog/{operatorId}` | 无 | `true` |
| `PUT /v1/admin/operator-catalog/{operatorId}/avatar` | multipart field `file` | 更新后的目录对象 |
| `DELETE /v1/admin/operator-catalog/{operatorId}/avatar` | 无 | 更新后的目录对象 |
| `PUT /v1/admin/operator-catalog/{operatorId}/xinzhi` | multipart field `file` | 更新后的目录对象 |
| `DELETE /v1/admin/operator-catalog/{operatorId}/xinzhi` | 无 | 更新后的目录对象 |

目录写对象主要字段：

```json
{
  "id": "char_999_test",
  "name": "测试密探",
  "alias": null,
  "rarity": 4,
  "specialOddityName": "免伤值",
  "prof": ["阳"],
  "subProf": [],
  "games": ["代号鸢"],
  "discs": [{"ot_name":"命盘词条"}],
  "starStones": [{"name":"主星石","type":"main"}],
  "spOf": null
}
```

- `id` 必须匹配 `char_[A-Za-z0-9_]+`，PUT 时 path id 与 body id 必须一致。
- `rarity` 只允许 3..5。
- `xinzhiLink` 随目录保存，省略或为 null 时保留，空字符串清除链接。文件上传、删除独立生效。密探和道具编辑器通过 `GET /v1/admin/item-catalog/image-hosts` 读取可用域名，链接须使用 HTTPS。
- `specialOddityName` 新建必填，trim 后长度 1..32；更新时缺失或 null 表示保留旧值。
- `games` 必须来自 `代号鸢`、`如鸢`。
- 头像只接受非空 WebP，最大 500KB；上传同 id 会覆盖。
- 目录名称、稀有度等有效修改会刷新 `catalog_version` 和公共目录缓存。

## 8. 公共关卡目录与管理员管理（/v1/level/catalog）

公共关卡目录是 YuanHub、旧 MaaYuan 兼容层及第三方工具共享的关卡基础数据。权威数据保存在
`HubBackend.level_catalog`，每条记录使用稳定的 `id`（后端 `levelKey`）作为业务身份；修改 `stage_id` 或
`level_id` 不会改变该 `id`。历史审计保存在 `HubBackend.level_catalog_revisions`。

### 8.1 公共读取

公共读取无需 JWT，成功响应使用普通 `ApiResult` 包装。

| 方法与路径 | 参数 | 成功 data |
|---|---|---|
| `GET /v1/level/catalog` | `game`、`cat_one`、`cat_two`、`q`、`include_archived=false`、`open_only=false` | `{catalog_version,levels}` |
| `GET /v1/level/catalog/{levelKey}` | path `levelKey` | 单条公共关卡对象 |

列表默认只返回 `status=ACTIVE` 的条目；`include_archived=true` 可显式包含归档条目，`open_only=true` 只保留
`is_open=true`。`q` 会匹配游戏、三级分类、名称、`stage_id` 和 `level_id`。`game` 只允许 `代号鸢`、`如鸢`、`通用`。
单条读取按稳定 `levelKey` 查询，不因条目被归档而改变身份或路径。

公共列表示例：

```json
{
  "status_code": 200,
  "data": {
    "catalog_version": "<RFC3339>",
    "levels": [{
      "id": "lvl_xxx",
      "game": "代号鸢",
      "cat_one": "主线",
      "cat_two": "",
      "cat_three": "",
      "name": "示例关卡",
      "level_id": "level_xxx",
      "stage_id": "stage_xxx",
      "status": "ACTIVE",
      "is_open": true,
      "end_time": null,
      "sort_order": 0
    }]
  }
}
```

`catalog_version` 是当前目录最近一次权威变更的时间版本；空目录返回字符串 `"0"`。客户端可将其作为缓存失效依据。
`end_time` 只是关卡元数据，不会由读取接口自动改变 `is_open`。

### 8.2 管理接口与权限

全部 `/v1/admin/level-catalog/**` 接口需要登录 JWT，并要求 `level_catalog:write`。当前
`PLATFORM_ADMIN` 与 `SUPER_ADMIN` 获得该权限；前端隐藏入口和路由 guard 只用于体验，真实安全边界仍由后端检查。

| 方法与路径 | 请求/参数 | 成功 data |
|---|---|---|
| `GET /v1/admin/level-catalog` | 与公共列表相同；`include_archived` 默认 `true` | 管理端关卡数组，含 revision/审计元数据 |
| `POST /v1/admin/level-catalog` | 关卡写对象 | 新关卡对象 |
| `PUT /v1/admin/level-catalog/{levelKey}` | 局部写对象 + `expected_revision` | 更新后的关卡对象 |
| `POST /v1/admin/level-catalog/{levelKey}/archive` | body `{expected_revision}` 或同名 query | 归档后的关卡对象 |
| `POST /v1/admin/level-catalog/{levelKey}/restore` | body `{expected_revision}` 或同名 query | 恢复后的关卡对象 |
| `POST /v1/admin/level-catalog/import/preview` | `{levels:[...]}` | 导入差异统计，不写库 |
| `POST /v1/admin/level-catalog/import/commit` | `{levels:[...]}` | 实际导入统计 |
| `GET /v1/admin/level-catalog/export` | 无 | 完整可回导目录文档 |
| `GET /v1/admin/level-catalog/{levelKey}/history` | 无 | 按时间倒序的 revision history |

管理员对象除公共字段外还返回 `calendar_schedules`、版本和审计元数据：

```json
{
  "revision": 3,
  "created_at": "<RFC3339>",
  "updated_at": "<RFC3339>",
  "created_by": "user-or-migration-actor",
  "updated_by": "user-or-migration-actor"
}
```

### 8.3 新建、编辑与并发规则

新建请求至少需要 `game`、`cat_one`、`name`、`level_id`、`stage_id`；`cat_two`、`cat_three` 可为空。
`status` 默认 `ACTIVE`，`is_open` 默认 `true`，`sort_order` 默认 `0`，`end_time` 默认 `null`。

```json
{
  "game": "代号鸢",
  "cat_one": "活动",
  "cat_two": "示例活动",
  "cat_three": "",
  "name": "示例关卡",
  "level_id": "level_example_1",
  "stage_id": "stage_example_1",
  "is_open": true,
  "end_time": null,
  "sort_order": 100
}
```

更新是局部更新，但必须提交当前 `expected_revision`；成功后 revision 加 1。字段未出现时保留旧值，
`end_time: null` 清除显式结束时间，有日历时间时按下述规则补齐。普通 `PUT` 不用于 ACTIVE/ARCHIVED 状态切换，归档和恢复必须走专用端点，
从而保留 `ARCHIVE` / `RESTORE` 审计动作。

同一 `game` 内 `stage_id` 与 `level_id` 分别唯一；不同 game 可以复用相同 ID。服务端使用 revision 条件更新防止并发静默覆盖，
过期 revision 返回 HTTP 409 `level_revision_conflict`，调用方应重新加载最新对象后再保存。

字段限制：

- `game`：`代号鸢` / `如鸢` / `通用`；
- `status`：`ACTIVE` / `ARCHIVED`；
- `cat_one/cat_two/cat_three` 最长 128 字符；
- `name` 最长 256 字符；
- `level_id/stage_id` 最长 512 字符；
- `sort_order` 范围 `-1000000..1000000`；
- `end_time` 为带时区的 ISO-8601 时间字符串或 `null`。

`calendar_schedules` 为可选数组。元素包含 `game`、`start_date`、`start_time`、`end_date`、`end_time` 和可选 `subtype`。日期为 `YYYY-MM-DD`，时间为 `HH:mm`，按上海时区记录，开始不得晚于结束。活动、地宫、洞窟、家具、白鹄可填写；每个游戏最多一组，单游戏关卡只能填写本游戏，通用关卡可填任一或两组。活动可改为 `SIGN_IN`，其它映射由关卡分类决定。

省略数组保留当前设置，传 `[]` 清空。关卡级 `end_time` 为空且有已填写的时间时，取各组时间最晚的结束时刻。

### 8.4 导入、导出与历史

标准导入文档使用：

```json
{
  "levels": [{
    "id": "lvl_xxx",
    "game": "代号鸢",
    "cat_one": "主线",
    "cat_two": "",
    "cat_three": "",
    "name": "示例关卡",
    "level_id": "level_xxx",
    "stage_id": "stage_xxx",
    "status": "ACTIVE",
    "is_open": true,
    "end_time": null,
    "sort_order": 0
  }]
}
```

`id` 可省略；新增记录省略时由服务端生成稳定 `lvl_...`。preview 只做规范化、重复/冲突检查和差异统计，不写数据库；
commit 会重新执行相同校验。只要存在 invalid/conflict，commit 整批失败，不做部分静默覆盖。成功统计字段为：

```text
created_count / updated_count / unchanged_count / duplicate_count /
error_count / conflict_count / conflicts / errors / catalog_version
```

导出响应的 `data` 为：

```json
{
  "format": "yuanhub-level-catalog",
  "version": 1,
  "catalog_version": "<RFC3339>",
  "levels": []
}
```

导出包含 ACTIVE 与 ARCHIVED 全量条目，但不包含 Mongo `_id`、操作者或内部 revision，可直接作为后续 import 的标准备份。
历史接口返回 `CREATE`、`UPDATE`、`ARCHIVE`、`RESTORE`、`IMPORT` 动作，并包含 `revision`、`actor_user_id`、
`before`、`after`、`occurred_at`。导出和修订快照均包含 `calendar_schedules`。旧导入文件省略此字段时保留已有设置，仍需通过更新后游戏与关卡分类的校验。

### 8.5 错误结构

关卡领域错误使用真实 HTTP 状态，不压成 200；控制器领域错误结构为：

```json
{
  "error": {
    "code": "level_revision_conflict",
    "message": "Level revision has changed",
    "level_key": "lvl_xxx",
    "field_path": "expected_revision"
  }
}
```

常见错误：

| HTTP | code | 含义 |
|---|---|---|
| 401 | 全局 JWT 错误 | 管理接口未登录或登录态无效 |
| 403 | `forbidden` | 缺少 `level_catalog:write` |
| 404 | `level_not_found` | `levelKey` 不存在 |
| 409 | `level_revision_conflict` | `expected_revision` 已过期 |
| 409 | `level_conflict` | 同 game 的 `stage_id` 或 `level_id` 冲突 |
| 409 | `level_import_conflict` | 导入文档存在冲突 |
| 422 | `schema_validation_failed` | 缺字段、空值、范围或时间格式不合法 |
| 422 | `invalid_game` / `invalid_level_status` | 游戏或状态枚举不合法 |
| 422 | `level_import_invalid` | 导入文档结构或条目不合法 |

## 9. 更新日志（/v1/changelog）

公开接口 `GET /v1/changelog?page=1&size=10` 无需登录，按发布时间倒序返回分页对象
`{has_next,page,total,data}`。公开条目仅含 `id`、`revision`、`title`、`version_label`、`body`、
`published_at`；草稿、待审修订、退回原因和操作者信息不会返回。

管理接口需要 JWT，并由后端逐项校验 `changelog:write` 或 `changelog:review`：

| 方法与路径 | 权限 | 请求 |
|---|---|---|
| `GET /v1/admin/changelog` | 任一更新日志权限 | `page=1&size=20` |
| `POST /v1/admin/changelog` | `changelog:write` | `{title,version_label,body}` |
| `PUT /v1/admin/changelog/{id}/draft` | `changelog:write` | 内容字段 + `expected_version` |
| `POST /v1/admin/changelog/{id}/submit` | `changelog:write` | `{expected_version}` |
| `POST /v1/admin/changelog/{id}/approve` | `changelog:review` | `{expected_version}` |
| `POST /v1/admin/changelog/{id}/reject` | `changelog:review` | `{expected_version,reason}` |
| `POST /v1/admin/changelog/{id}/withdraw` | `changelog:review` | `{expected_version}` |

正文是受限 Tiptap JSON，只允许段落、二/三级标题、粗体、斜体、列表、引用、链接、换行和图片。
链接仅允许站内 `/` 路径及 HTTP(S)；图片必须引用 `/v1/media/upload` 返回的有效 JPG、PNG、WebP
`media_id`。正文上限 200 KiB、1000 个节点。所有更新使用 Mongo 文档 `version` 作为并发令牌；
过期版本返回 HTTP 409。只有 `SUPER_ADMIN` 可以批准或退回自己写的更新日志，其他作者自审返回 HTTP 403；退回原因必填，发布、退回和撤回写入管理员审计日志。

管理响应保留条目的 `created_by/created_at`、`updated_by/updated_at`；待审修订包含
`authored_by`、`submitted_by/submitted_at`，发布快照继续保留提交人与提交时间，并增加
`approved_by/published_at`。公开响应不包含这些管理字段。

角色映射：`CHANGELOG_EDITOR` → `changelog:write`，`CHANGELOG_REVIEWER` → `changelog:review`，
`SUPER_ADMIN` 继承两者，`PLATFORM_ADMIN` 不继承。

### 9.1 帮助中心（/v1/help/articles）

公开接口无需登录。成功响应使用 `{status_code,data}`。列表按文章 ID 升序返回全部已发布文章，
用于按标题和常用问法搜索。

| 方法与路径 | 成功 data |
|---|---|
| `GET /v1/help/articles` | 数组，每项为 `{id,title,aliases,revision,published_at}` |
| `GET /v1/help/articles/{id}` | `{id,title,markdown,path,revision,published_at}` |
| `GET /v1/help/pages/{pageKey}` | 已发布且关联该页的文章详情数组，按 `sort_order`、`id` 升序排列 |

关联页面由 `GET /v1/admin/help/options` 的 `data.pages` 提供，每项为 `{key,name}`。支持星石识别（`star`）、配队与操作图（`battle-images`）、库存（`inventory`）、密探名册（`operator`）和招募档案（`recruitment`）。创建或保存草稿时用 `page_keys` 设置关联页面，发布后公开接口读取该版本的关联设置。

`markdown` 为已发布的 Markdown 原文，`path` 为前端相对路径 `/help/<id>`。接入方使用实际前端站点来源拼接链接。
草稿、撤下及不存在的文章在公开列表中不可见，公开详情统一返回 HTTP 404 和
`{"error":{"code":"help_article_not_found","message":"帮助文章不存在或已下线"}}`。
机器人可将此状态与错误码识别为文章下线。网络失败、超时和其他 HTTP 错误应按读取失败处理。

管理接口需要 JWT 及 `help_center:write`，该权限由 `HELP_CENTER_EDITOR`、`PLATFORM_ADMIN` 和 `SUPER_ADMIN` 获得。
以下路径均相对于 `/v1/admin/help/articles`。

| 方法与路径 | 请求 JSON | 成功 data |
|---|---|---|
| `GET` 基路径 | 无 | 数组，每项为 `{id,title,status}` |
| `GET /{id}` | 无 | 管理详情 |
| `POST` 基路径 | `{id,title,aliases?,markdown}` | 管理详情 |
| `PUT /{id}/draft` | `{title,aliases?,markdown,expected_version}` | 管理详情 |
| `POST /{id}/publish` | `{expected_version}` | 管理详情 |
| `POST /{id}/withdraw` | `{expected_version}` | 管理详情 |

管理详情为 `{id,status,version,working,published}`，其中 `working` 为 `{title,aliases,markdown}`，
`published` 为 `{revision,published_at,published_by}` 或空值。状态包括 `DRAFT`（未发布）、
`PUBLISHED`（已发布）、`UNPUBLISHED_CHANGES`（有未发布修改）和 `WITHDRAWN`（已撤下）。

文章 ID 长度为 2–48，只允许小写英文字母、数字和连字符，首尾须为字母或数字，创建后固定。
标题 1–120 个字符，常用问法最多 10 条、每条 1–120 个字符；省略时按空列表保存。
Markdown 正文最多 50000 个字符，发布时须含非空白内容。站内渲染支持表格，图片显示替代文字。
保存草稿只更新 `working`。发布将已保存的草稿复制为公开快照，`revision` 从 1 开始递增，撤下再发布也继续递增。
撤下清除公开快照并保留草稿。改标题不会改变 `path`。

更新时将最近返回的 `version` 作为 `expected_version`。帮助中心业务错误格式为 `{error:{code,message}}`。

| HTTP | 错误码 | 含义 |
|---|---|---|
| 404 | `help_article_not_found` | 文章不存在，或公开详情当前不可读 |
| 409 | `help_article_id_conflict` | ID 已被文章使用 |
| 409 | `version_conflict` | 文章已更新，需重新加载 |
| 409 | `help_article_not_published` | 当前没有可撤下的公开快照 |
| 422 | `schema_validation_failed` | 请求格式、字段约束或发布条件不满足 |

管理请求缺 JWT 或缺权限时，分别返回 401 或 403，沿用站内认证错误响应。

## 10. OpenAPI Token 管理（/user/open-api）

| 方法与路径 | 认证 | 请求 | 成功 data |
|---|---|---|---|
| `GET /user/open-api/permissions` | 公开 | 无 | `[{scope,description}]` |
| `POST /user/open-api/token` | JWT | `{account_id,scopes,remark}` | 新 Token，创建返回明文；后续可按需复制本人连接码 |
| `GET /user/open-api/tokens` | JWT | 无 | 当前用户 Token 列表，不含明文 |
| `PATCH /user/open-api/tokens/{tokenId}/scopes` | JWT | `If-Match` 与 `grant_scopes`、`revoke_scopes` | 新权限和版本，未提及项保留 |
| `DELETE /user/open-api/tokens/{tokenId}` | JWT | `If-Match` | 无业务数据 |

修改与停止使用列表项的 `version`，原样传递引号。预设确认、旧连接兼容及单向接口见[第三方接口说明](./developers/api.md)。

当前 scope：

| scope | 用途 |
|---|---|
| `inventory:read` | 库存读取 |
| `inventory:write` | 库存写入 |
| `inventory:export` | 库存导出 |
| `operator:read` | 密探读取 |
| `operator:write` | 密探 v2 写入 |
| `operator:export` | 密探 v2 导出 |
| `operator:scan:write` | 密探 v3/v4/v5 自动采集 preview/commit |
| `operator:daily-tasks:write` | 每日历练读取与完成勾选 |
| `star:sync:write` | 完整星石结构化同步，不上传截图 |
| `calendar:read` | 活动与订阅读取 |

生成结果：

```json
{
  "token_id": "uuid",
  "token": "仅本次返回的明文",
  "account_id": "acc_xxx",
  "account_name": "大号",
  "remark": "采集器",
  "scopes": ["operator:scan:write"],
  "created_at": "<RFC3339>"
}
```

- `scopes` 至少一个、不得重复、不得包含未知 scope。
- Token 列表按创建时间倒序。
- 生成达到每账号 5 个上限返回 HTTP 429。
- 删除不存在或不属于当前用户的 Token 返回 HTTP 404。

## 11. 第三方 OpenAPI 数据接口（/open-api）

全部使用 OpenAPI Token，URL query 不传 `account_id`；服务端使用 Token 绑定账号。v2 交换文档内部仍必须携带 `account_id`，且所有记录必须严格属于 Token 绑定账号，否则返回 403 `account_scope_mismatch`。

### 11.1 库存 OpenAPI

| 方法与路径 | scope | 参数/请求 | 成功 data/响应 |
|---|---|---|---|
| `GET /open-api/inventory/account` | 仅需有效 Token | 无 | Token 绑定账号 |
| `GET /open-api/inventory/current` | `inventory:read` | query `entity_type` 可选 | 当前库存数组 |
| `POST /open-api/inventory/import` | `inventory:write` | 库存交换文档 v2 | 导入结果；产生 `inventory_import` SSE |
| `GET /open-api/inventory/export` | `inventory:export` | `include=current|current,rewards`，`from/to` 可选 | 原始库存 v2 文档 |

### 11.2 密探 OpenAPI

| 方法与路径 | scope | 参数/请求 | 成功 data/响应 |
|---|---|---|---|
| `GET /open-api/operator/account` | 仅需有效 Token | 无 | Token 绑定账号 |
| `GET /open-api/operator/current` | `operator:read` | query `game` 可选 | 当前养成数组 |
| `POST /open-api/operator/import` | `operator:write` | 密探 v2 文档 | v2 导入结果 |
| `GET /open-api/operator/export` | `operator:export` | 无 | 原始密探 v2 文档 |
| `POST /open-api/operator/scan-import/preview` | `operator:scan:write` | 原始密探 v3/v4/v5 文档 | preview 结果 |
| `POST /open-api/operator/scan-import/commit` | `operator:scan:write` | 原始密探 v3/v4/v5 文档 | commit 结果；产生 `operator_scan_import` SSE |

自动采集限制：

- 只允许单来源 `operator_snapshot`。
- `source_kind=scan`、`snapshot_scope=listed`。
- 来源账号始终强制映射到 Token 绑定账号。
- 不接受 annotation/full/manual，不扣减库存。

### 11.3 日历、历练、星石与其他已实现能力

招募档案支持 JWT 和绑定子账号的 OpenAPI Token，均需 Beta 资格。各能力所需的 Scope、版本和账号限制见[招募 API](./developers/api-recruitment.md)和[支持矩阵](./developers/protocols.md)。

## 12. 广陵账房方案（/hub/ledger/plan）

全部需 JWT，方案归属从 JWT 获取；不存在与越权统一返回业务 404。

| 方法与路径 | 请求/参数 | 成功 data |
|---|---|---|
| `POST /hub/ledger/plan` | 完整方案 | 全量方案 |
| `PUT /hub/ledger/plan/{id}` | 完整方案，整体替换 | 全量方案 |
| `GET /hub/ledger/plan/{id}` | 无 | 全量方案 |
| `GET /hub/ledger/plan` | query `version=daihao|ru` 可选 | 轻量方案数组 |
| `DELETE /hub/ledger/plan/{id}` | 无 | `true` |

请求主要结构：

```json
{
  "name": "抽卡规划",
  "version": "daihao",
  "exchange_rate": 7.2,
  "initial_points": 0,
  "cart_items": [{
    "content_id": 1,
    "quantity": 1,
    "package_snapshot": {
      "name": "礼包",
      "points": 100,
      "draws": 1,
      "limit": 1,
      "price_usd": 4.99
    }
  }],
  "custom_packages": []
}
```

- `name` 最长 50；`version` 只允许 `daihao`、`ru`。
- `cart_items` 最多 200，`custom_packages` 最多 50。
- `daihao` 礼包必须提供 `price_usd`；`ru` 礼包必须提供 `price_cny`，另一版本价格会被清空。
- 自定义礼包 id 由服务端重新生成；同名重复保留首个并回写购物车引用。
- 每用户最多 50 个方案。
- 创建、更新、删除限流为每 60 秒 10 次。
- 列表按 `updated_at` 倒序，且不含 `cart_items`、`custom_packages` 大明细。
- 全量响应包含 `{id,user_id,name,version,exchange_rate,initial_points,cart_items,custom_packages,summary,created_at,updated_at}`。
- `summary={total_cny,total_points,total_draws}`；`total_points` 不含 `initial_points`。

## 13. 其他现有后端接口

这些端点当前没有对应 YuanHub API 模块，但属于后端已实现契约。

### 13.1 系统

- `GET /`：公开健康提示，返回普通包装，message 为 `Share Server is Running`，data 为 null。
- `GET /version`：公开，返回标题、描述、后端与产品版本号；Git 信息仅供受控发布检查。
- `GET /ready`：仅 local profile 的 readiness 检查，不应作为生产公共契约依赖。

### 13.2 Hub Post 示例业务

| 方法与路径 | 认证 | 请求/响应 |
|---|---|---|
| `POST /hub/post` | JWT | body `{title,content}`，返回帖子对象 |
| `GET /hub/post/{id}` | 公开 | 帖子对象 |
| `GET /hub/post/user/{userId}` | 公开 | 该用户帖子数组 |
| `GET /hub/post` | 公开 | 最近 50 条帖子 |

帖子对象：`{id,user_id,user_name,title,content,created_at}`；标题最长 100，内容最长 5000。

`/demo/**` 是后端示例接口，不纳入前端业务契约。

## 14. YuanHub 前端对应关系

使用登录凭据的 POST、PUT、PATCH、DELETE 在发起时绑定用户和登录会话。操作在请求前还需等待确认或读取详情时，调用方先记录用户和会话，提交前核对上下文，并传入 `expectedUserId`。切换登录身份或重新登录后，旧请求以 `request_identity_changed` 结束。同一会话内，允许续期的请求最多按原正文重放一次。切换游戏子账号不会改变已提交的目标。

| 模块 | 作用 |
|---|---|
| `src/api/base.js` | API 基础地址 |
| `src/api/images.js` | 头像、立绘、心纸图片地址与失败回退 |
| `src/api/request.js` | JSON/multipart、JWT、会话校验与续期、raw 导出、错误提取 |
| `src/api/user.js` | 用户公开接口与反馈权限候选搜索 |
| `src/api/accounts.js` | 统一子账号 CRUD |
| `src/api/accountEvents.js` | 带 JWT 的 SSE 客户端 |
| `src/api/inventory.js` | 库存、特别关注、库存 OpenAPI 导入 |
| `src/api/operator.js` | 密探目录、养成、标注、目标、提升、导入导出和管理端 |
| `src/api/level.js` | 公共关卡目录读取、管理员 CRUD、archive/restore、导入预览/提交、导出与历史 |
| `src/api/changelog.js` | 公开更新日志读取、草稿保存和审核状态流转 |
| `src/api/helpArticles.js` | 帮助文章公开读取、草稿保存、发布与撤下 |
| `src/api/openApi.js` | OpenAPI Token 管理 |
| `src/api/ledger.js` | 广陵账房方案 CRUD |
| `src/api/todayPreferences.js` | 读取和保存[分端首页模块偏好](#142-分端首页模块偏好) |
| `src/api/navPreferences.js` | 读取和保存[分端侧边栏偏好](#141-分端侧边栏偏好) |
| `src/api/feedback.js` | 个人反馈、反馈工作台、反馈权限管理与工单操作 |
| `src/store/auth.js` | 登录态、持久化、刷新和退出 |
| `src/store/accountEvents.js` | SSE 订阅、事件去重、通知与页面刷新 |
| `src/pages/level/admin.vue` | `/level/admin` 关卡管理工作台；入口和路由要求 `level_catalog:write` |
| `src/pages/changelog/admin.vue` | `/admin/changelog` 更新日志所见即所得编辑与审核工作台 |
| `src/pages/help/` | `/help` 搜索、`/help/:id` 阅读与 `/admin/help` 文章管理 |

实现注意：

- `request(path,{auth:true})` 才自动携带登录 JWT；OpenAPI Token 需调用方显式设置 Authorization。
- `raw:true` 主要用于库存/密探原始导出；关卡导出也使用它取得完整 JSON，再由 `src/api/level.js` 兼容解开 ApiResult。
- JSON 成功响应须能读出完整正文。读取中断或正文无法解析时，调用方会收到错误；写操作应先核对当前状态再重试。
- `multipart:true` 上传头像时不要手动设置 `Content-Type`，由浏览器写 boundary。
- `request()` 抛出的错误保留 `status`、`code`、`payload`，revision/idempotency 分支应使用 `code` 判断。
- 401 自动刷新只针对 `auth:true` 的 JWT 请求；OpenAPI Token 401 不应触发用户 refresh。
- 切换子账号时必须清空旧账号的库存、密探、关注和事件状态后重新加载。

### 14.1 分端侧边栏偏好

`GET` 和 `PUT /v1/nav/preferences/{mode}` 使用 YuanHub JWT。`mode` 允许 `desktop`（电脑和平板，视口宽度 ≥768px）和 `mobile`（手机，≤767px）。GET 缺少记录时返回 `version: 0` 与空的 `hidden_items`，无需写入数据库。PUT 请求示例

```json
{"schema_version":1,"expected_version":0,"hidden_items":["inventory","star"]}
```

成功响应使用 `ApiResult`，`data` 包含 `layout_mode`、`schema_version`、`version`、`hidden_items` 和 `updated_at`，并设置 `Cache-Control: no-store`。PUT 只接受示例中的三个字段。重复字段、重复或未知入口、无效类型及不在 `[0, 9007199254740991)` 内的整数版本返回 422。请求上限 4 KiB，超限返回 413。版本冲突返回 409。

可隐藏 ID 为 `operator`、`recruitment`、`inventory`、`star`、`cart`、`stronghold`、`taishan`、`battle_images`、`calendar`、`achievement`、`bonds`。Mongo 集合为 `hub_user_nav_preferences`。每个登录用户及端组合有一个文档，首次写入依赖 `_id` 唯一性，之后按该用户、端和 `expected_version` 原子更新并递增版本。

客户端按用户和端缓存上次成功快照，首次读取可用它预填侧边栏。服务器响应为准，读取失败时保留当前显示，初次读取且无缓存时显示所有原本可用的入口。弹窗需重试读取成功后才能保存。当前端在首次进入或切换时读取，超过 30 秒后随路由切换后台更新。打开设置或切到另一端编辑时按需读取。保存失败保留草稿，冲突后可确认读取最新设置再编辑。发布时先部署后端，再部署前端。

### 14.2 分端首页模块偏好

`GET` 和 `PUT /v1/today/preferences/{mode}` 使用 YuanHub JWT；`mode` 为 `desktop` 或 `mobile`。PUT 必填 `schema_version: 1`、`expected_version`、`hidden_modules`，可任选 `shown_modules`、`module_columns`，省略的可选字段保留原值。

`module_columns` 是按顺序排列的字符串二维数组。电脑端的外层为两列，手机端为一列。`[]` 表示恢复默认。可只传部分模块，但同一 ID 在整个数组中只能出现一次。可排序 ID 为 `key_resources`、`checklist`、`training`、`activities`、`redeem_codes`、`recent_harvest`、`private_items`。今日奖励、今日重点不可排序。

成功响应始终包含 `module_columns`，无记录或旧记录缺字段时为 `[]`。格式错误返回 422；乐观锁冲突返回 409，成功保存仍将当前端的 `version` 加一。完整请求与响应示例见[今日一览模块设置](today-preferences.md#api-与持久化)。先部署后端，再部署发送排序的前端。

## 15. 更新检查清单

后端接口变更时至少检查：

- [ ] 更新本文顶部后端 commit 与日期
- [ ] 对照所有 Controller mapping，确认方法、path、公开/JWT/OpenAPI/Admin 权限
- [ ] 对照 request/response DTO，确认字段名、必填性、枚举、范围和 raw/ApiResult/SSE 包装
- [ ] 对照异常处理器，确认 HTTP 状态与错误 envelope
- [ ] 对照 `OpenApiPermission`，同步新增/删除 scope
- [ ] 对照 `AccountEventService.publish` 调用点，更新 SSE 事件名和 payload
- [ ] 同步 `src/api/*` 封装、页面调用和相关测试
- [ ] v3 变更同步协议文档、JSON Schema 与 examples

## 下线的反馈广场接口

公开列表、相似查询、详情（`GET /v1/reports/public`、`/similar`、`/{id}`）与支持操作（`POST/DELETE /v1/reports/{id}/support`）已移除。管理员发布、取消公开与公开状态接口继续按原权限提供。

## 独立化极兼容补充

Current/PATCH增加独立huaji，catalog公开huaji_capabilities；完整接口、终点、30/31永久适配、分区/幂等和信息损失见[operator v4协议](./operator-growth-data-exchange-protocol-v4.md)。完整备份默认v4，旧v2/v3继续支持。

## 密探化极历程

名册卡片及密探编辑弹窗均提供「化极 → 历程」入口，使用 JWT 私有接口 `GET/PUT /v1/operator/{operatorId}/milestones?account_id=…&game=…`，响应禁止缓存。PUT 正文为 `{"expected_revision":0,"dates":{"star_1":"YYYY-MM-DD","star_2":"YYYY-MM-DD"}}`，完整替换该密探的确认日期；缺失／null 清除日期。

响应 data 包含 `account_id/game/operator_id/revision/milestones/first_recruitment`；每项历程含 `key/date/observed_at`（空值可能省略）。star_1 为首次获得，star_2 至 star_5 为适用大星级（3 星密探最多 star_4），awakening 仅对支持觉醒的密探开放。date 为北京时间日历日期，可手动确认或由快速升级自动填写；拒绝无效、未来和逆序日期。observed_at 是校正审计中首次记录到已持有且化极阶段达到或超过对应星级门槛的时间，觉醒仍取首次记录到已觉醒的时间；不自动转换为实际日期，也不回溯旧导入快照。

GET/PUT 响应的 `first_recruitment` 可空，存在时为 `{"date":"YYYY-MM-DD","pool_name":"卡池快照名称"}`。仅在同一用户、账号且招募档案 gameSnapshot 与请求 game 一致时读取未删除、有 acquiredDate 的招募记录；按 acquiredDate 最早、同日 sortOrder 最小选取该密探的记录，不以 createdAt 兜底。身份沿用招募投影：直接密探 ID、档案临时密探的 mappedAgentId、卡池 UP 名额的 operatorId；卡池名称保留所选记录的原快照名称。该字段仅为读取时建议，不写入历程。首次获得输入为空时显示“招募记录：日期 · 卡池名”和“采用”；点击只填草稿，仍需“保存日期”，已有手填日期优先。

快速升级 execute 仅对 huaji/awakening 在同一事务内自动补日期：huaji 从 from 跨过 `1/7/13/19/25` 门槛时，为适用的每个 star_N 填执行时北京时间当天；awakening 成功时为支持觉醒的密探填 awakening。只填空值，不覆盖已有日期；若高阶段已有更早日期则跳过该键。实际补入时历程 revision 加 1，无文档则创建 revision=1；同一 Idempotency-Key 重放不重复补记。手动修正、导入、迁移、扫描及共享成长关联密探均不触发；重置或撤销不回滚历程日期。

只有已保存的历程日期参与分段／累计天数计算。400 invalid_milestone 为输入错误；409 milestone_revision_conflict 保留草稿并要求重新读取核对；不可见账号／密探返回 404。存储隔离到登录用户、账号、游戏和密探，本体与 SP 不共用日期；保存不改练度、不扣库存。账号删除级联清理历程。现有名册 JSON 导入／导出与公开分享不包含这些日期。

历程弹窗以时间线展示适用阶段，仅显示可计算的分段／累计耗时（含同日 0 天），缺失日期时不重复显示“未知”。站内参考记录按北京时间日期合并展示，同日列出对应阶段，不同日期分别保留；参考记录不参与耗时计算。

人工验收：在桌面和手机名册打开一位密探的历程，检查时间线、日期输入与底部保存按钮；填写首次获得与二星日期，保存并重新打开应保留日期和天数；清空二星后隐藏无法计算的耗时，清空操作仍可保存。手机端阶段标题与输入纵向排列，确认窄屏无横向溢出且关闭、清空和保存可达。

人工验收（390px / 1440px）：为有日期招募记录且首次获得为空的密探打开历程，点击“采用”应只产生未保存草稿，保存后重开保留；手填日期后不再显示建议。快速化极升级跨过一个或多个大星级后重开历程，检查空日期补为北京时间当天、已有日期未变、高阶段更早日期阻止逆序补记；觉醒成功补 awakening，重置练度后日期保留。以上运行时交互与布局需人工确认。

### 邮箱月卡储备

`GET /v1/inventory/mailbox-reserve?account_id=...`、`PUT /v1/inventory/mailbox-reserve?account_id=...` 仅本人登录 JWT 可用，响应 `Cache-Control: no-store`。储备按游戏账号保存，与实际库存、奖励统计和库存交换档案独立，不计体力，不自动领取或随月卡档位变化。

PUT 请求为当前完整值（不是增量）：

```json
{"expected_version":0,"white_coin_mails":[{"count":20,"coins_per_mail":90}],"fu_chuan_mail_count":10}
```

响应 `data` 包含 `account_id`、`white_coin_mails`、`fu_chuan_mail_count`、`version`、`updated_at`。未建档为版本0、空行、符传封数0、时间null，GET不写入。白金币合计为各行 `count * coins_per_mail` 之和，普通符传为 `fu_chuan_mail_count * 3`（不是天机符传）。白金币初始参考90可修改，不同单封奖励分行记录。

白金币最多20行；每项封数、单封白金币为0至1000000整数，字段严格匹配。`expected_version` 为0至9007199254740990整数。非法输入422，无权/不存在账号404，版本冲突409；冲突保留草稿，确认放弃后重新读取。每次成功保存版本递增，覆盖当前记录，更新时间为服务端时间。删除账号同时删除储备。

月卡设置选择「还没领取」时从今天累计，旧余额不证明今天已计入。若今天的邮件已手工计入待领封数，选择「未领取，已计入封数」；PUT 可选 `manual_today_included`，值为不重复的 `coins`、`tickets` 数组，服务端为相应类型建立当日防重凭据。省略此字段时按今天未计入处理。旧客户端与新后端兼容，部署时先发布后端，再发布含新选择的前端。

操作入口：背包库存 → 邮箱储备。录入后保存；游戏内领取后手动改为剩余封数。未保存切换账号/离页需要确认，刷新关闭有浏览器离开提示。库存交换导入导出不包含邮箱储备。

## 兑换码（`/v1/redeem-codes`）

成功响应使用 `ApiResult` 信封。玩家从「今日一览」查看兑换码，维护人员从「管理工作台 → 兑换码管理」录入。今日页通过 `redeem_codes` 标识保存桌面和手机端的显示偏好。

| 方法和路径 | 参数 | 响应 `data` |
| --- | --- | --- |
| GET `/v1/redeem-codes` | 查询参数 `game` 必填，`account_id`、`event_id` 可选 | `{items: [{id, game, code, rewards, expire_at, redeemed?, event_id, event_date}]}` |
| PUT `/v1/redeem-codes/{id}/redemption` | 查询参数 `account_id` 必填 | `{code_id, redeemed: true}` |
| DELETE `/v1/redeem-codes/{id}/redemption` | 查询参数 `account_id` 必填 | `{code_id, redeemed: false}` |

`game` 为「代号鸢」或「如鸢」。列表仅返回已启用且满足 `start_at <= 当前时间 < expire_at` 的码，任一时间为空时省略对应边界。空 `expire_at` 表示过期时间未知。列表可匿名读取且禁止缓存，登录并提供本人同游戏的账号才返回 `redeemed`。未选择游戏账号时，今日页展示两个游戏的可用码并注明游戏。

提供 `event_id` 时，后端只返回该游戏中关联此活动的可用码。单项活动详情用此参数读取，账号缺失或游戏不符时只提供复制。日历页面沿用现有登录与内测访问规则。未关联时 `event_id` 为空。活动可在玩家日历中查看时，`event_date` 为用于打开月历详情的北京时间日期，取今天并限制在活动起止日期之间。活动停用或不可见时，`event_date` 为空，兑换码本身仍按自身有效期展示。

今日一览复用兑换码卡片数据，把当前账号未兑换且剩余时间在 `(0, 72 小时]` 的码加进「今日重点」。两个模块均开启时显示，点击定位到兑换码卡片。

`GET /v1/activity-calendar/subscriptions?account_id=…` 在 `data.game` 中返回账号所属游戏，零订阅时也会返回。

记录和取消兑换均需要 JWT 和内测访问资格。重复记录保留第一次的兑换时间，重复取消仍返回成功。标记时要求兑换码当前可用、与账号游戏相同。取消时删除当前账号和游戏的对应记录，包括目录已变为不可用的兑换码。非本人账号返回 404，账号与列表游戏不符返回 422，并发修改冲突返回 409。删除游戏账号时一并清理兑换记录。

### 兑换码管理（`/v1/admin/redeem-codes`）

所有管理接口均需要 JWT 和 `activity_calendar:write`。下表以 `/v1/admin/redeem-codes` 为前缀。共用录入字段为 `source_note?`、`source_url?`、`start_at?`、`expire_at?`、`event_id?`。

| 方法和后缀 | 参数或 JSON 正文 | 响应 `data` |
| --- | --- | --- |
| GET（无后缀） | 可选查询参数 `game` | `{items: [管理条目]}`，包含停用、未开始和过期条目 |
| POST（无后缀） | `game, code, rewards?, enabled?` 和公共录入字段 | 管理条目 |
| POST `/batch/preview` | `game, items: [{code, rewards?}], enabled?` 和公共录入字段 | `{items: [批量结果]}`，只读预览 |
| POST `/batch` | 与预览相同 | `{items: [批量结果]}`，逐行重新校验并插入 |
| PUT `/{id}` | `expected_version, rewards?` 和公共录入字段 | 管理条目 |
| PUT `/{id}/enabled` | `expected_version, enabled` | 管理条目 |

- 管理条目为 `{item, status}`。其中 `item` 含 `id, game, code, rewards, source_note, source_url, start_at, expire_at, enabled, created_by, created_at, updated_by, updated_at, version, event_id`。状态为 `available`、`upcoming`、`expired` 或 `disabled`。管理页通过 `GET /v1/admin/activity-calendar?game=…` 读取活动标题和选择项。
- 批量结果为 `{row, code, rewards, status, id?, message?}`，`row` 从 1 开始，按提交顺序编号。预览状态为 `ready`、`duplicate`、`invalid`，新增成功为 `created` 并返回 `id`。每批 1 至 200 条，共用启用状态、时期和来源。目录中已有的兑换码及批内后续重复行逐条返回 `duplicate`，有效行独立写入。重试时已入库的码会标为重复。
- 兑换码去除首尾空白后按游戏区分大小写并保持唯一，长度 1 至 120 字，内部不能含空白或控制字符。奖励和来源备注最多 1000 字。来源链接须为 HTTP/HTTPS，最多 2048 字。时间使用带时区的 ISO 8601 字符串，截止须晚于开始。新增默认启用。编辑可更新奖励、时期、来源及关联活动。录错游戏或兑换码时停用原条目，再录入正确条目。
- 新增、编辑、批量预览与提交均校验提供的 `event_id` 存在且属于兑换码的游戏，失败返回 422。批量录入共用一个活动。编辑省略 `event_id` 保留关联，传 `null` 清除。
- 请求不合法返回 422，单条新增重复或编辑版本冲突返回 409。业务错误响应为 `{error: {code, message}}`。上线时先部署后端，再发布今日页开关和管理入口。

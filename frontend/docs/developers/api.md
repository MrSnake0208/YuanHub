# API 参考

本页列出开发者接入接口及需要站内身份的备份接口。各接口的认证方式和授权范围分别说明。

## 认证与账号

| 类型 | 请求方式 | 使用范围 |
|---|---|---|
| 公共 | 不带 Authorization | 公共目录与公开协议文档 |
| OpenAPI Token | `Authorization: Bearer <OPENAPI_TOKEN>` | `/open-api/` 数据接口；绑定单一账号 |
| 成就目录只读 Key | `Authorization: Bearer <CATALOG_READ_KEY>` | 读取全站已发布成就目录 |
| 活动播报只读 Key | `Authorization: Bearer <CALENDAR_BROADCAST_KEY>` | 仅供授权服务读取[双服播报快照](./api-calendar.md#活动播报快照) |
| 普通 JWT | `Authorization: Bearer <USER_JWT>` | 站内账号、Token 管理与完整备份恢复 |
| Integration Token | `Authorization: Bearer <INTEGRATION_TOKEN>` | 管理员授权的诊断读取与 AI 分析；须有独立 scope 及 MAAYUAN 板块范围 |

这些 Bearer 凭据不能互换。JWT 仍受账号所有权及相关 Beta 策略限制。管理员权限不等于第三方 Scope；诊断集成仅开放下述读取和分析写入，不授予写目录、修改问题状态或内部运维能力。

带限流的 `/open-api/` 接口按 Bearer 凭据、HTTP 方法和路径分别计数；无 Bearer 凭据时按 IP。站内 JWT 仍按登录用户计数，指定按 IP 限流的接口（如成就目录）不变。

## 功能索引

| 模块 | 状态 | 参考 |
|---|---|---|
| 公共目录、库存、心纸与奖励 | 正式支持 | [库存及物品](./api-inventory.md) |
| 已发布成就目录 | 配置固定只读 Key 后启用 | [已发布成就目录](#已发布成就目录) |
| 成就扫描 | 公开精简目录，使用绑定账号的连接码增量更新状态和进度 | [成就同步](./api-achievement.md) |
| 密探当前状态、面板、标注、扫描与备份 | 部分支持（Token 完整备份缺失） | [密探及养成](./api-operator.md) |
| 招募档案读写与备份恢复 | JWT 与 Token 均支持 | [招募档案](./api-recruitment.md) |
| 活动日历与每日养成待办 | 正式支持所列受限能力 | [日历与养成待办](./api-calendar.md) |
| 星石背包 | Token 读取、逐颗修改及结构化同步 | [星石 API](./api-star.md) |
| MaaYuan 百宝箱诊断 | 需有效普通连接码与站点许可 | 本页「MaaYuan 百宝箱诊断」 |

## 第三方工具可用性

普通连接须有效、归属与用途确认仍满足要求，并具备操作对应的权限。站点可以暂停连接、下载、上传、作业匹配、联动执行或诊断接收。原版普通接口都包含档案信息或详细回执，需要下载开放。库存和密探导入、扫描、星石修改与同步、招募写入及上传回执还需要上传开放。每日待办完成仍需要下载。独立匹配只读本人全部游戏账号，诊断接收单独判断，两者均不要求下载。暂停不会撤销凭据，遇到 `feature_disabled` 请停止请求，保留原连接。

切站时请保留当前连接码和配对，沿用原权限。遇到 `operation_unavailable` 先暂停相应操作，提示用户在本站「账号与连接码 → 说明与选择」核对状态。不要自动换码、扩大权限或重新配对。专项诊断仍以工具端的主动选择为准，保留账号、连接与接收限制，无须在网页重复勾选。

### 仅上传单条记录

客户端已有完整输入时，可使用 `POST /open-api/v2/inventory/upload`（`inventory:write`）或 `POST /open-api/v2/operator/upload`（`operator:write`）。两者沿用各自 V2 交换文档，必须显式开启上传，不能从公开配置的布尔值推定已开放。请求头携带 `Idempotency-Key`，由 1–128 个英文字母、数字、点、下划线或短横线组成。

- 库存只接收一条奖励或局部快照，不接受站内保留的 `yuanhub:` 记录编号。密探只接收绑定游戏的单条局部快照，恰好一名密探。警告、过时快照或需人工决定的记录整项拒绝。
- 成功 204，业务失败 422，均无响应体。认证、资格、停用与限流按对应状态处理。无回执查询、下载或详细冲突报告。
- 同一连接及操作的请求键必须绑定原文档。网络超时后请先由本人核实，禁止自动重试、换键或切换旧接口。本人核实后可按原键原内容再次提交，不能据此推定库存余额。

## Scope 全表

从公共 `GET /user/open-api/permissions` 可读取当前枚举，成功 `data=[{scope,description}]`。

| Scope | 用途 |
|---|---|
| `inventory:read` | 当前库存读取 |
| `inventory:write` | 库存 V2 导入 |
| `inventory:export` | 库存 V2 导出 |
| `operator:read` | 密探 current、annotations、每日养成待办读取 |
| `operator:write` | 兼容密探 V2 导入 |
| `operator:export` | 兼容密探 V2 导出 |
| `operator:scan:write` | 密探 V3/V4/V5 受限扫描预览与提交 |
| `operator:daily-tasks:write` | 每日养成待办读取与完成勾选 |
| `operator:training-run:write` | 管理员预览：读取储备刷取计划、领取批次和提交实际完成次数 |
| `operator:panel:read` | 计算绑定账号已保存的密探面板，或预览配装与养成草稿 |
| `star:sync:write` | 完整星石结构化同步，不上传截图 |
| `achievement:sync:write` | 增量同步绑定账号的成就状态和进度 |
| `star:inventory:read` | 读取绑定账号的当前星石背包 |
| `star:inventory:write` | 逐颗新增、修改或删除绑定账号的星石 |
| `calendar:read` | 绑定账号游戏的活动与订阅读取 |
| `recruitment:read` | 读取绑定账号的招募档案、事件和批次，导出完整备份 |
| `recruitment:write` | 修改绑定账号的招募档案，预览和提交导入 |

## 响应和错误

普通成功示例：

```json
{"status_code":200,"data":{}}
```

`message` 可出现，也可因 null 省略。不要假定存在 `success` 或 `code` 字段。库存和密探导出直接返回协议文档；招募导出使用普通包装。部分传统 JWT 接口在 HTTP 200 中返回非 200 的 `status_code`，不能只检查网络成功。

领域错误示例：

```json
{"error":{"code":"schema_validation_failed","message":"字段或业务约束不满足"}}
```

认证失败或其他接口错误也可能是 `{"status_code":401,"message":"…"}`。客户端应支持这两种形式。

| HTTP | 处理建议 |
|---|---|
| 400 | JSON、分页或请求参数不合法；修正请求 |
| 401 | 凭据缺失、无效、过期或撤销；重新授权 |
| 403 | Scope、Beta 或账号边界限制；提示用户检查授权 |
| 404 | 资源不存在；部分无权限资源也返回 404 |
| 409 | 幂等、版本、预览或图片完整性冲突；按模块说明恢复 |
| 422 | Schema 或业务语义不满足；修正数据而不是盲目重试 |
| 429 | 资源限额；减少创建或按响应提示处理 |

仅连接中断、超时或可重试服务错误适合原样重试。不要更换幂等 ID 绕过冲突。此处不承诺尚未确认的统一请求速率配额。

## 已发布成就目录

`GET /open-api/achievements/catalog` 使用部署方提供的 `Authorization: Bearer <CATALOG_READ_KEY>`，无需用户账号。必填查询参数 `game` 接受 `代号鸢` 或 `如鸢`。

HTTP 200 的 `ApiResult.data` 与站内 `/v1/achievements/catalog` 一致，包含 `catalog_version`、`game`、`data_status`、`coverage`、`categories`、`entries`、`legacy_rewards`、`point_tracks` 和 `reward_filters`。

Key 缺失或错误时返回 HTTP 401，部署方未配置 Key 时返回 HTTP 503，`game` 缺失或无效时返回 HTTP 422。限流器按 IP 计数，超过每分钟 60 次时返回 HTTP 429 和 `Retry-After`。

## MaaYuan 百宝箱诊断

`POST https://api-hub.maayuan.com/open-api/maayuan/diagnostics`

使用 `Authorization: Bearer <现有连接码>`；本站开启普通连接与专项诊断接收后，有效的普通码可用，无新增 Scope，不提供匿名入口。工具端默认关闭专项诊断，由使用者主动选择发送。申请直传时本站可能已保存清单和事件，附件可能尚未传完。用户和绑定账号只从认证结果推导。认证发生在正文读取和 multipart 解析之前，保留既有账号可用性/Beta 校验。

请求为 `multipart/form-data`：一个 `manifest` 部分，类型 `application/json`，最多 64 KiB；零至三个同名 `files` 部分，类型均为 `image/jpeg`，每张最多 512 KiB。整个 HTTP 正文（含 multipart 边界、头及字段）最多 2 MiB；不允许其他部分。客户端文件名不保存。

```json
{
  "schema_version": 1,
  "event_id": "4146597c-ac5f-4c91-af76-81962ca24394",
  "run_id": "a3779a6b-6124-45ec-9e71-e816f364f485",
  "feature": "operator_info_collection",
  "client": {
    "resource_version": "1.0.0",
    "maafw_version": "5.0",
    "resource": "base",
    "ui_script": "traditional",
    "resolution": "1280x720"
  },
  "catalog": { "version": "1", "source": "remote" },
  "occurred_at": "<RFC3339 timestamp>",
  "outcome": "failed",
  "issues": [{
    "code": "collector_exception",
    "stage": "main",
    "reason": "resource_language_mismatch",
    "count": 1,
    "operator_ids": ["char_test"],
    "error_type": "ValueError",
    "stack": ["agent/collector.py:run:12"],
    "blocking_errors": [{ "code": "invalid", "field": "level" }],
    "section_status": { "disc_loadouts": "partial" },
    "ocr_samples": ["攻击力"]
  }, {
    "code": "identity_unresolved",
    "stage": "identity",
    "reason": "name_fuzzy_disc_unconfirmed",
    "candidate_operator_ids": ["char_007_lvmeng"],
    "ocr_samples": ["呂蒙"]
  }],
  "images": [{ "index": 0, "role": "name_area", "roi": [0, 0, 4, 4], "operator_id": "char_test" }]
}
```

协议采用严格白名单，所有层级拒绝未知字段、重复 JSON 键、null（背包 bag_cells 的 chosen 和 reading.count，以及下述 star_summary 明确允许的位置除外）、尾随 JSON、字符串数字和浮点整数。下表列出通用字段及 `operator_info_collection` 的规则；背包与星石的差异约束见下文对应章节。

| 字段 | 允许值及限制 |
|---|---|
| `schema_version` / `feature` | 固定为整数 `1`；feature 为 `operator_info_collection`、`inventory_bag_scan` 或 `star_backpack_scan`，按场景分别校验 |
| `event_id` / `run_id` | 标准 36 字符 UUID，服务端归一化大小写；重试必须复用 `event_id` |
| `client` | `resource=base|zh_tw`；`resolution=宽x高`，每边 1～8192；两个版本各 1～100 字符，仅字母、数字、空格及 `._+()-` |
| `client.ui_script` | 可选，枚举 `simplified`（简体）、`traditional`（繁体）、`mixed`（简繁混合）、`unknown`（无法判定）；仅发送判定枚举，不发送整屏 OCR 文字；不能传 null |
| `catalog` / `occurred_at` | `source=remote|cache|builtin`，版本同上；时间为带时区的 ISO-8601，最多 40 字符 |
| `outcome` | `failed|upload_failed|data_review` |
| `issues` | 1～32 项；`stage` 1～64 字符（文字、数字、空格及 `_ . -`），`count` 缺省 1，范围 1～10000 |
| `issues[].reason` | 可选，1～64 字符，匹配 `[a-z][a-z0-9_]{0,63}`；省略表示原因未知，不能传 null；客户端使用下表固定枚举，服务端只校验格式，不做枚举白名单 |
| `issues[].node` | 可选，1～64 字符，匹配 `[\p{L}\p{N}_\-·@ ]+`；额外允许契约保留值 `(direct)`。客户端取同阶段最后一个未命中的 reco 节点，无则省略 |
| `operator_ids` / 图片 `operator_id` | `char_` 后接 1～80 个字母、数字或下划线；每项 issue 最多 100 个 |
| `issues[].candidate_operator_ids` | 可选，缺省空数组，0～5 项且不得重复；每项匹配 `char_[A-Za-z0-9_]{1,80}`，按名称匹配相似度降序排列；不能传 null |
| `error_type` / `blocking_errors` | 异常类型最多 100 字符；最多 32 项阻塞错误，`code` 1～64、`field` 1～100 字符；仅字母、数字及 `_.[]-` |
| `stack` | 最多 32 行、每行最多 200 字符；仅项目相对文件、函数、正整数行号，不允许 `..`、绝对路径或变量值 |
| `section_status` | 最多 32 个键，键 1～64 字符，同上符号规则；状态为 1～32 字符的机器状态名，同上符号规则（例如 `partial`） |
| `ocr_samples` | 服务端校验不变：最多 20 个样本，每个 1～80 字符；只允许短文本、数字及有限标点；拒绝 URL、邮箱、凭据关键词、账号标识及长数字/十六进制串。身份类姓名样本的客户端限制见下文 |
| `images` | 缺省空数组，最多 3 张；`index` 按文件出现顺序从 0 连续编号；`role=disc_cells|main_panel|last_frame|name_area`（姓名区域）；`roi=[x,y,w,h]` 位于声明分辨率内，图片宽高必须与 ROI 的宽高一致 |
| `images[].trace_index` | 可选整数 0～63，必须小于 trace 长度；仅 `last_frame` 可带，指向该画面的轨迹步骤 |
| `images[].node_roi` | 可选四整数 `[x,y,w,h]`，x/y ≥0，w/h >0，完整位于 client.resolution 内；仅 `last_frame` 可带，与 trace.box 使用同一坐标系 |
| `trace` | 可选，缺省空数组，最多 64 步，按 t 非递减排列；连续相同 `(kind,node,stage,hit)` 由客户端折叠；摘要档和图片档均可发送 |

每个 trace 步骤的字段如下，均拒绝未知字段、null 与类型强转；越界或不合法的组合返回 422，JSON 结构/类型错误返回 400：

| 字段 | 约束 |
|---|---|
| `kind/node/stage/hit` | 必填；kind 为 `reco` 或 `action`，node 同 issues[].node；stage 同 issues[].stage；hit 必须为布尔值（识别是否命中 / 动作是否成功） |
| `n/t` | 必填整数；折叠次数 1～10000，首步相对会话开始毫秒数 0～86400000 |
| `dt` | 可选整数，末次与首次的毫秒差 0～86400000 |
| `algo` | 可选，仅 reco；1～32 字符，匹配 `[A-Za-z0-9_]+` |
| `score` | 可选，仅 reco；数值 -1～100000，最多 3 位有效小数，表示折叠段最高分 |
| `box` | 可选四整数 `[x,y,w,h]`，x/y ≥0，w/h >0，完整位于 client.resolution 内 |
| `text` | 可选，仅 algo 为 OCR 的 reco（不区分大小写）；1～32 字符，沿用 ocr_samples 的 OCR 字符与 SENSITIVE 隐私规则；客户端进一步仅发送 `[㐀-鿿]{1,8}` 或 `[0-9+%.]{1,12}` 且通过隐私过滤的短文本 |

节点名的普通正则不含括号；`(direct)` 是为兼容契约所述客户端兜底值而保留的唯一例外。`node_roi` 是资源配置的节点识别区域，`box` 是该轨迹步骤最后一次命中/最佳结果框，二者不能互相代替。服务端不推断或补写 issue.node 与图片 trace_index，客户端负责正确关联。

issue 的可选字段 `reason/node/operator_ids/candidate_operator_ids/error_type/stack/blocking_errors/section_status/ocr_samples` 可以省略，不能传 null。图片必须完整解码，每边最多 4096、总计最多 4,194,304 像素。旧 multipart 路径由服务端从新像素缓冲区重新编码 JPEG 去除元数据，存入本地私有目录，启用 COS 时转存私有桶；不产生公开媒体 URL。下述直传路径在读取时校验，不重新编码或上传，客户端须在直传前去除原始元数据，仍负责裁剪、遮挡与截图授权，不应发送完整日志、用户标识、账号名、绝对路径、token 或任意服务端响应正文。

身份类 issue（`identity_unresolved`）可在 `ocr_samples` 携带姓名 OCR 原文：客户端仅发送匹配 `[㐀-鿿]{1,8}` 的 1～8 个 CJK 汉字，最多 4 条，不含数字、字母或标点，无需已存在于密探目录；其他 issue 维持已知游戏字段的样本规则。姓名和候选在摘要档也发送，不依赖图片开关。带图档位的主界面姓名裁图使用 `name_area`，命盘格仍使用 `disc_cells`，总图数仍最多 3 张。

`operator_info_collection` 的 `issues[].code` 仅允许：`collector_exception`、`account_lookup_failed`、`annotations_failed`、`catalog_unavailable`、`navigation_failed`、`screenshot_or_ocr_failed`、`identity_unresolved`、`data_review`、`upload_network_failed`、`upload_http_failed`、`upload_rejected`、`upload_response_unverified`。

`reason`、`ui_script`、`candidate_operator_ids`、`trace`、issue 的 `node`、图片的 `trace_index/node_roi` 均是 v1 的可选兼容增量，`schema_version` 仍为 1。密探场景客户端只能使用下列原因；该场景服务端接受格式合法的未来 reason，前端遇到未知值显示原码。旧客户端可省略新增字段；旧工单缺少 `issues` 时继续使用 `issueCodes` 展示和筛选，无需回填。**必须先发布 YuanHub 后端，再发布携带新增字段的 MaaYuan 客户端**，否则旧后端会将新增字段视为未知字段并返回 400。

页面等待超时时，若资源为 `zh_tw` 而界面为 `simplified`，或资源为 `base` 而界面为 `traditional`，客户端以 `resource_language_mismatch` 代替 `page_timeout`。`mixed`、`unknown` 不据此判定语言不一致。详情将资源显示为简中/繁中，将界面简繁显示为中文。

诊断事件摘要包含 `resource`、`ui_script` 和逐项 `issues`（`code/stage/reason/error_type/count/operator_ids/candidate_operator_ids/ocr_samples`）；管理端额外返回可选 `issues[].node`。旧摘要缺少资源或界面简繁时为 null，缺少 `issues`、候选或样本时为空数组。诊断中心从公共密探目录的只读快照解析对象和候选中文名；未命中时保留原 ID。

新诊断不再生成反馈工单，不向上报用户提供沟通或追加消息入口。反馈管理队列、队列计数、用户自己的列表、反馈未读及 `/open-api/feedback/queue` 均排除 `source=maayuan_diagnostic`；保留的旧诊断筛选参数不会让这些工单重新进入列表。旧工单不迁移，按 ID 查看和原附件授权路径继续保留，仍按原 90 天保留期清理。

若 `catalog.version` 是 ISO 时间戳，客户端须移除日期中的 `-` 和时间中的 `:`，将 `YYYY-MM-DDThh:mm:ss.sssZ` 转为 `YYYYMMDDThhmmss.sssZ`。其他版本保持原值。

| `reason` | 中文说明 | 排查提示 |
|---|---|---|
| `resource_language_mismatch` | 资源语言与游戏界面不一致 | 用户所选资源（简中/繁中）与游戏画面文字不符，请让用户切换资源 |
| `page_timeout` | 等待目标页面超时（stage 即页面） | 资源语言与游戏界面不一致、弹窗遮挡、卡顿 |
| `enter_operator_page_failed` | 无法进入密探界面 | 起始界面不在主界面/导航失败 |
| `disc_plan_unknown` | 无法确认当前命盘方案 | 命盘页标签 OCR 失败 |
| `disc_tip_close_failed` | 无法关闭命盘单套提示 | 提示弹窗样式变化 |
| `disc_switch_unconfirmed` | 命盘方案切换未确认 | 点击未生效/动画过慢 |
| `disc_restore_failed` | 命盘原配置恢复失败 | 采集后未能切回原命盘 |
| `identity_changed_on_reread` | 数值补读时密探身份不符 | 补读期间页面被切换 |
| `page_arrow_failed` | 密探翻页箭头识别未执行 | 翻页按钮识别失败 |
| `list_boundary_unverified` | 无法复核密探列表边界 | 列表首尾判断失败 |
| `page_turn_unconfirmed` | 密探翻页未确认 | 翻页后身份未变化 |
| `return_first_limit` | 回到首位密探超过安全上限 | 列表过长或回滚失败 |
| `current_operator_failed` | 无法采集当前密探 | 见同次其他 issue |
| `form_identity_unconfirmed` | 切换形态后身份未确认 | SP/普通形态切换 |
| `form_switch_failed` | 形态切换或恢复失败 | 陈登/史子眇等双形态 |
| `form_tip_close_failed` | 无法关闭未解锁形态提示 | 未解锁形态弹窗 |
| `name_and_disc_unresolved` | 姓名 OCR 与命盘均无法确认密探 | 新密探未录入目录、OCR 失败 |
| `name_fuzzy_disc_unconfirmed` | 姓名仅模糊匹配且命盘未能唯一确认 | 新密探/命盘别名缺失（可在 YuanHub 补 aliases） |
| `unmatched_in_report` | 报告中存在未匹配密探 | 新密探/命盘别名缺失（可在 YuanHub 补 aliases） |
| `section_needs_review` | 部分字段待核对（见 section_status） | 数值/命盘识别不完整 |
| `server_marked_review` | 服务端标记部分接受或待核对 | 查看 YuanHub 待核对 |
| `screenshot_failed` | 截图失败 | 模拟器/ADB 异常 |
| `ocr_failed` | OCR 识别异常 | OCR 模型/资源问题 |
| `catalog_load_failed` | 本地与远程密探目录均不可用 | 网络 + 内置目录损坏 |
| `account_lookup_failed` | 连接码绑定账号查询失败 | 连接码失效/网络 |
| `annotations_failed` | 养成状态读取失败 | 连接码无读取权限 |
| `upload_network_error` | 上报网络错误 | 网络 |
| `upload_http_error` | 上报 HTTP 错误 | 服务端状态码 |
| `upload_rejected_by_server` | 服务端拒收（见 blocking_errors） | 数据不合规 |
| `upload_response_invalid` | 上报响应无法验证 | 响应格式异常 |
| `upload_auth_missing` | 在线上传认证缺少连接码或地址 | 配置问题 |
| `active_only_requires_sync` | “仅更新养成中”未开启同步/连接码 | 配置问题 |
| `unknown_scan_mode` | 未知扫描模式配置 | 配置问题 |
| `unexpected_exception` | 未分类异常（看 error_type/stack） | 开发排查 |
| `task_failed_no_detail` | 任务失败但未记录具体原因 | 开发排查 |

### 背包漏扫与数量可疑诊断（schema_version=1）

背包扫描后，若物品页（`snapshot_list=tab1`）的天机符传 `tianjifuchuan` / 符传 `fuchuan` 任一未识别，或发现数量可疑格，使用 `feature=inventory_bag_scan`，通过下述 **intent → 逐张上传 → complete** 流程上传按扫描顺序裁剪的物品格区域原始 JPEG 和可疑数量读数。沿用严格字段、UUID、client、版本、时间、图片尺寸和隐私规则。

| 字段 | 背包场景专用约束 |
|---|---|
| `catalog` / `outcome` | `source` 必须为 `builtin`；version 使用背包物品索引 metadata 版本或文件摘要前缀，符合上述版本格式；outcome 仅 `data_review` |
| `issues` | 1～2 项，每种 code 最多一次：`bag_item_missing` 保持 `stage=bag_tab1`、`count=1`（可缺省），reason 为 `tianjifuchuan_missing` / `fuchuan_missing` / `both_missing`；`bag_count_suspect` 的 stage 为 `bag_tab1` / `bag_tab3_1` / `bag_tab3_2`，reason 为 `page_conflict` / `threshold_disagree` / `edge_zone` / `mixed`，count 为 1～64 且等于 bag_cells 长度。两条同时出现时 stage 必须相同（bag_tab1） |
| `bag_cells` | 有 `bag_count_suspect` 时必填，1～64 格；否则必须省略。格和读数的字段见下文 |
| issue 其余字段 | 集合/映射仅允许空值或缺省；`error_type`、`node` 必须省略；仍不允许 null，不携带密探 ID、候选、OCR 样本或异常明细 |
| `images` | 1～12 张，`index` 按扫描页序从 0 连续，role 全为 `bag_page`；每张 JPEG ≤512 KiB；roi 为整张截图内的物品格裁剪框，位于 resolution 内且宽高与图片一致；必须省略 `operator_id`、`trace_index`、`node_roi` |
| `trace` / 日志 | trace 可省略，提供时沿用原规则；可选脱敏日志沿用直传 log 规则，无需附带 |

`bag_item_missing`、`bag_count_suspect`、`bag_cells` 和 `bag_page` 仅供背包场景使用；背包场景拒绝密探 code/role。`operator_info_collection` 的原 code 集合、四种 role、最多 3 张图及其余校验不变；旧 multipart 的三图和 2 MiB 限制不扩展。

每个 `bag_cells` 对象必须且只能含：`entity_type`（`item|agent`）、`entity_id`（`^[a-z0-9_]{1,64}$`）、`chosen`（整数 0～99999999 或显式 null，null 表示不可信、不上报库存）、`reasons`（`page_conflict|threshold_disagree|edge_zone` 的非空不重复子集）、`readings`（1～8 项）。每项 reading 必须且只能含：`image_index`（images 中存在的整数 index）、`count_box=[x,y,w,h]`（整帧坐标，x/y ≥0、w/h >0 且完整位于 client.resolution 内）、`count`（整数 0～99999999 或显式 null）、`raw`（`^[0-9]{0,8}$`）、`score`（数字 0～1，客户端保留 3 位小数）、`source`（`primary|fallback`）。只有 chosen 和 reading.count 允许 null；不携带账号名、连接码或 OCR 文本。manifest 编码后仍 ≤64 KiB，超限时客户端从末尾截去多余 bag_cells 并同步修正 issue.count，不能保留空列表的数量可疑 issue。

问题组按 `inventory_bag_scan|bag_item_missing|<reason>|stage:bag_tab1` 生成签名，无需非空 operator_ids。诊断中心显示「背包识别 · 背包漏扫 · 原因」，原因筛选提供上述三项中文标签，图片按「背包页面 · 第 N 页」逐张放大查看。权限、每账号每日 30 包/20 MiB、用户每分钟 6 次/每日 100 次、10 GiB 全局预算及保留期均沿用。

数量可疑签名为 `inventory_bag_scan|bag_count_suspect|<reason>|stage:<stage>`，subject 取 stage，累计次数和复发规则沿用。bag_cells 保存在原事件文档中，仅管理端事件详情额外返回；非管理端内联 manifest 不增加该字段。证据表按物品/密探显示目录中文名（未知时 ID），列出图片索引、count/raw/score/source、chosen（null 为「未采用」）与「翻页读数不一致 / 阈值读数不一致 / 底部边缘」；读数点击后在原放大图标出 count_box，图片不可用时保留坐标。列表原因文案为「翻页读数不一致 / 阈值读数不一致 / 底部边缘读数 / 多种原因」，code 显示「背包数量可疑」。旧事件不显示数量表，窄屏仅在表格内部横滚。

发布顺序：先部署 YuanHub，再发布 MaaYuan。旧 Hub 收到新 feature 返回 422；MaaYuan 必须吞掉诊断上传失败，不影响库存任务，不用旧 multipart 承载整组背包图片。

### 星石背包诊断（schema_version=1）

星石识别未完成、容量校验失败或同步失败时使用 `feature=star_backpack_scan`，沿用诊断 intent → COS 上传 → complete 通道。`catalog.source` 固定 `builtin`；version 使用包内 `agent/runtime/star_ocr/star_catalog.json` 的版本字段，无版本时取文件内容 SHA-256 前 16 位。完全成功、用户手动停止或未填写连接码时客户端不上报；每次运行最多一个事件。

`issues` 为 1～3 项，code 不重复，count 必须为 1。只有同步失败时 outcome 为 `upload_failed`，含识别未完成或容量校验失败时为 `failed`。所有 issue 的 operator_ids、candidate_operator_ids、error_type、node、stack、blocking_errors、section_status、ocr_samples 必须为空或省略（沿用现有 null 限制）。

| code | stage | reason |
|---|---|---|
| `star_scan_incomplete` | `star_navigation` / `star_main` / `star_sub` / `star_experience` | 必填，匹配 `[a-z0-9_]{1,64}`，如 `forward_settle_timeout` / `experience_not_captured` / `unknown` |
| `star_capacity_mismatch` | `star_capacity` | `count_mismatch` / `capacity_unread` |
| `star_sync_failed` | `star_sync` | `http_401` / `http_403` / `http_409` / `http_422` / `network` |

trace 可省略或为空，非空时沿用原校验。images 为 0～4 张，role 只能为 `star_page`，operator_id、trace_index、node_roi 必须省略；roi 为不含顶部玩家信息栏的星石列表区域，优先取出问题的一页及前一页。直传单图限额和尺寸校验不变；旧 multipart 仍最多三张、总请求 2 MiB，四图必须走直传。

仅该 feature 可带可选顶层对象 `star_summary`；该字段本身不能为 null，其他 feature 即使传 null 也拒绝。对象字段固定如下，所有层级拒绝未知字段、类型强转和自由文本，不接收星石名称、OCR 原文、连接码或账号 ID：

| 字段 | 约束 |
|---|---|
| `main` / `sub` | 各为 `{count,complete,pages}`；count、pages 为 0～999 整数，complete 为布尔值 |
| `experience` | `{orange,purple,white,captured}`；三种数量各为 null 或 0～99999999 整数，captured 为布尔值 |
| `capacity` | `{current,capacity}`；各为 null 或 0～999 整数 |
| `warnings` | 最多 16 项，各匹配 `[a-z0-9_]{1,64}` |
| `error` | null 或 `{stage,code}`，两项各匹配 `[a-z0-9_]{1,64}` |
| `timing` | null 或 `{navigation_ms,total_ms}`，各为 0～600000 整数 |
| `settle` | null 或 `{max_ms,last_settle_ms,comparisons}`，各为 0～600000 整数 |

上述对象内字段均须提供；null 仅允许在表中标明的位置。摘要随现有私有 manifest 保存和返回，管理端从 manifest 读取并按主星、辅星、经验星曜、容量、警告/中止、耗时和页面稳定检测显示表格；未知数量显示「未知」，不当作零。截图显示「星石页面 · 第 N 张」，沿用放大、过期和加载失败重试。

星石每账号每日 30 包 / 20 MiB，使用独立 `:star_backpack_scan` Redis 计数，不占用密探/背包原有包数及字节计数。用户级每分钟 6 次 / 每日 100 次请求限制、10 GiB 全局存储预算及 30/90 天保留期继续共用。问题签名为 `star_backpack_scan|<code>|<reason>|stage:<stage>`，与背包隔离；无需修改 MongoDB 事件/问题组结构或迁移。

管理端 `GET /v1/admin/maayuan-diagnostics/issues` 省略 `feature` 时展示全部三类 MaaYuan 问题，也可指定其中一类。选择 `reward_screenshot` 单独查看网站奖励截图。列表、状态与原因计数、页头统计均按所选范围计算。MaaYuan 连接码不能提交奖励截图。集成令牌只读权限见[诊断中心管理与 AI 集成](#诊断中心管理与-ai-集成)。

此接口返回真实 HTTP 状态，成功正文不使用 `status_code/data` 包装：

```json
{"status":"accepted","event_id":"4146597c-ac5f-4c91-af76-81962ca24394"}
```

| HTTP / status | 含义和客户端动作 |
|---|---|
| 200 / `accepted` | 已保存私有诊断事件，并累计到对应问题组 |
| 200 / `duplicate` | 同一事件已接收，不再创建事件、累计次数或绑定新附件 |
| 200 / `accepted_without_images` | 全局诊断图片预算不足，摘要及 manifest 已接收；不要重发图片 |
| 400 / 413 / 422 | 请求结构、大小或字段/图片无效，永久失败；错误正文为 `{"error":"..."}` |
| 401 / 403 | 认证或账号策略失败；检查连接码及所属账号 |
| 429 | 按 `Retry-After` 秒数延后，保持原 `event_id` |
| 5xx / 网络失败 | 可延后重试，保持原 `event_id` |

配额在 Redis 中按认证用户计数：每个 60 秒窗口最多 6 次请求、每天最多 100 次请求；同一用户下每个子账号每天最多 30 包、图片原始上传字节最多 20 MiB。日界线为 UTC 00:00；重复请求仍消耗用户请求配额，已确认重复的事件不再消耗子账号包/图片配额。输入非法请求也可能消耗用户请求配额；Redis 不可用时返回 5xx，不绕过配额。

诊断图片和运行日志自首次收件起保留 30 天，event、manifest 和事件摘要保留 90 天。直传从服务端登记意图起计时，后续完成或重试不续期，旧附件沿用已有截止。每小时清理过期事件及私有资产，读取即时拒绝过期数据；事件在保留期内保留图片引用的角色信息以提示过期，不提供已删除文件。原有诊断工单的 90 天清理继续运行，不批量迁移或主动删除旧数据。`event_id` 幂等标记独立保留，避免过期重试重新累计。图片全局硬预算仍为 10 GiB，multipart 按重新编码后的字节预留，直传按声明 size 预留；事务失败清理本次未被已提交事件引用的媒体。

### 诊断图片直传国内 COS

manifest 字段与 `schema_version=1` 保持不变。新反馈截图使用本地私有目录，此流程适用于 MaaYuan 诊断图片和可选运行日志。两步接口复用上述连接码鉴权和用户请求配额，认证在正文读取前完成；complete 不再消耗子账号包/图片日额度。

1. `POST /open-api/maayuan/diagnostics/intents`，`Content-Type: application/json`，正文最多 68 KiB（内层 manifest 仍最多 64 KiB）：`{"manifest":{...},"uploads":[{"size":5934,"content_md5":"<16 字节 MD5 的 24 字符规范 Base64>"}]}`。uploads 必须与 manifest.images 按下标一一对应（密探 0～3 张、背包 1～12 张、星石 0～4 张），size 为整数 1～524288；拒绝未知字段、重复键、null（bag_cells 的 chosen / reading.count 和 star_summary 上述位置除外）与类型强转。子账号 packet/字节额度按声明 size 之和计；服务端在本步即预留图片额度、创建事件和问题组，图片为 pending，manifest 本地保存。
2. 成功 200 返回 `{"status":"accepted","event_id":"...","uploads":[{"index":0,"method":"PUT","url":"https://<bucket>.cos.<region>.myqcloud.com/diagnostics/images/med_xxx.jpg?...","headers":{"Content-Type":"image/jpeg","Content-MD5":"...","Content-Length":"5934"},"expires_in":600}]}`。额度不足的 `accepted_without_images`、去重的 `duplicate` 返回空 uploads。COS 未启用返回 409 `{"status":"direct_upload_unavailable"}`；密探场景仅在明确不支持直传时才可改用原 multipart 接口。接收关闭返回 404 和 `diagnostic_request_rejected`，此时停止发送，不切换接口或重放。背包场景按上节要求跳过失败。
3. 客户端向每个 URL 直接 PUT 对应字节，按响应 headers 发头；签名覆盖对象 key、Host、Content-Type、Content-MD5、Content-Length。URL 必须是 HTTPS、默认端口或 443、主机以 `.myqcloud.com` 结尾、无 userinfo；不跟随重定向，单张超时 15 秒，失败不重试该张，继续下一张。URL/签名不得记录到日志、诊断或本地包。
4. 全部尝试后，`POST /open-api/maayuan/diagnostics/{event_id}/complete`，同一连接码认证，JSON 正文 `{}`。只允许事件所属用户及绑定账号调用，重复调用幂等。服务端对 pending 图片只用 HEAD 核对存在性和大小，不下载正文。ready 表示大小符合声明和限额，尚未校验内容。不存在为 missing，大小不符先删除对象再记为 invalid，missing/invalid 释放预留额度且不重复释放。返回 `{"status":"completed","images":[{"index":0,"status":"ready"}]}`，图片状态可为 ready/missing/invalid。未调用 complete 的图片保持 pending。

管理端和 open-api 均通过鉴权媒体接口取图，事件详情不返回 COS 直链。网页打开事件时会请求所有未过期的 ready 图片。后端每次读取 COS 图片时有界下载并完整校验 JPEG、ROI 尺寸、像素限制和解码完整性。校验失败不返回图片，不改写上传状态，预算在到期清理时释放。

COS 配置沿用 `share.media.cos.*`，区域由部署方指定。签名有效期配置为  `put-url-ttl-seconds=600`、`get-url-ttl-seconds=300`。桶私有读写，无需 CORS（客户端非浏览器，网页经后端取图）；CAM 仅授予目标桶诊断前缀的 PutObject/GetObject/DeleteObject/HeadObject。管理员须核对 `diagnostics/images/` 和 `diagnostics/logs/` 的生命周期，确保不会提前删除 30 天内仍有效的材料。孤件、历史版本和未完成分片另行核销。后端需要访问对象存储，用于 complete 的 HEAD、按需读取图片和日志、旧 multipart 转存及删除。配置项、环境变量与部署边界见[私有材料留存与盘点](https://github.com/MrSnake0208/YuanHub/blob/main/backend/private-retention.md)。

#### 可选运行日志

`POST /open-api/maayuan/diagnostics/intents` 可在 manifest、uploads 同级增加 `"log":{"size":12345,"content_md5":"<规范 Base64 MD5>"}`。每事件最多一份；日志由客户端脱敏，必须为 UTF-8 纯文本经 gzip 压缩。声明 size 为整数 1～4194304（4 MiB），MD5 与图片规则相同；非法声明沿用 422，未知字段、null 和错误类型沿用 400。不带 log 的旧请求保持原行为。

图片与日志压缩字节合计消耗同一次 packet 字节配额，并共同预留 10 GiB 全局图片预算。仅 accepted 且带 log 时响应增加 `log_upload:{method:"PUT",url,headers:{"Content-Type":"application/gzip","Content-MD5":"...","Content-Length":"12345"},expires_in:600}`；预算不足仍为 accepted_without_images，uploads 为空且没有 log_upload；duplicate 也不返回日志上传地址。签名 URL 不入库、不写日志，DTO 的 toString 也不包含 URL。

complete 请求仍为 `{}`，支持没有图片、只有日志的事件。服务端只用 HEAD 核对声明大小，状态规则同图片。管理端读取时校验 gzip、解压上限 16 MiB 和 UTF-8，内容无效时返回 404。事件有日志时响应增加 `log:{status:"ready"}`（或 missing/invalid），无日志时省略。状态变更和预算释放与图片共用事务条件更新；COS 临时故障保留 pending，允许重试。日志与图片自首次收件起保留 30 天，复用每小时过期清理。

旧 multipart 通道不支持日志。发布顺序为先部署 YuanHub，再发布 MaaYuan；客户端带 log 的 intent 遇到旧服务端 400 时，去掉 log 重试一次，回退 multipart 时也不带日志。

### 诊断中心管理与 AI 集成

管理页面为 `/maayuan-diagnostics`，权限复用 MAAYUAN 板块的运营岗位范围（含超级管理员），与原未分派诊断工单的工作台可见判断一致。下表中管理端基路径为 `/v1/admin/maayuan-diagnostics`（JWT），AI 基路径为 `/open-api/maayuan-diagnostics`（Integration Token）。成功 JSON 沿用 `{status_code:200,data:...}`；无权限返回 HTTP 403，过期或不存在的事件/媒体返回 404。媒体返回文件流，禁止缓存。

| 方法与相对路径 | 语义 |
|---|---|
| `GET /issues` | 可选 `feature`，省略时仅看 MaaYuan。`status=NEW|FIXED|IGNORED|ALL`（默认 NEW）、`reason` 精确匹配组的 `reason` 或 `reasons`、`q` 搜索 subject/OCR 样本/目录中的中文名或别名（最多 100 字符）；`sort=lastSeen|count|firstSeen`（默认 lastSeen，倒序）；`page` 从 1 开始、每页 1～100，管理端参数 `pageSize`、AI 参数 `page_size`，默认 20 |
| `GET /issues/{id}` | 问题组、近 90 天去重用户数、最近 20 条事件摘要、对象/候选及最近事件涉及密探的中文名与 `subject_in_catalog`；OCR 对象按目录名称或空白/逗号等分隔的别名精确匹配，其他对象返回 null |
| `GET /events` | 必填 `feature`，按收件时间、事件 ID 升序分页。可传 `after`（严格晚于指定 RFC 3339 收件时间）或 `cursor`，两者互斥。两端均使用 `pageSize`，默认 50，范围 1～100。返回 `items[{id,created_at,summary}]`、`next_cursor` 和 `has_more`，按功能分别保存最后一个非空页的游标 |
| `GET /events/{eventId}` | 完整事件摘要、内联 `manifest` JSON、`images[{asset_id,role,operator_id,issue_index,expired,status,url?}]`；`operator_id` 可空，来自 manifest 对应图片，旧事件仅在读取时从已保存的 manifest 回填、不写回数据库；status 为 pending/ready/missing/invalid，旧数据缺省 ready；管理端和 AI 均省略可选 url；不返回上报用户或账号 ID；协议没有明确 issue 关联时 `issue_index` 为 null |
| `GET /events/{eventId}/media/{assetId}` | 校验资产属于事件、仍在保留期且为私有诊断文件后返回文件流；不可跨事件访问 |
| `GET /events/{eventId}/log`（仅管理端） | 与 media 相同的 MAAYUAN 岗位权限，返回解压后的 `text/plain; charset=utf-8`，禁止缓存；无日志、pending/missing/invalid 或已过期均为 HTTP 404；校验资产 owner、事件引用和私有存储 |
| `PATCH /issues/{id}`（仅管理端） | `{status,note?}`，status 必填，备注最多 4000 字；记录操作人与时间，省略 note 保留原备注 |
| `PUT /issues/{id}/analysis`（仅 AI） | `{summary,suggested_action,source,model?}`；必填字段不为空，长度分别最多 4000、40、40，model 最多 120；仅替换 `agent_analysis`，不修改 status |

集成令牌必须包含 `MAAYUAN` 和 `diagnostics:read`。三类 MaaYuan 功能为 `operator_info_collection`、`inventory_bag_scan` 和 `star_backpack_scan`。读取网站奖励截图 `reward_screenshot` 时，服务端每次复核签发人当前的超级管理员身份。通过后可读取问题和事件列表、问题详情、含 `manifest.reward` 的事件详情及事件图片。普通诊断令牌或超管身份查询失败时，按功能筛选返回与无效功能相同的 400，读取具体问题、事件或图片返回与不存在相同的 404。所有集成令牌均不能给奖励截图写分析。

问题列表同时返回 `status_counts`、`reason_counts` 和 `pending_count/recent_event_count/regressed_count`。状态计数保留搜索与原因条件，忽略当前状态；原因计数保留搜索与状态条件，忽略当前原因。三项页头统计为全局授权范围内的待处理组数、近 7 天事件数、当前待处理且曾修复后复发的组数。

管理端列表新增可选 `resourceVersion`（非空且最多 100 字符），精确匹配问题组的 `resourceVersions`，可与功能、状态、原因和搜索组合；列表、分页、状态/原因计数和页头问题组统计遵守所选版本，近 7 天事件数按事件 `summary.resourceVersion` 精确统计。仅管理端列表返回 `resource_version_counts`：按当前功能汇总各版本涉及的问题组数，不受状态、原因、搜索及所选版本影响，同一问题组可计入多个版本。页面默认全部版本，版本选项按数字感知的文本倒序排列，切换版本回到第一页并清除旧详情，保留未保存备注的离开确认。

管理端 `GET /issues/{id}` 和 `PATCH /issues/{id}` 同样接受可选 `resourceVersion`，详情中的近 90 天用户数及最近 20 条事件先按版本筛选，再去重或截取；保存后返回的详情保留版本条件。问题组的状态、备注、累计次数、首次/最近出现时间及排序仍为跨版本口径，页面明确提示；标记已修复或忽略作用于所有版本，不生成独立的版本处理状态。分类沿用每组最近最多 10 个资源版本，不能视为完整版本历史或单版本故障率；发生记录仍受 90 天保留期限制。集成令牌接口不支持按资源版本筛选。

签名键为 `原因|对象`：原因优先 `issue.reason`，缺省使用 `issue.code`；仅 `identity_unresolved` 或 `data_review` 且有密探 ID 时使用 `op:<id>`（多个 ID 分组），identity_unresolved 无 ID 但有 OCR 样本时使用 `ocr:<第一条样本>`；其余 issue 有 node 时使用 `node:<node>`，无 node 时使用 `stage:<stage>`。身份类 `identity_unresolved` 的 operator/ocr_name 对象统一以 code 作为签名原因；同一事件中与非 collector_exception issue 有相同明确 reason 的外层 collector_exception 不参与分组，但完整事件摘要保留所有 issue；组的 `reason` 保存签名原因，新增 `reasons` 去重保存实际原因（缺省取 code，旧文档默认空数组），管理端与 AI 响应均返回该字段，原因计数仍按组的 `reason` 聚合。问题组 ID 为键的 SHA-1 十六进制前 24 位。同一事件内相同签名只计一次、合并阶段；operator 组的 `operator_ids` 只记录本组密探本人，不混入同一 issue 的其他密探；其余组记录进入该组的 issue 的密探 ID，按最近出现去重保留最多 10 个，旧文档缺省空数组，管理端与 AI 响应透传，详情环境区非空时显示「涉及密探」（优先目录中文名，否则原 ID）；最近去重 OCR 样本最多 8 条，MaaFW 客户端/资源/目录版本各最多 10 个，资源和界面简繁按事件计数。FIXED 后再次出现回到 NEW 并记录 `regressed_at`；IGNORED 仍计数但不自动重开。用户数只按仍保留的事件去重计算，不永久保存用户集合。

节点分组的 `subject_kind=node`、`subject=<node>`；operator/ocr_name 分支不变，无 node 的旧签名不变，不迁移历史组。问题组额外持久化最近去重最多 10 个 `nodes`，管理端在非空时返回。管理端标题为「节点 <node> · <原因>」。

上述 stage/node 分支中，issue.node 为 `(direct)` 时回退 `stage:<stage>`，避免跨阶段合组；nodes 聚合时过滤该值（含已有列表），服务端字段校验仍接受它。operator/ocr_name 分组规则不变。

仅管理端 `GET /events/{eventId}` 额外返回 `trace`（缺省空数组）、摘要 `issues[].node`、图片 `trace_index/node_roi`，以及可选 `log:{asset_id,status,size,expired}`（size 为压缩字节数，无日志时省略）。日志资产过期清理后保留事件引用，以提示日志已过期。证据区仅在有日志时显示运行日志小节，ready 可按需查看、下载 `<eventId>.log` 和复制；pending/missing/invalid 显示对应提示。日志文本以纯文本插值展示，不解析 HTML。详情抽屉以时间线展示步骤，突出当前组相关 issue 在同阶段最后一次未命中的节点，并为 last_frame 引用的步骤标「对应画面」。证据缩略图和大图叠加节点 ROI（黄色虚线）及识别框（命中绿 / 未命中红）；使用 resolution 坐标，并结合图片 roi 与 object-fit:contain 的实际内容区换算，缩放和容器尺寸变化时重新定位。旧事件无轨迹时明确显示未包含轨迹，证据加载、过期与重试行为保留。

`/open-api/maayuan-diagnostics/*` 的结构化响应不包含 `nodes`、`trace`、`issue.node` 或图片的 `trace_index/node_roi`。内联 manifest 同样省略这些字段。读取完整清单附件另需 MAAYUAN 板块处理权。

multipart 与 intents 两条入口均保存图片 `operator_id`，manifest 仍为 schema_version 1，并支持上述可选轨迹与节点字段。管理端证据区在 operator 组仅显示归属本组密探的截图；本组无图时提示实际归属，提供默认折叠的「仍然查看」。非 operator 组展示全部截图；每张截图标注密探中文名，目录无对应项时显示原 ID，缺少归属时显示「未识别密探」。

证据图片放大后，可用键盘 `←` / `→` 按当前证据展示顺序切换已就绪且已取得图片地址的截图，跳过过期、未就绪和加载失败的图片；到首尾停止，不跨发生记录或问题组。多图时显示当前位置和快捷键提示，Esc 仍关闭大图并恢复入口焦点。从数量读数打开的红色数量框只对应原图，切换图片后不沿用。

### 让 AI 只读反馈

在「账号与连接码 → 反馈 AI 只读接入」创建只读令牌，复制到 `yuanhub-feedback` MCP 的 `integration_token` 字段。原令牌过期时，在此创建一枚并替换旧值。此入口对超级管理员以及具有反馈运营或开发板块的账号可见。令牌仅含 `feedback:read`，读取范围随账号当前的工单权限调整。可在同一入口撤销单枚令牌。

### 让 AI 只读诊断

1. 管理员在「角色管理」为已激活的开发者勾选「MaaYuan 诊断只读」。授权覆盖所有玩家上报的 MaaYuan 诊断问题、事件摘要及诊断截图。
2. 开发者在「账号与连接码 → MaaYuan 诊断 AI 接入」创建个人令牌，将一次显示的密钥保存到 AI 客户端的密钥配置，复制接入说明给支持 HTTP 的 AI。
3. 使用 `Authorization: Bearer <INTEGRATION_TOKEN>` 调用 AI 基路径下的 `GET /issues?status=NEW&sort=count&page_size=3`。用返回的问题 ID 读取详情，再从事件的 `images` 中选择就绪、未过期的截图。只读账号可获取裁剪后的内联 manifest，完整清单文件与原始日志仅向有相应管理权限的账号开放。

JWT 端点 `POST /user/integration-tokens` 接受 `{"name":"MaaYuan 诊断 AI","scopes":["diagnostics:read"],"feedback_areas":["MAAYUAN"]}`。只有诊断只读角色的账号仅能签发此范围。令牌元数据与单枚撤销分别使用 `GET /user/integration-tokens`、`DELETE /user/integration-tokens/{tokenId}`，仅限令牌所有者。每次读取都会核验所有者当前的诊断只读角色或 MAAYUAN 运营权限。失去全部读取资格后返回 403，令牌已撤销或过期返回 401。分析写入另需 MAAYUAN 运营权限与对应的写入 scope。

| Integration Scope | 用途 |
|---|---|
| `diagnostics:read` | 读取上述问题、事件、内联 manifest 与私有媒体 |
| `diagnostics:analysis:write` | 写入 AI 分析；不授予问题状态修改或隐含读取权限 |

## 用户管理连接码（JWT）

第三方通常让用户在个人中心操作，不代管其登录凭据。以下不是 OpenAPI Token 自助扩权接口。

| 方法与路径 | 参数/请求 | 成功 data |
|---|---|---|
| `POST /user/open-api/token` | `{account_id,scopes,remark}` | `{token_id,token,account_id,account_name,remark,scopes,created_at}` |
| `GET /user/open-api/tokens` | 无 | 当前用户连接元数据数组，不含明文 |
| `GET /user/open-api/tokens/{tokenId}/secret` | 本人 Token ID | `{token}`；禁止缓存 |
| `GET /user/open-api/tokens/{tokenId}/first-sync` | 本人 Token ID | 首次同步状态；禁止缓存 |
| `PATCH /user/open-api/tokens/{tokenId}/scopes` | `If-Match`，正文 `{grant_scopes,revoke_scopes}` | 按明确选择增删权限，返回新版本，连接码不变 |
| `DELETE /user/open-api/tokens/{tokenId}` | 本人 Token ID 和 `If-Match` | 无业务数据 |

Scope 至少一个且不能重复或未知；每子账号最多五个 Token。创建与权限修改受 Beta 策略限制，撤销立即停止访问。常见错误 401/403/404/422/429。

列表和创建返回 `version`（带引号的条件值）、`authorization_version`、原持久化项 `stored_scopes`、授权上限 `granted_scopes` 与当前凭据权限 `scopes`。修改和撤销须原样传入所见 `version` 作为 `If-Match`。缺条件、旧全量替换或版本过期返回 409，请重新读取并确认。未提及项保留，撤销某项同时从上限移除。全部撤销请选择停止连接。站点暂停连接时仍可按原资格查看、缩权和停止。

YuanAssist 新建使用 `preset_kind=YUANASSIST`。基础项为 `inventory:read`、`inventory:write`、`operator:scan:write`。另传 `confirmed_scopes` 明确包含全部申请项及 `operator:read`、`operator:panel:read`、`recruitment:read`、`recruitment:write`、`star:inventory:read`、`star:inventory:write`、`recruitment:sync:read`、`recruitment:sync:write`。后两项仅限预设，不可直接填写。普通招募暂停和同步写许可仍各自生效。撤销基础项会暂停相应补项，恢复时需再次用 `confirmed_scopes` 确认完整上限。旧码无需重新绑定，保留原有明确授权。已有双向招募同步仅延续可验证的原配对，上传还需同一配对的成功上传回执和站点写许可。备注、旧预设标签和预设更新均不能单独授予新权限。

```bash
curl --fail-with-body "$BASE_URL/user/open-api/permissions"
```

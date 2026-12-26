# 库存及物品 API

状态：正式支持。[库存 V2 协议](../exchange-specs/inventory-v2.md)用于物品、心纸和奖励；心纸数量不表示拥有或养成密探。

## 公共目录

| 方法与路径 | 认证 / Scope | 参数 | 成功 data |
|---|---|---|---|
| `GET /v1/inventory/catalog` | 公共 / 无 | 无 | `{format,version,catalog_version,entities}` |
| `GET /v1/inventory/catalog/icons/{id}/{revision}.png` | 公共 / 无 | 使用实体条目的 `icon_url` | PNG 图片（无 JSON 包装） |
| `GET /v1/operator/catalog` | 公共 / 无 | 无 | `{format,version,catalog_version,entries}` |

目录版本不是 API 版本。结构与用途见[公共目录](../exchange-specs/catalogs.md)。道具条目可能附带 `category`、`aliases`、`icon_url` 和 `icon_link`。库存身份仍由 `entity_type` 与 `id` 决定。

## Token 接口

所有请求使用 `Authorization: Bearer <OPENAPI_TOKEN>`，账号由 Token 决定。

| 方法与路径 | Scope | 参数 / 请求 | 成功响应 |
|---|---|---|---|
| `GET /open-api/inventory/account` | 有效 Token，无额外 Scope | 无 | `ApiResult.data` 绑定子账号 |
| `GET /open-api/inventory/current` | `inventory:read` | 可选 `entity_type=item|agent` | `ApiResult.data` 当前库存数组 |
| `POST /open-api/inventory/import` | `inventory:write` | JSON 原始库存 V2 | `ApiResult.data={accepted,duplicates,history_only,superseded,warnings}` |
| `GET /open-api/inventory/export` | `inventory:export` | `include=current` 或 `current,rewards`；可选 `from,to` | 原始 V2 JSON，无 data 包装 |

`current` 数组项含 `user_id,account_id,entity_type,full_baseline_at,entries,updated_at`；`entries` 以实体 ID 为键，值含 `count,listed_baseline_at`。空数组是合法结果，未知数量不从奖励历史猜测。

导出默认只含当前快照；`from/to` 是带时区 RFC3339，用于奖励区间 `[from,to)`。导入的 `records[].account_id` 必须严格等于绑定账号；原文档中的 `user_id` 不被接受为归属依据。

站内和 Token 导出都从同一个数据库快照读取账号、库存和所选奖励。若所选奖励的发生时间晚于本次库存快照，接口返回 `409 export_reward_in_future`，并在 `error.record_id` 中标出该笔流水。核对发生时间后可重新导出，也可单独导出当前库存。

导出示例中的 `FROM_TIME` 和 `TO_TIME` 为带时区的 RFC 3339 时间戳。

```bash
curl --fail-with-body \
  -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/inventory/current?entity_type=item"

curl --fail-with-body \
  -H "Authorization: Bearer $OPENAPI_TOKEN" \
  -H 'Content-Type: application/json' \
  --data-binary @inventory-v2.json \
  "$BASE_URL/open-api/inventory/import"

curl --fail-with-body \
  -H "Authorization: Bearer $OPENAPI_TOKEN" \
  --get --data-urlencode 'include=current,rewards' \
  --data-urlencode "from=$FROM_TIME" \
  --data-urlencode "to=$TO_TIME" \
  "$BASE_URL/open-api/inventory/export" -o inventory-backup.json
```

示例变量定义见[第三方接入指南](./guide.md)。导入前用下载示例构造自己的文件、替换账号及合法 ID，不直接把示例当作生产库存。

## JWT 备份接口

网页库存页的「导入/导出」打开 DataExchangeDialog，导出范围与导入文本框不再分列在正文页签两侧。导入页签保留来源指引、文本/文件、示例、错误、导入统计与「刷新库存」和技术详情；底栏「确认导入」沿用直接写入流程，不生成预览。文件可含本人多个账号，按文件中的目标账号写入；完整快照可能覆盖已有数量，确认前先核对并备份。

「下载备份」包含当前账号的库存和全部奖励流水。拥有多个账号时，可在「更多下载方式」选择全部账号。页面收到完整 JSON 并检查库存 V2 格式后才生成文件，读取中断或格式不符时会显示错误。

盘点编辑、资源录入锁及账号重置关闭弹窗，账号切换仍检查录入草稿。关闭存在未导入文本的弹窗时提示「放弃未导入的内容？」，确认后清理；正在导入时不可关闭。文件及示例的迟到读取结果不能填回已关闭或新账号的弹窗。

这些是站内接口，要求普通 JWT、账号所有权及当前 Beta 资格；不能使用 OpenAPI Token。

| 方法与路径 | 参数 / 请求 | 成功响应 |
|---|---|---|
| `POST /v1/inventory/import` | 原始库存 V2 JSON，所有目标归本人 | `ApiResult.data` 导入统计 |
| `GET /v1/inventory/export` | `account_id=<OWNED_ACCOUNT_ID>` 或 `scope=all`；include/from/to 同上 | 原始库存 V2 |

```bash
curl --fail-with-body -H 'Authorization: Bearer REPLACE_WITH_USER_JWT' \
  --get --data-urlencode 'account_id=REPLACE_WITH_OWNED_ACCOUNT_ID' \
  "$BASE_URL/v1/inventory/export" -o inventory-backup.json
```

## 错误与恢复

401 凭据错误；403 Scope、Beta 或账号不匹配；404 账号不存在；409 同一 `record_id` 不同正文；422 entity_type/include、目录 ID、时间或业务约束错误。领域错误使用 `error.code/message`，部分错误带 `record_id/entry_id`。

`duplicates` 是相同正文重试，`history_only` 是只保留历史而不改变当前库存，`superseded` 是被更新基线覆盖。HTTP 200 仍须检查这些统计和 warnings。奖励增量不能作为快照，全量快照未列出条目可归零；详见协议覆盖语义。

## 修改获得数量（本人 JWT）

在库存「历史」中打开一条获得记录，点「改数量」，调整后一次保存。撤销删除后也可修改。记录编号、时间和来源保持不变，库存按原时间顺序重新计算。需要先更新全部后端实例，再发布前端。

`PATCH /v1/inventory/records/{recordId}/entries?account_id=…` 使用 JSON 正文，每次提交一条 `reward_delta` 中需要修改的条目。

```json
{"entries":[{"id":"baijinbi","count":3,"expected_count":5}]}
```

`entries` 非空，`id` 必须已存在且不能重复。`count` 是新数量，`expected_count` 是读取时的数量，两者均为 1–2147483647 的整数。不能新增、删除条目或填零。成功返回 `ApiResult.data = {entries:[{id,name,count,original_count,corrected}],inventory_revision}`，包含整条记录的所有条目。首次修改保留原值，改回原值后清除。原报告重传或用当前数量重新导入同一账号，其他字段相同时均计为重复，已保存的修改会保留。

以下情况返回 409，整笔修改均不生效。

- `entry_count_changed` 表示数量已变化，请重新读取记录，核对后再改。
- `mail_claim_not_editable` 表示数量与邮件储备关联，包括月卡邮件领取，不能单独修改。
- `entry_replay_conflict` 表示后续升级、使用或兑换已消耗这些数量，请核对后再调整。

## 修正心纸扫描（本人 JWT）

`PATCH /v1/inventory/records/{recordId}/entries/{entryId}?account_id=…` 提交 `{count, expected_count}`，两者都是 0–2147483647 的整数。只改该次快照中已有密探的持有数；DELETE 同路径并附加查询参数 `expected_count` 可撤销。成功返回 `ApiResult.data = {entry:{id,name,count,original_count,corrected},inventory_revision}`。流水列表的条目也返回修正状态；扫描原值若为零仍是有效原值。数量已变化或后续消费无法重放时返回 409，不会部分保存。

## 站内物品库存摘要（本人 JWT）

`GET /v1/inventory/item-summary?account_id=…` 返回 `inventory_kind_count`（数量大于零的物品种数）、`inventory_has_full_baseline`（是否有完整盘点）和 `inventory_recorded`。没有库存文档时录入状态为 `false`，有完整盘点或有效数量条目时为 `true`，已有文档但证据不足时为未知。首页用这个接口独立判断是否可以记账。

## 站内抽卡资源记账（本人 JWT）

`GET /v1/inventory/draw-resources?account_id=…` 返回账号、游戏、`inventory_revision`、`balances` 和同一版本下的 `earliest_backfill_at`。默认两张映射包含 `baijinbi`、`fuchuan`、`tianjifuchuan`、`zhuyu`、`jizhi`。可用 `agent_ids`（逗号分隔的 1–100 个不重复 ID）只查所选密探；仅接受当前账号游戏的目录密探。每种资源的补录边界取覆盖它的最近盘点与现存相关库存流水中较晚的发生时间；从未盘点时余额和边界均为 `null`。

`POST /v1/inventory/draw-resources` 要求 `account_id`、`game`、`operation_id`、`expected_inventory_revision`、`action` 和 `channel`。使用（`use`）与兑换（`exchange`）可追加 `occurred_at`。省略时用服务端现在。显式时间须带时区，精确到毫秒比较，严格晚于每种受影响资源的边界，且不晚于现在。兑换两侧在同一事务中生效。成功回执的 `effective_at` 是发生时间，`received_at` 是服务端接收时间。

`entity_type` 默认 `item`；显式 `item` 与省略的重试含义相同。道具必填 `ticket_id`、`quantity`。传 `agent` 时只允许 `use`，改传 `entries: [{id, quantity}]`，不可同时传 `ticket_id` 或顶层 `quantity`。明细限 1–100 条，密探 ID 不重复，数量为正整数且不超过已知余额。`channel` 为去掉首尾空白后 1–64 字的共同用途（如「化极」「觉醒」或自填描述）。补录须晚于所选密探中最晚的边界，冲突会指出限制补录的密探。

整批交易写为一条 `entity_type: agent` 的 `resource_delta`，每个条目数量为负，`acquisition_channel` 形如「心纸使用 · 化极」。记账、整笔删除和恢复仅影响库存，不改密探养成状态。

边界冲突返回 409 `draw_resource_backfill_too_early`，消息给出限制资源与排他边界；缺少盘点返回 409 `draw_resource_inventory_unknown`。未知字段、无效或未来时间、显式 `null`、为 `gain` 指定时间均返回 422。结果未知须连同原操作编号、版本及时间原样重试。等价时区偏移匹配同一请求，同一编号改时间返回 409。发布时先升级全部后端实例，再发布前端。

## 站内奖励补记（已计入库存）

仅本人 JWT 可调用以下端点，不对 OpenAPI 采集 token 暴露对应入口：

- `POST /v1/inventory/reward-annotations/preview`：正文为现有交换格式完整文档（当前实现 version=2），仅允许一个已拥有子账号的 `reward_delta`。响应 `{expected_inventory_revision, entries:[{record_id,entity_type,id,baseline_at,effective_at,history_only}], can_confirm}`，明细覆盖每个记录的每个条目。仅查询已持久化目录和库存，不触发目录惰性播种或任何库存写入；首次使用先正常加载公开目录。
- `POST /v1/inventory/reward-annotations`：正文 `{document, expected_inventory_revision}`，响应沿用导入回执 `{accepted,duplicates,history_only,superseded,warnings}`。归属来自认证；验证类型、数量、派遣体力、时间、目录与同键正文冲突。服务端不能核实游戏中的真实领取时间，玩家须如实填写，不自动改到基线前。

每个条目必须满足 `effective_at <= max(full_baseline_at, listed_baseline_at)`。预览只提示覆盖状态，不作为并发保证。确认在同一个 Hub Mongo 事务内重新校验归属/游戏、占用现有 inventory revision CAS，并逐条重新计算奖励效果；任何未覆盖项整批拒绝，回滚流水、revision 和账户写栅栏。成功仅保存标准奖励历史，不更改库存数量、更新时间或快照基线，但递增并发 revision，版本变化不等于资产变化。

错误 `annotation_baseline_missing` / `annotation_would_change_stock` 带 `record_id` / `entry_id` 定位；`inventory_state_stale` 表示预览后状态变化。玩家应回到盘点核对后重新预览，草稿保留，不强制 history_only。预览不可确认的响应仍包含所有条目，不能只检查一种碎片或账户整体基线。

并发写入尚未完成且结果无法确认时，返回 503 `annotation_result_unknown` 并保持原文档重试；不能把尚未提交的写冲突当作可以新建记录的明确拒绝。

同 record_id、同正文且现存记录为 history_only 的完整重试直接返回 duplicates，不要求旧 revision 再次匹配、不递增版本；同键异正文为 record_conflict，现存 applied 记录不能当作补记成功。部分重复只处理剩余新记录，并对整个提交保持事务一致性。网络/服务异常或回执不完整时冻结文档、record_id 与 revision 原样重试；只有明确拒绝后才能编辑并重建请求。

补记仍按普通交换格式保存/导出，不新增 stock_effect 输入或永久不入库的流水类型。删除或恢复旧盘点沿用现有按时间重放：先重放奖励时 stock_effect 可变为 applied，较晚盘点再校准数量；不能据此认为恢复后标记必回到 history_only。“只补记录”保证本次提交在覆盖基线下不重复入库，不排除日后历史重算。

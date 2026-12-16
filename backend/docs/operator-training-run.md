# 培养储备自动刷历练

自动刷历练仅向已激活的超级管理员和平台管理员预览（`operator_training_run:use`）。管理员在 YuanHub 为本人游戏账号启用一份已保存的储备方案。MaaYuan 从该账号的当前执行计划领取一批历练，结束后上报实际完成次数。支持经验、风火、地水和阴阳历练。铜钱历练不参与计算或领取。培养储备、方案保存和刷取估算继续面向有站点使用资格的普通用户。

## 数据格式

以下 JSON 展示成功响应的 `data` 字段。HTTP 200 沿用 `ApiResult` 包装，例如无计划时 OpenAPI 返回 `{"status_code":200,"data":{"run":null}}`。字段名均为 snake_case，时间为带时区的 ISO 8601 时间。下例为 RunDto，内嵌的 `open_batch` 为 BatchDto。

```json
{
  "run_id": "f782ef21-6f03-4354-bbe0-b7dedf372ce7",
  "status": "active",
  "reserve_plan_id": "a50d9d7c-b004-43aa-a640-b3b9d8a48fde",
  "plan_name": "未来主队",
  "created_at": "2026-12-01T08:00:00Z",
  "updated_at": "2026-12-01T08:01:00Z",
  "entries": [
    {"group_id":"experience","stage_level":8,"planned_runs":9,"completed_runs":3},
    {"group_id":"fh","stage_level":12,"planned_runs":2,"completed_runs":0}
  ],
  "open_batch": {
    "execution_id": "0efaaf4a-f394-494a-a049-6ca5f829e89e",
    "instance_id": "phone-a",
    "group_id": "experience",
    "stage_level": 8,
    "runs": 4,
    "status": "claimed",
    "claimed_at": "2026-12-01T08:01:00Z"
  }
}
```

每个 `(userId, accountId)` 至多一个当前计划。`run_id`、`execution_id` 为 UUID。计划状态为 `active`、`completed` 或 `cancelled`。每次创建或替换生成新 `run_id`，快照保留当时的方案名、历练层数和计划次数。`fh/ds/yy` 对应风火/地水/阴阳，层数为 1–12，`experience` 档位为 1–8。没有未结批次时 `open_batch` 为 null，否则状态为 `claimed` 或 `uncertain`。

## 网页端

路径前缀为 `/v1/operator/training-run`。所有请求都须登录并具备内测访问资格及管理员预览权限，携带查询参数 `account_id`。服务端校验账号归属。成功响应的 `data` 包含 `account_id` 和 `run`，能核实原计划和游戏时追加 `last_result:{status,actual_runs}`。

| 方法 | 路径（相对前缀） | 请求体及结果 |
|---|---|---|
| GET | 根路径 | 读取当前计划，未创建时返回 null。账号受限时只返回状态、当前批次的核对字段及能核实的上次结果。 |
| GET | `/review-accounts` | 无需传 `account_id`，仅列本人有未结批次、可停止任务或可核对上次结果的档案 ID、游戏及名称。仍查 Beta 与执行预览资格。 |
| PUT | 根路径 | `{reserve_plan_id, reserve_revision, entries:[{group_id,stage_level,runs}]}`，可选 `connection_id` 绑定新版执行连接。核对该账号储备工作区中存在方案且 revision 一致，然后新建或替换当前计划。 |
| DELETE | 根路径 | 将当前计划标记为 cancelled，保留已完成次数。尚无计划时返回 null。 |
| POST | `/batches/{execution_id}/resolve` | 恰好 `{actual_runs}`。管理员确认已领取满 30 分钟的 claimed 或 uncertain 批次，实际次数为 0–batch.runs 的整数，计数后关闭批次。 |

PUT 的 entries 有 1–48 项，每个 `(group_id,stage_level)` 只出现一次，每项 runs 为 1–999 的整数。未知字段、缺字段、无效类型和越界值均返回 422。方案缺失或版本变化返回 409 `reserve_changed`。有未结批次时不能替换或取消，返回 409 `batch_in_progress`。

新建与领取要求站点允许普通连接和联动执行。原版工具接口另需开启下载。关闭领取后已领取的批次仍可回写。普通连接关闭后只允许原有权限的本人在网页核对和停止。旧批次缺少可信领取连接或游戏信息时由本人核对。人工结算后停止派发剩余任务，继续执行需重新提交计划。

指定 `connection_id` 的任务改用单次派发，工具不必先读取计划。详见[单次派发及结果](../../frontend/docs/developers/api-operator.md#单次派发)。新旧路径都保存领取时的连接 ID、授权版本和游戏代次。不能以 `instance_id` 代替凭据归属。执行结果不会自动入库。

## MaaYuan OpenAPI

路径前缀为 `/open-api/operator/training-run`。三个刷取接口均要求 `Authorization: Bearer <连接码>`，并校验连接码所有者仍有内测资格和管理员预览权限。只有管理员可以给连接码授予 `operator:training-run:write`（code 20006，「按储备方案自动刷历练」）。失去管理员权限后，旧连接码也不能继续调用刷取接口，其他权限不受影响。

MaaYuan 完成每批刷取后还要导入奖励，因此同一连接码须同时具备 `inventory:write`（「库存数据写入」），缺少该权限时库存导入返回 403。账号仅取 Token 绑定值。查询串中的 `account_id` 不参与处理。请求体须恰好包含所列字段，未知字段返回 422。

| 方法 | 路径（相对前缀） | 请求体与成功响应 data |
|---|---|---|
| GET | 根路径 | 无请求体，返回 `{run: RunDto|null}`，响应头 `Cache-Control: no-store`。 |
| POST | `/batches` | `{run_id,execution_id,instance_id,group_id,stage_level,runs}`，返回 BatchDto。instance_id 为 1–64 个字符，runs 为 1–6 的整数。 |
| PUT | `/batches/{execution_id}/result` | `{status,actual_runs}`，返回 `{run: RunDto}`。 |

领取前先读取 active 计划，按条目的剩余次数 `planned_runs − completed_runs` 选择层数及次数，每次新领取生成一个 execution_id。计划不存在、非 active 或 run_id 过期时返回 409 `run_changed`。条目不存在或本批超过该条目剩余次数时返回 422。

同一账号同时只允许一个未结批次。原批次仍打开且 execution_id 和全部领取参数相同时，重试返回 HTTP 200 和该批次当前状态。对 uncertain 批次重放领取仍返回 uncertain。其它并发领取返回 409 `batch_in_progress`。关闭后再次领取同一 execution_id，或将用过的 ID 用于不同请求体，均返回 409。已关闭批次不会重新打开。

| 回执 status | actual_runs | 处理 |
|---|---|---|
| completed | 1–batch.runs 的整数 | 累加实际完成次数并关闭批次，允许部分完成。 |
| not_started | 0 | 关闭批次，计数保持原值。 |
| uncertain | 0 | 批次保留并标记 uncertain。后续领取、替换和停止须等玩家在网页确认。 |

所有条目完成后，计划状态变为 completed。原连接在原任务内重放相同的工具结算结果返回 HTTP 200，重复请求只读取当前进度。回执与已保存结果不一致、批次不属于当前账号或不存在时返回 409 `run_changed`。人工确认为零对应 not_started，大于零对应 completed。uncertain 可重复上报，只有网页 resolve 可关闭该状态的批次。长时间 claimed 不会自动到期、释放或计数。

## 并发、错误与奖励

当前计划保存在储备工作区文档，写入按所属用户、账号、储备 revision 和独立的执行计划版本做 Mongo 条件更新。领取时持久化唯一 execution_id，关闭时在同一个 Mongo 事务中写入最终回执和完成次数。回执跨计划替换保留，删除账号时与工作区一起清理。

领域错误格式为 `{"error":{"code":"batch_in_progress","message":"…"}}`。401 表示凭据无效，403 表示缺少权限或无访问资格。409 的 `run_changed` 要求重读计划或核对批次，`batch_in_progress` 需等待当前批次结算或手动确认，`reserve_changed` 需重新读取储备方案。422 `schema_validation_failed` 表示字段、类型、范围或剩余次数不满足要求。

MaaYuan 使用现有库存导入接口写入实际获得的奖励，需要连接码另有 `inventory:write` 权限。每批奖励的 `record_id` 固定为 `myshare:<execution_id>`。网络重试须重送同一记录正文，包括原奖励发生时间。同 ID 同内容只入账一次，同 ID 不同内容按已有库存协议返回冲突。刷取回执与奖励导入各自幂等。

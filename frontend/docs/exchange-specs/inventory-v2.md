# 库存数据交换协议 v2

状态：当前正式版本  
格式：`myshare-inventory-exchange@2`  
Schema：[`schemas/inventory-exchange-v2.schema.json`](./schemas/inventory-exchange-v2.schema.json)

本协议交换物品库存、密探心纸数量和奖励流水。它不交换密探养成状态、特别关注或目标。

## 1. 顶层文档

| 字段 | 必填 | 约束 |
|---|---:|---|
| `format` | 是 | 固定 `myshare-inventory-exchange` |
| `version` | 是 | 固定 `2` |
| `exported_at` | 是 | RFC 3339 时间 |
| `producer` | 是 | 见[公共约定](./common-conventions.md) |
| `catalog_version` | 否 | 1..128 字符 |
| `accounts` | 否 | 1..1000 项；账号 ID 不得重复 |
| `records` | 是 | 1..1000 项 |

顶层不得出现 `user_id`。一个文档可以包含多个调用者拥有的账号，但 OpenAPI Token 调用时只能引用 Token 绑定账号。

## 2. Record

公共字段：

| 字段 | 必填 | 约束 |
|---|---:|---|
| `account_id` | 是 | 目标子账号 ID |
| `record_id` | 是 | 1..128 字符的稳定幂等 ID |
| `record_type` | 是 | `reward_delta` 或 `stock_snapshot` |
| `entity_type` | 是 | `item` 或 `agent` |
| `acquisition_channel` | 否 | 1..64 字符；如 `背包`、`据点情报`、`派遣-洛阳` |
| `stamina_cost` | 否 | 仅派遣奖励允许，整数 0..2147483647 |
| `dispatch_hours` | 否 | 该条派遣奖励合计小时数，正整数，须同时提供 `stamina_cost` |
| `effective_at` | 是 | RFC 3339 业务时间 |
| `snapshot_scope` | 条件必填 | 快照使用 `full` 或 `listed`；奖励不得携带 |
| `entries` | 是 | 条目数组 |

### 2.1 奖励增量 `reward_delta`

- 表示一次实际获得量，`entries` 至少一项。
- 每个 `count` 是 1..2147483647 的整数。
- 不携带 `snapshot_scope`。
- 当 `acquisition_channel` 包含“派遣”时，可选填 `stamina_cost`。未知时省略字段，不能传 `null` 或用 0 代替。其他记录不得携带该字段。
- `dispatch_hours` 须满足 `9 × dispatch_hours ≤ stamina_cost ≤ 10 × dispatch_hours`。未知时省略，不传 `null`。例如 180 点体力可以对应 18、19 或 20 小时。统计优先使用记录的时长，旧记录沿用体力换算规则。
- 同一 `record_id` 重试时须保留体力和时长的原值或省略状态。先升级接收端，再启用发送端。
- 同一时间的记录先应用奖励，再应用库存快照。

示例：[`examples/inventory-reward-delta.json`](./examples/inventory-reward-delta.json)

### 2.2 库存快照 `stock_snapshot`

- `full` 替换该账号与 `entity_type` 的完整基线；允许空 `entries`。
- `listed` 只覆盖列出的条目；`entries` 至少一项。
- `count` 是 0..2147483647 的整数，0 表示明确记录为零。
- `entity_type=agent` 用于交换密探心纸数量，不表示拥有或养成密探。

网页手动盘点首次建立 `full` 基准时，即使已填写数量也必须勾选“核对全部库存”；分类编辑使用 `listed`，包含该分类明确为 0 的条目，不建立完整基准或覆盖其它分类。已有完整基准后的全量编辑继续使用 `full`。

示例：[物品全量快照](./examples/inventory-full-snapshot.json)、[心纸局部快照](./examples/inventory-listed-agent-snapshot.json)。

### 手动维护道具

`chendengzhiying`、`shizimiaozhiying`、`chuqiquegu` 是本站手动计数项，作为普通 `item` 存储，但不在自动背包扫描范围内：

- `full` 或 `listed` 未列出时均保留原值；清零必须显式提交 `count: 0`。未记录不是零，网站盘点留空时省略该项。
- 三项仅使用各自的 `listed_baseline_at`；站内 `full` 明确列出时也设置该项基线。自动扫描不推进它们的基线。较旧 `full` 可仅更新未被较新手动盘点覆盖的三项，其他物品与全量基线不回退。
- 连接同步、`producer.platform=maayuan`（忽略大小写）或 `maayuan:` / `myshare:` 记录不允许显式写入三项；`myshare:export:` 网站备份记录除外。违规时整份请求返回 `422 manual_item_import_forbidden`，不修改原始记录或部分写入。`myshare:` 前缀区分沿用现有 MaaYuan 报告约定，不是权限凭证；所有者与账号权限照常校验。
- 网站下载的备份包含已记录的三项及明确零值，使用网站导入恢复；通过连接上传备份同样禁止写入这些手动项。旧备份缺项时保留当前手动数量。

普通物品的 `full` 未列出归零、`listed` 局部覆盖规则不变。此范围例外需要先部署支持它的后端，旧接收端不会提供手动项保护。

## 3. Entry

| 字段 | 必填 | 说明 |
|---|---:|---|
| `id` | 是 | 1..128 字符；必须存在于实体目录 |
| `name` | 否 | 1..256 字符的展示冗余 |
| `count` | 是 | 非负整数；奖励记录额外要求大于 0 |

同一 record 内 `id` 不得重复。`entity_type=item` 时 ID 必须是物品目录项；`entity_type=agent` 时必须是密探目录项。

## 4. 合并与历史语义

服务端按账号和 `effective_at` 排序应用记录：

- 新的 `full` 快照建立全量基线；早于已有全量基线的旧快照可记为 `superseded`。
- 新的 `listed` 快照只更新列出条目；早于该条目已有局部基线的记录不覆盖当前值。
- 奖励流水会保留为历史；如果已经有更新基线，旧奖励可能只进入历史而不改变 current。
- 导入成功结果为 `{accepted,duplicates,history_only,superseded,warnings}`。

`duplicates` 表示同正文幂等重试；同 ID 不同正文返回 409，而不是计入 duplicates。

## 5. 目录与传输

导入前通过 `GET /v1/inventory/catalog` 获取合法实体 ID。JWT 与 OpenAPI 端点、导出参数见 [传输与鉴权](./transport.md)。


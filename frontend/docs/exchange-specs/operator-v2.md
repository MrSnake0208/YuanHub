# 密探养成数据交换协议 v2（兼容）

状态：兼容版本，完整备份推荐 [V5](../operator-growth-data-exchange-protocol-v5.md)。
格式：`myshare-operator-exchange@2`  
导入 Schema：[`schemas/operator-exchange-v2-import.schema.json`](./schemas/operator-exchange-v2-import.schema.json)

v2 只交换单层客观养成快照，适合旧版快速录入。它不能完整表达双命盘、战斗数值观测、特别关注、养成标注或目标。

## 1. 顶层与 Record

顶层字段与库存文档相同：`format`、`version`、`exported_at`、`producer`、可选 `catalog_version/accounts` 和必填 `records`。`records` 为 1..1000 项。

Record：

| 字段 | 必填 | 约束 |
|---|---:|---|
| `account_id` | 是 | 调用者拥有的子账号；OpenAPI 时必须等于 Token 绑定账号 |
| `record_id` | 是 | 1..128 字符的稳定幂等 ID |
| `record_type` | 是 | 固定 `operator_snapshot` |
| `game` | 是 | `代号鸢` 或 `如鸢`，且必须与目标账号一致 |
| `effective_at` | 是 | RFC 3339 时间 |
| `snapshot_scope` | 是 | `full` 或 `listed` |
| `entries` | 是 | `listed` 至少一项；`full` 可为空 |

`full` 替换当前游戏账号的完整密探基线，`listed` 只覆盖列出的密探。较旧记录不会覆盖较新的基线，并计入 `superseded`。

## 2. Entry

| 字段 | 必填 | 说明 |
|---|---:|---|
| `id` | 是 | 公共密探 ID；同一 record 内唯一 |
| `name`、`alias` | 否 | 展示冗余 |
| `rarity`、`prof`、`subProf`、`games` | 否 | 目录冗余；冲突时目录为准并产生 warning |
| `elite` | 是 | 非负整数，修为 |
| `starLevel` | 是 | 普通密探 0..31；SP 密探 0..5 |
| `level` | 是 | 非负整数 |
| `discs` | 否 | 单套命盘；默认空数组 |
| `starStones` | 否 | 已装备星石；默认空数组 |

`discs[]`：

```json
{"ot_name":"初始能量+2","abbreviation":"能量+2","color":"#F0E0AE","desp":"展示说明"}
```

`ot_name` 必须存在于该密探公共目录，且同一 entry 内不得重复。

`starStones[]`：

```json
{"name":"太阳","type":"main1","level":60}
```

- `type` 支持 `main`、`assist`、`main1..main3`、`assist1..assist3`。
- `main` 与 `assist` 导入后分别归一化为 `main1` 与 `assist1`。
- 归一化后的槽位不得重复，`level` 必须为非负整数。

完整示例：[`examples/operator-v2-listed-snapshot.json`](./examples/operator-v2-listed-snapshot.json)。

## 3. 历史字段命名兼容

v2 导入 DTO 混用了两种命名风格：

- Record 与命盘使用 `account_id`、`record_id`、`record_type`、`effective_at`、`snapshot_scope`、`ot_name`。
- Entry 的三个历史字段必须使用 camelCase：`subProf`、`starLevel`、`starStones`。

当前v2导出已按历史camelCase边界输出`subProf/starLevel/starStones`，可以再次交给v2导入。读取更早的snake_case导出文件时客户端仍需转换这三个字段。

v2导出响应头`X-Operator-Exchange-Warning`说明独立化极/觉醒及等级突破的信息损失；完整备份使用[密探V5](../operator-growth-data-exchange-protocol-v5.md)。普通25..30永久适配五星，31只确认觉醒，不猜阶段；隐密25..31保留原值并warning。旧结构和record_id幂等契约保留，Token export 仍为V2。

## 4. 导入结果

成功返回 `{accepted,duplicates,superseded,warnings}`。相同账号与 `record_id` 的同正文重试计入 `duplicates`；不同正文返回 409 冲突。


## SP 共享成长约束

协议身份和字段不变；服务端根据目录 spOf 同步本体及全部 SP 的等级/修为。各形态星级独立，缺失形态仅补零星占位；full 裁剪后也保留关系占位。关联成长变化推进 revision，并将旧观测标记 stale。
同一 v2 record 同时提供关联形态时，level/elite 必须相同；冲突返回 422 `shared_growth_conflict`，不接受最后一项覆盖。

# 星石实际突破次数

`StarStateEntry.breakthroughStage` 持久化实际完成突破次数，HTTP 字段为 `breakthrough_stage`。0 表示尚未完成一次突破，null 表示未知；源面板表的行编号为次数加一。它是用户养成事实，不是计算系数。

| 品质 | 等级上限 | 突破次数上限 |
| --- | --- | --- |
| white | 30 | 2 |
| green | 40 | 3 |
| blue | 50 | 4 |
| purple / orange | 60 | 5 |

非节点及品质满级只有一种合法次数；未满级的整数十级有突破前/后两种。例：橙色20级为1或2次，21级为2次，60级为5次；白色30级为2次，不能再突破。

## 请求与历史兼容

StarState GET、PATCH、rebuild、restore、恢复点快照、完成回执和星石分享保留字段，沿用 generation/revision CAS、账号归属、事务和幂等。

OpenAPI 中状态读取与公开分享的 `breakthrough_stage` 均声明为 `integer | null`，与未知突破次数的实际响应一致。

- 同代 PATCH 缺字段：实例 ID、kind、name、quality、level 均未变则保留原值，包括历史异常；不因老客户端保存其它信息抹除已知突破。
- PATCH 新实例或身份、等级变化且缺字段：只有唯一合法次数时才推断，未满级的整十级保持未知。新写入拒绝品质超限等级及不匹配次数。
- 显式 null：清除确认值；整数必须符合等级/品质。缺失、null、数字字符串和小数不混为一谈。
- 完整截图重建（`pre_ocr_rebuild`）、MaaYuan 同步和 JSON 导入（`import_data_safety`）按大类、去除首尾空白的名称、品质和等级匹配。对同组每种合法次数的旧颗数，扣除本次减少的颗数、新数据中显式声明同一次数的颗数以及显式清除的颗数。剩余份数优先分给扫描中配装已配对且旧值相符的条目；再按提交顺序优先分给未匹配到已知旧值的条目。只填缺字段的条目，分不到值的关口保持未知；其他等级缺字段时推断唯一合法次数。
- 本地恢复（`restore_local`）只采用提交的快照，关口缺字段时保持未知，其他等级缺字段时推断唯一合法次数。恢复点 restore 只采用该恢复点记录的突破值，历史值未知就保持未知。
- 养成完成：`start_already_broken` 可按实际耗瓶修正。`target_also_broken` 决定终点突破次数。成功在原扣料事务内写入终点等级和实际突破次数，回滚、幂等重放不重复扣料。

养成目标受品质等级上限约束；只有高于当前等级的目标是进行中的计划。

读取不补写历史档案。面板计算可推断唯一状态；未知关口按未突破估算并返回 `assumed_fields`，存储仍是 null。密探配装页可对已装备实例补录，选择后立即 CAS 保存，不等待密探编辑保存；取消密探编辑不会撤销星石的独立保存。

## YuanStar 接入边界

宿主 `starCloudCoordinator.js` 双向透传可选 `breakthroughStage` ↔ `breakthrough_stage`，区分缺失和显式 null。重建响应和当前库存返回已保存的突破次数。宿主按实例 ID 接收截图重建、JSON 导入沿用值，并校验显式值、其余背包内容和版本；旧客户端的同代 PATCH 响应丢失后也能从云端回读确认沿用值。

嵌入版 `bcc9eca` 在普通保存、JSON 导入和本地恢复向宿主传送快照前，会把关口的缺字段或 `null` 转为显式未突破次数。用此版本操作时，服务端无法恢复转换前的值。

YuanStar 从已提交的源码构建。宿主用 `frontend/scripts/sync-yuanstar-embed.mjs` 同步资源，`frontend/docs/yuanstar-embed-manifest.json` 记录来源提交和文件校验值。发布顺序为后端、宿主及配套嵌入资源。

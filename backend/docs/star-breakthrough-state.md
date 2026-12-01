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
- 新实例或身份/等级变化且缺字段：按等级计算默认次数，尚未满级的整十级默认本级未突破。新写入拒绝品质超限等级及不匹配次数。
- 显式 null：清除确认值；整数必须符合等级/品质。缺失、null、数字字符串和小数不混为一谈。
- 完整截图扫描或 MaaYuan 同步按大类、名称、品质、等级匹配。对同组已突破的 n 颗，先扣减本次消失的数量，再沿用仍能确定的颗数，剩余关口默认本级未突破。JSON 替换只采用导入内容，恢复使用恢复点自身的记录。
- 养成完成：`start_already_broken` 可按实际耗瓶修正。`target_also_broken` 决定终点突破次数。成功在原扣料事务内写入终点等级和实际突破次数，回滚、幂等重放不重复扣料。

读取不补写历史档案，面板计算可推断唯一状态；未知节点返回 incomplete。密探配装页可对已装备实例补录，选择后立即 CAS 保存，不等待密探编辑保存；取消密探编辑不会撤销星石的独立保存。

## YuanStar 接入边界

宿主 `starCloudCoordinator.js` 双向透传可选 `breakthroughStage` ↔ `breakthrough_stage`，保留缺失和显式 null。截图重建回执按新实例 ID 接收服务端沿用值，仍校验所有显式值、其余背包内容和版本。旧客户端同代 PATCH 缺字段可保留服务器事实；旧 JSON 没有该字段时，新关口按本级未突破处理。

YuanStar 从已提交的源码构建。宿主用 `frontend/scripts/sync-yuanstar-embed.mjs` 同步资源，`frontend/docs/yuanstar-embed-manifest.json` 记录来源提交和文件校验值。发布顺序为后端、宿主及配套嵌入资源。

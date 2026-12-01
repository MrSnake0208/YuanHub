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
- PATCH 新实例或身份/等级变化且缺字段：只有唯一合法次数时推断，节点留 null。新写入拒绝品质超限等级及不匹配次数。
- 显式 null：清除确认值；整数必须符合等级/品质。缺失、null、数字字符串和小数不混为一谈。
- MaaYuan 扫描、截图重建（`pre_ocr_rebuild`）和 JSON 导入（`import_data_safety`）按等级推断唯一合法次数。对于未满级的整十级，按 kind、去除首尾空白的 name、quality、level 分组，只有缺字段的条目可沿用旧值。设同组旧、新数量为 m、n（含未知），每种合法次数 v 至少保留 `max(0, 旧值为 v 的数量 - max(0, m - n))` 份。例如旧值为 2、2、未知，新组只有两颗时得到 2、未知。
- 新条目显式给出的数字和 null 优先。同值数字抵扣该值的保留份数，显式 null 可能清除任一种旧值，因此对每种值都扣除相应的清除数。剩余份数优先分给 OCR 配装已配对且旧值相符的条目，再按提交顺序优先填充未配到已知旧值的条目；没有依据的保持 null。重建响应和当前库存均返回保存后的 `breakthrough_stage`。
- 本地恢复（`restore_local`）只使用提交的快照；恢复点 restore 只使用恢复点自身内容，历史快照没记录就保持未知。
- 养成完成：`start_already_broken` 必须与已知存量一致，否则 409 `star_breakthrough_changed`；未知时接受本次声明。成功在原扣料事务内写入终点等级和实际突破次数，回滚、幂等重放不重复扣料。

读取不补写历史档案，面板计算可推断唯一状态；未知节点返回 incomplete。密探配装页可对已装备实例补录，选择后立即 CAS 保存，不等待密探编辑保存；取消密探编辑不会撤销星石的独立保存。

## YuanStar 接入边界

宿主 `starCloudCoordinator.js` 双向透传可选 `breakthroughStage` ↔ `breakthrough_stage`，保留缺失和显式 null。旧客户端同代 PATCH 缺字段可保留服务器事实；扫描和旧 JSON 导入缺字段时以服务端返回的新库存为准。

当前私有嵌入版源码不在本机；用户已指定由源码拥有人反向同步。本次没有手改构建产物，也没有宣称其本地存储、Undo、JSON 导出已支持新字段。具体接入清单见 YuanHub 的 `docs/yuanstar-panel-handoff.md`。部署前先更新后端，再更新宿主和嵌入源码；不要回滚到会整条覆盖并丢弃新字段的后端。

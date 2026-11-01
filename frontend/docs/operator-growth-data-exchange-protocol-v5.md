# 密探等级突破与交换协议 v5

2026-10-17：完整密探备份推荐 `myshare-operator-exchange@5`。v5 在 v4 的独立化极之上增加等级突破；账号映射、分区、鉴权、幂等和事务沿用现有接口，旧 v2/v3/v4 继续支持。

状态：正式，完整备份推荐。顶层、记录、客观与主观字段继承[V3完整结构](./operator-growth-data-exchange-protocol-v3.md)，化极字段继承[V4独立事实](./operator-growth-data-exchange-protocol-v4.md)，本页定义V5增量。第三方Token只支持单来源scan+listed写入，导出仍V2；[接口与认证](./developers/api-operator.md)不能根据文件版本推断。

## 为什么需要独立突破

90级可能停留在突破前或突破后，仅等级不能区分。因此突破阶段作为独立事实交换，未知保持null，不根据前端显示推断。



## 字段与校验

`entry.level_breakthrough_stage` 和 `combat_stats.observed_inputs.level_breakthrough_stage` 均为 `0..9 | null`。阶数0～9对应等级上限10～100。

| 等级 | 合法阶段 | 缺失／未知的读适配 |
| --- | --- | --- |
| 0 | 仅null | 未知 |
| 1～9、11～19、…、91～99 | `floor((level-1)/10)` | 唯一推导 |
| 10、20、…、90 | `level/10-1` 或 `level/10`，也可null | 保持未知 |
| 100 | 9，也可省略／null | 唯一推导9 |

PATCH `/v1/operator/current/{operator_id}?account_id=…&game=…` 继续要求 `expected_revision` 和 `reason`。字段缺失且等级不变时保留确认事实；显式null在整十级清为未知。等级变化而未提交突破时重新推导，整十级回到未知。非法阶段或等级组合返回422 `invalid_level_breakthrough`，不写档案、不扣库存。

```json
{"level":90,"level_breakthrough_stage":9,"expected_revision":7,"reason":"manual_correction"}
```

这是记录游戏现状；快捷升级的材料扣除仍由独立预览／执行接口负责。

## 采集与历史

当前突破与采集快照各自独立。新观测在同一记录中给出等级和可靠突破时，才能在整十级建立可靠快照。历史整十级观测缺少突破，或采集突破分区待核时，保留数值并标记 `unverified`；后续确认当前突破不能倒填其采集条件。突破变化会使既有观测 `stale`，形态间也不复制观测值。

v5 支持独立 `section_status.breakthrough`，取值与原分区一致：`ready | partial | review | unavailable`。可保存可靠等级，同时保留突破待核。扫描的null不会清除当前已确认突破，但新观测快照依然未知；人工明确null可以清除当前确认。

## 导入导出

浏览器导入预览／提交和现有 OpenAPI 扫描入口支持 v3/v4/v5；浏览器 `/v1/operator/export?version=5&account_id=…` 输出完整突破事实和原观测快照。前端完整备份默认v5，服务端接口的旧默认v2不变。

v2/v3/v4没有突破字段，同级导入保留已有确认；它们的整十级旧观测不能升级成可靠突破样本。旧版导出会提示信息损失（v2响应头，v3/v4条目warnings）；不得把v5自动降级成旧版备份。

Schema：[v5](./schemas/operator-growth-exchange-v5.schema.json)。样例：[当前9阶但历史采集未知](./examples/operator-growth-exchange-v5/boundary.valid.json)。

### 玩家导入入口

在“我的密探”页面打开“更多 → 导入/导出 JSON → JSON 备份导入”，目标账号旁的“导入帮助：备份文件与 Maa 自动同步”不受教程开关影响。

1. 先选择要恢复到的 Hub 子账号，核对“导入目标”。
2. 选择 JSON 文件或粘贴已有备份。完整备份推荐 v5，旧 v2/v3/v4 仍可导入；一次导入一个来源账号，多来源账号文档先拆开。
3. 点击“校验并预览”（旧版或分类备份使用对应预览按钮），核对账号、逐项变更和覆盖范围。预览不会保存；更换文件、修改内容或切换账号后需要重新预览。
4. 核对后点击预览区的确认按钮才会写入，以服务器回执为准。分类备份仅恢复置顶、分组顺序和标签，不含密探养成；完整快照可能覆盖未列出的内容。

Maa 自动同步需在 Maa 侧完成采集与连接配置，站内入口为 `/user/profile`“账号与连接码”。回到对应 Hub 账号查看同步结果或待复核项，不要把连接码粘贴到 JSON 输入框。

“填入 v3 示例”用于理解格式，确认保存会改动当前账号的真实养成，请勿将示例保存到真实账号。帮助中直接只读展示上述仓库 v5 样例，不会填入或提交；推荐使用自己的导出文件了解对应字段。

回执按条目区分完整写入（accepted）、部分写入（partial）、待复核（review）、未写入（rejected）和无变化（unchanged）；部分写入不代表整批成功。解析失败时检查 JSON；账号映射失败时核对来源和目标；状态冲突时重新读取当前档案并预览；网络结果尚未确认时保留原输入，按原内容重试或读回核对，不视为已回滚。如有“技术详情”，可展开查看原始错误信息。

## 快捷升级与发布

已确认突破只免除**起始整十节点**的材料和铜钱展示，后续跨越的门槛照常计算。铜钱延续现有仅展示、不扣库存的约定。已确认未突破与 `skip_breakthrough_materials=true` 矛盾时返回422 `level_breakthrough_conflict`；未知状态兼容旧选项对本次起点的声明，不因此偷偷更新当前确认。

升级到整十目标只完成到达该等级所需突破，不额外完成目标节点突破。例如89→90得到8阶；已9阶的90→95不重复计90节点。等级、修为、突破同步本体/SP；共享组revision、预览token、库存CAS和HTTP幂等继续生效，交易审计保存执行后的突破。

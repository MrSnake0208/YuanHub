# 星石结构化同步与 JSON 手动补传

星石完整识别结果直接复用结构化同步服务，不上传截图。

- MaaYuan 和 YuanAssist 使用 `POST /open-api/star/inventory-sync` 自动同步，绑定账号的连接码需要 `star:sync:write`（30003）。用 `GET /open-api/star/inventory-sync/{scan_id}` 查询持久回执。
- 新建 YuanAssist 预设连接默认包含整包同步权限。基础权限齐全且已获准逐颗修改星石的旧预设连接自动获得该权限，无需换码。仅备注为 YuanAssist 的连接不适用。玩家在连接页取消整包同步后，权限不会自动恢复。
- MaaYuan 自定义范围使用 `POST /open-api/star/inventory-sync/scoped`，沿用同一连接码权限和回执查询。正文使用 `version: 2` 和 `scope`。`orange` 覆盖橙色主星与辅星，`orange_with_purple_main` 还覆盖紫色主星。`complete: true` 表示所选范围内的主星与辅星均已扫完，`counts` 统计该范围内的条目。可附上游戏显示的整包数量和容量，整包数量允许大于本次条目数。
- MaaYuan 每个新批次都以本次上报的条目整体替换云端背包，生成一个新的 `generation`。例如仅橙星同步后，当前背包只包含本次上报的橙色主星与辅星。同步前的背包进入恢复点，佩戴匹配和旧养成计划继承沿用完整背包的流程。原批次重试会返回原回执。版本 1 和版本 2 均可省略顶层 `experience`，省略时保留当前账号云端原有的三色经验星曜数量。
- 网页手动补传：星石背包 → 页头「导入/导出」弹窗 → 导入页签选择 JSON 文件 → 核对字段表与风险 → 底栏「确认替换」。支持的文件类型、错误与技术详情位于同一页签，正文不再展开导入区；桌面为共用 DataExchangeDialog，手机为底部弹层。自动区分原有 YuanHub 备份、MaaYuan `inventory.json`（schemaVersion 2 / local-shadow）和 `inventory-sync.json`（maayuan-star-inventory / version 1）。不按文件名判断。
- 导出页签沿用「当前账号」范围及账号说明，底栏「下载备份」，备份包含星石背包、养成计划和经验星曜。页头依次显示「分享背包」「导入/导出」「更多」。截图与重复整行示例可从「更多」查看。「分享背包」显示当前账号的星石公开状态，点击后可管理链接或生成图片。公开页复用背包整理的筛选区和网格，可切换星石明细与名称汇总。明细支持单组及全部展开或折叠，汇总固定按名称排序。两种视图均只显示当前等级，手机端通过主星、辅星页签切换。链接与 BOX 共用分享码并独立授权。实例关闭背包后重新开放时需本人再次确认。新地址使用 `/star/share#code=...`，通过 `POST /v1/star/share/view` 只读查看，返回可空的 `bag` 与 `experience` 统计。见[分享契约](https://github.com/MrSnake0208/YuanHub/blob/main/backend/docs/account-sharing.md)。弹窗关闭保留当前预览，不新增放弃确认；账号切换、重置或确认导入成功后关闭弹窗，读取文件或确认替换期间不能关闭或切换页签。
- 手动补传使用当前用户 JWT：`POST /v1/star/inventory-sync/preview?account_id=...` 只校验、预览；`POST /v1/star/inventory-sync?account_id=...` 确认保存。正文为 `{document, game, source_format}`，确认额外要求 `expected_generation`、`expected_revision`；`source_format` 为 `local-ocr` 或 `compact`。`document` 仍是现有严格精简协议，不含诊断或内部身份字段。
- 服务端校验账号所有权、游戏版本、标准名称/类别/品质/等级、完整扫描、分区及经验/背包数量。当前两款游戏共用名称目录；本地原始文件没有游戏账号身份，目标由网页当前账号和确认操作决定，不声称已自动识别文件所属账号。
- 精简批次保留原 `scan_id`。原始文件使用稳定业务内容标识，并按当前账号核对已保存的完整等价同步回执；相同结果已自动同步时也不再重建。无原批次编号的原始文件不能区分内容完全相同的不同扫描，保守视为已保存，不用于再次覆盖后续编辑。历史回执不会过期。
- 未完成主辅星扫描和错误字段会拒绝。精简同步批次传入 `experience` 时，必须提供 `orange`、`purple`、`white` 三个键。各项只接受非负整数或显式 `null`，三项均未知也可同步。原始 OCR 文件仍须提供三色数量，取值规则相同。原始文件含未知数量时，经验分区的 `complete` 和 `structured` 必须均为 `false`，主辅星扫描仍须完整。未知数量会替换旧值，背包显示为空，导入预览显示“未知”，养成计划的完整可用经验显示“—”。原始文件没有背包容量时保持未知，已确认的容量仍须通过背包校验。
- 沿用背包重建事务、恢复点、佩戴继承与失配清理、旧计划来源保护和继承待办。旧计划待办未处理时拒绝新的重建；请先进入养成计划确认继承或放弃，再重选文件。
- 确认前不写云端。预览过期、账号/游戏切换、云端版本变化、本机待保存业务或截图草稿会阻止提交。网络结果不明时保留原文件，重新加载核对后重试同一文件。

旧 `/open-api/star/captures*`、`/open-api/star/scans*`、`/v1/star/captures*`、`/v1/star/scans*` 接口与 `/star/scans` 页面已退役，权限 30001/30002 不复用。应用不再读写旧临时截图或扫描报告；本次不删除历史集合和文件。

网页手动上传截图、分类、重叠标记、本机 OCR 模型/Worker、人工核对、快照、分享及原有 JSON 备份导入导出继续保留。正式嵌入资源未改写；当前实际备份解析器仍使用 schemaVersion 1，不能把本地 OCR schemaVersion 2 当作备份格式。

## OpenAPI Token：星石背包读写

使用 `Authorization: Bearer <OPENAPI_TOKEN>`。服务端只操作连接码绑定的子账号，并检查当前 Beta 资格。查询参数中的 `account_id` 不会切换账号；请求正文不接受 `account_id`。

| 端点 | Scope | 成功响应的 `data` |
|---|---|---|
| `GET /open-api/star/inventory` | `star:inventory:read`（30004） | 与 `GET /v1/star-state/current` 相同：`account_id`、`generation`、`revision`、`inventory`、`plan_targets`、`experience`、`bag`、`updated_at` |
| `POST /open-api/star/inventory/ops` | `star:inventory:write`（30005） | 保存后的 `generation`、`revision`，以及按新增顺序排列的 `added_instance_ids` |

每颗星石包含 `instance_id`、`kind`（`main` 主星或 `support` 辅星）、`name`、`quality`、`level` 和 `breakthrough_stage`（实际突破次数，未知为 `null` 或省略）。读写权限独立。YuanAssist 预设只在本人已确认的范围内生效，旧连接请先核对权限。

写入使用 `Content-Type: application/json`。将读取结果的版本和要改动的星石 ID 带入请求：

```json
{
  "expected_generation": 2,
  "expected_revision": 7,
  "ops": [
    {"op":"add","kind":"main","name":"天府","quality":"orange","level":20,"breakthrough_stage":1},
    {"op":"update","instance_id":"star.17","level":21,"breakthrough_stage":2},
    {"op":"remove","instance_id":"star.25"}
  ]
}
```

- `ops` 为 1–100 条，按顺序执行；任意一条失败，整批不写入。背包沿用 1000 颗上限。
- `add` 必填 `kind`、`name`、`quality`、`level`，不传 `instance_id`。可提交 `breakthrough_stage`；省略时能从等级唯一推断才记录。
- `update` 必填 `instance_id`，其余字段只提交要改的值。不能原地将主星改成辅星或反过来。修改等级或品质后，若原突破次数不再合法，须显式提交新次数或 `null`（设为未知）。
- `remove` 只传目标 `instance_id`，同时移除对应养成目标、清空引用它的佩戴槽。更新时沿用网页规则：目标超过新品质上限就下调，达到当前等级就移除；改名仍受佩戴限制。其余养成目标、经验星曜和背包计数保持原值。
- 成功写入不改变 `generation`；状态变化时才递增 `revision`。收到 409，重新 GET 并核对改动后再提交。没有 `request_id` 幂等；网络结果不明时先读取核对，避免重复新增。

| HTTP | 错误码 |
|---|---|
| 400 | `invalid_json` |
| 401 / 403 | `unauthorized` / `forbidden`；无 Beta 资格时可返回 `beta_access_required` 或 `beta_service_closed` |
| 404 | `account_not_found`（绑定账号不存在） |
| 409 | `star_generation_changed`、`star_state_revision_conflict`、`star_loadout_revision_conflict` |
| 422 | `star_state_invalid_snapshot`（字段、目标 ID 或星石状态不合法）、`schema_validation_failed`（缺少请求正文）、`star_loadout_operator_restriction` |
| 429 / 503 | 写入触发限流 / `beta_temporarily_unavailable` |

整包同步（重建）仍使用 `star:sync:write`。逐颗写入不创建恢复点，也不提供完整备份导出。

## 密探佩戴

图鉴「星石」里的背包选择、手动添加并装上、套用预设均按这位密探自己的从属和属性判断。本体与 SP 分开判断；多属性命中其一即可，混沌是已知属性。[佩戴规则 JSON](https://github.com/MrSnake0208/YuanHub/blob/main/backend/src/main/resources/star/wear-restrictions.json)随前后端一起构建，目录变化会在 CI 和默认发布准备时选中两端。

`PUT /v1/star-loadout/current?account_id=...` 整体替换账号佩戴，要求当前 `expected_generation`、`expected_revision` 和六槽 `loadouts`。新增、替换或移动受限星石时必须匹配，缺少所需图鉴资料也不允许。当前同一密探、同一槽位、同一实例可原样保存；图鉴会提示旧佩戴待修正，可以卸下或换成合法星石。不符合当前密探佩戴条件的星石仍可留在背包。

保存佩戴或修改已戴星石的名称违反规则时，返回 HTTP 422：

```json
{
  "error": {
    "code": "star_loadout_operator_restriction",
    "message": "杨修的辅星1「阴煞」：仅限地/水属性密探",
    "entry_id": "char_001_yangxiu",
    "details": { "slot": "support1", "star_name": "阴煞", "reason": "仅限地/水属性密探" }
  }
}
```

OCR 匹配、历史恢复及撤销最近一次删除可保留原有佩戴；撤销不允许借 `restore_slots` 新增不合规的配装。配队会提示导入或套用的星石冲突，图鉴外密探标为「无法核验」，原稿仍可保存。入战面板草稿也可照常保存，页面会请玩家先修正不合规装备再试算。

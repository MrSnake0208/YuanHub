# 密探面板服务端计算与私有规则

登录后即可调用自动计算接口 `/v1/operator/panel/**`，仍需满足站内 Beta 准入与账号归属校验；未登录返回 401。历史角色 `OPERATOR_PANEL_USER` 不再用于功能准入。公开 BOX 仅为已登录的查看者计算已授权分享条目的面板；匿名查看者仍看到手填或采集值。


YuanHub 编辑预览、已保存档案卡片和公开分享使用同一后端计算服务。客户端只提交养成信息和本人星石实例引用，不接收规则文件。未启用规则时返回 `unsupported / rules_unavailable`，保留原有手动值与观测值，不在浏览器重算。

## 面板来源与自动补全

每个游戏账号的 `operator_panel_auto_fill` 默认开启，旧 Mongo 文档缺少该字段也按开启读取，无需批量迁移。通过本人账号 `PATCH /v1/accounts/{accountId}` 修改；缺失或 null 保留，false 关闭。该更新不批量修改密探或覆盖面板，也不进入密探 JSON 备份。

密探沿用 `combat_stats.display_mode.attack/hp`，逐项选择：

| 偏好 | 显示规则 |
| --- | --- |
| null：跟随账号 | 手填优先，其次采集；只有缺失且账号开启补全时才用自动结果 |
| manual：使用手填／采集 | 手填优先，其次采集；缺失保持为空 |
| auto：使用自动计算 | 优先有效计算结果，不受账号开关影响；计算不可用时回退手填／采集 |

0 是有效录入值。改变等级、化极、星石等只提示原面板待核对，不自动丢弃原值或重置来源偏好；切换来源只改变显示，自动结果不写入手填或采集字段。只录入攻击时生命可独立补全。前端编辑提供三种来源选择和可展开的差异对比，切换与密探一起保存；账号开关单独保存并通过既有账号事件刷新其他页面。

开关控制默认显示与补全，计算服务仍可用于对比及明确选择自动的密探。计算失败或信息不足时回退录入值，不把失败当作 0。星石尚未录全的用户可保留游戏内面板，无需为使用手填面板先录完背包。

## 管理端成长反推

反推使用独立的 Hub 数据，不读写玩家存档，也不改变现有面板版本。按环境先安装私有数据，再发布 Kotlin 后端和管理前端。未安装时反推返回 503，不能回退到浏览器加载文件。旧版客户端应同步更新。Rust 迁移目录未接入此功能。

维护者使用仓库外的私有安装工具，在目标 Hub 库首次写入不可变版本和活动指针。`operator_growth_models` 保存按版本索引的预计算数据和内容摘要，`operator_growth_model_states` 中的 `active` 选择版本。每次请求读取指针，按版本缓存解析结果。变更须使用新版本，切换或回退后旧会话返回 409，应重新载入。没有 HTTP 安装、整库下载或切换入口。连接凭据、工具、模型、备份、导出和研究记录均保存在工作树与静态目录之外。

以下均为 `POST /v1/admin/operator-growth/` 下的登录接口。服务端要求激活的超级管理员。按用户和接口限流，返回禁缓存响应，查询审计保留操作者及操作类型，成功导出审计保留操作者和图鉴 ID。审计中不保存实测请求和模型内容。

| 路径 | 输入与结果 | 每分钟上限 |
|---|---|---:|
| `context` | 获取当前版本、职业、对照选项及导出能力 | 20 |
| `resolve` | 提交 version、rarity、job、samples，返回初始攻血、匹配数量和下一次建议。每条样本包含 level、stage、hp、attack | 40 |
| `preview` | 提交 query 和一组养成条件，可指定 reference。返回本次预测和对照的最终攻血 | 60 |
| `export` | 服务端重新匹配、核对图鉴并生成单名密探的 OperatorPanelRule，字段沿用维护包的 camelCase | 3 |

导出还要求当前用户 ID 在私有配置 `share.growth.export-users`（逗号分隔）中。默认为空，超级管理员也不能导出。仅在明确授权的环境配置，修改后随服务启动生效。下载文件按私有规则保管，合入完整维护包后仍须独立审核与启用。

## 导入、启用与回退

维护工具是独立 JavaExec 任务，无 HTTP 维护接口，也没有应用启动导入。`springBoot.mainClass` 固定为 `ShareApplicationKt`，避免维护工具的 main 干扰应用启动及打包。

使用维护者提供的已校验规则包。确认目标环境、备份和授权后再写入数据库；规则文件不得进入 Git 或静态资源目录。

1. 设置私有环境变量 `PANEL_HUB_MONGO_URI`，明确包含目标 Hub 数据库名。不要把连接串写进命令示例、Git 或日志；工具不回退读取应用配置。
2. 导入完整未启用版本：

   ```sh
   ./gradlew -I scripts/panel/maintenance.gradle panelRulesMaintenance \
     -PpanelAction=import -PpanelBundle=/private/output/bundle.json --console=plain
   ```
3. 分别启用目标游戏；两游戏可以选择同一版本，也可独立切换：

   ```sh
   ./gradlew -I scripts/panel/maintenance.gradle panelRulesMaintenance \
     -PpanelAction=activate -PpanelGame=如鸢 -PpanelVersion=panel_20261021_v1 --console=plain
   ./gradlew -I scripts/panel/maintenance.gradle panelRulesMaintenance \
     -PpanelAction=activate -PpanelGame=代号鸢 -PpanelVersion=panel_20261021_v1 --console=plain
   ```
4. 回退时用同一 activate 命令切回已校验旧版本，不覆盖或删除规则，也不修改用户档案。首次上线没有旧规则版本时，先在隔离环境完成验证再启用。

工具在导入/启用前读取目标公共图鉴，拒绝缺失映射、重复 ID、稀有度/星级上限冲突；不会新增图鉴角色。规则和适用游戏需要人工审核，目录匹配不能证明数值与游戏内面板一致。

| 集合 | 内容与约束 |
| --- | --- |
| `operator_panel_rules` | 版本 + sourceId 唯一；版本内非空 operatorId 部分唯一，多名未映射角色可并存 |
| `star_panel_rules` | 版本 + sourceId 唯一；每系列五品质完整等级/突破行及现有背包名称 |
| `panel_rule_sets` | 版本元数据和命格；`active:<game>` 保存启用版本指针 |

导入校验完整性、整数范围和结构，建立必要索引，再通过 Hub 事务插入三组数据。失败不产生可启用的半包；重复版本拒绝覆盖。启用重新校验全包并原子更换该游戏指针。每个请求先读指针、固定一个快照，缓存最多四个不可变版本；读请求不建索引、不写规则或库存。缺失/损坏的已启用版本报错，不静默降档。

## 登录计算 API

成功沿用 `ApiResult`，结果在 `data`；失败沿用 operator 错误 envelope。接口需要 JWT，身份只取登录上下文；账号不存在或不属于当前用户返回 404。游戏来自账号。预览只读取所选密探的图鉴，批量计算一次读取所请求的密探 ID，再核对账号游戏的可用性。成功响应 `Cache-Control: no-store`。

| 接口 | 请求 | 限制 |
| --- | --- | --- |
| `POST /v1/operator/panel/preview` | 单密探草稿，见下例 | 60 次/60秒；只预览，不保存 |
| `POST /v1/operator/panel/current` | `{"account_id":"a","operator_ids":["char_001_yangxiu"]}` | 每次 1–100 个不同 ID，20 次/60秒 |

```json
{
  "account_id": "a",
  "operator_id": "char_001_yangxiu",
  "level": 100,
  "level_breakthrough_stage": 9,
  "elite": 17,
  "huaji": { "owned": true, "stage": 25, "awakened": false },
  "oddities": { "attack": 0, "hp": 0 },
  "loadout": { "main1": "owned-instance-id", "main2": null, "main3": null, "support1": null, "support2": null, "support3": null }
}
```

`loadout` 缺失使用已保存配装；提供时作为完整草稿，未填槽位为空。实例只能来自本人账号，后端核对主/辅槽位、职业/属性、品质等级、同实例与同系列重复及 generation。旧档案仅有名称星石而没有稳定实例配装时要求核对配装，不静默当作空配装。

自动计算仅支持橙色星石。配装含非橙色星石时返回 `incomplete`，`reason` 为 `quality_unsupported`，`missing_fields` 指向对应槽位（如 `loadout.main1`）；不忽略该星石，也不返回攻击或生命数值。各品质仍可录入和装配，全橙配装的命格加成沿用现有规则。

等级、修为、突破、奇闻必须是整数或允许的 null，不接受数字字符串/小数；未知字段（包括 user_id、game、extra、系数、源 ID）拒绝。缺失养成返回 `incomplete`；格式、越界、非法组合返回 422。`huaji.owned` 必须为布尔；未拥有时 stage=0，awakened 不得 true。本体/SP 共享等级、突破、修为的既有档案语义不变。

觉醒是五星后的可选阶段：`awakened` 缺失、null 或 false 均按未觉醒计算，不出现在 `missing_fields` 中；true 叠加觉醒加成，必须为 stage=25。已确认觉醒且 stage 缺失/null 的历史记录按五星读取；明确传入低于五星的 stage 与 true 组合返回 422。编辑降星须同时清除觉醒；PATCH 未提供 awakened 仍保留已有记录。规则包不需要因此重新导入。

结果字段为 `status, attack, hp, missing_fields, reason, rule_version`，使用估算时另有 `assumed_fields`：

- `calculated`：最终整数攻击/生命。等级或星石突破未记录时，先按唯一合法档计算；整十级有两个合法档时，按本次未突破的较低档估算。仅估算字段出现在 `assumed_fields`，如 `["level_breakthrough_stage","loadout.main1"]`；没有估算时省略该字段。
- `incomplete`：缺少等级、修为、化极、奇闻或有效配装等输入；`missing_fields` 定位需要核对的字段。
- `unsupported`：未拥有、游戏图鉴不支持、规则未映射或尚未启用；不返回伪造数值。

批量返回 operatorId → 结果映射。[公开分享](account-sharing.md)只提供 `display_panel: {attack,hp}`。游客逐项取手填或识别值。本站登录且会话仍有效时，只有完整计算结果才可按账号和密探偏好参与选值。缺失为 null，0 保留。访客不收取 `panel`、数值来源、偏好、签名或私有规则，页面不补算。档案 JSON 导出只含用户事实和既有逐项来源偏好，不包含自动结果或私有规则。

### 泰山府镇守：主星借用候选

`POST /v1/operator/panel/garrison-options` 只读本人账号，10 次/60 秒。请求示例：

```json
{"account_id":"a","targets":[{"operator_id":"char_001_yangxiu","stat":"attack","threshold":15000}],"max_options_per_target":8}
```

`targets` 为 1–40 项；`stat` 为 `attack` 或 `hp`，`threshold` 为正的 32 位整数。每目标返回条数默认 8，允许 1–16；超界、类型错误或未知字段返回 422。响应按输入顺序排列，相同的密探、指标和门槛只搜索一次。

`data` 返回 `rule_version`、`star_state_generation`、`star_state_revision`、`star_loadout_generation`、`star_loadout_revision`、`support_search_skipped`、`stone_pool` 和 `results`。没有记录的快照版本为 0，没有启用规则时规则版本为 null。无佩戴记录时按空配装搜索；缺少背包、未启用规则或已有佩戴记录与背包不同代时不搜索，池为空，目标为 `unavailable`。辅星保持目标原样；若规则中辅星影响攻血或参与命格，`support_search_skipped=true`。

`stone_pool[]` 收录账号里规则支持、突破次数已记录且合法的全部橙色主星，不区分当前位置。每项为 `{key,name,quality:"orange",level,breakthrough_stage,count}`；`key = name|level|breakthrough_stage`，`count` 是可用颗数。数量是账号总数，不因某个目标的佩戴限制或搜索剪枝而减少。

每项结果含 `operator_id, stat, threshold, current_value, status, reason, options`。`current_value` 使用原配的计算值，无法计算则为 null；按未突破估算时另带原配的 `assumed_fields`。辅星突破未记录不会单独阻塞搜索。原配达标返回 `current_pass`，零改动方案列出当前主星；若主星规格没有完整记录，`stones` 为 `[]`，不把未知规格当作可借用星石。原配含非橙主星或未记录突破时，`reason` 分别为 `current_main_quality_unsupported`、`current_main_breakthrough_unknown`，其它可计算组合仍可返回。目标养成、旧佩戴或固定辅星有其它问题而无法计算时，返回 `unavailable` 及原因。

每个方案返回 `{value,attack,hp,stones,change_count}`，使用估算时另有该方案的 `assumed_fields`。`stones` 是最终要佩戴的全部已知规格主星，包含保留的原主星，每颗的字段与池条目一致但没有 `count`。`change_count` 为原配和新配装两者中较大的主星颗数减去按 key 可保留的颗数：同规格替换或仅交换槽位不计改动。

先按目标的佩戴限制筛选，再分别试算每个 key 单颗佩戴时的目标指标，合并考虑固定值与百分比。每系列最多保留最高的三个 key，取 1–3 个不同系列组合，用正式面板计算器逐项判定是否达标。按改动颗数少、超出门槛少排序；超过返回条数时，先保留排名靠前的一半（向上取整），余下名额优先选较少重复使用已选 key 的方案，再按同一规则排序。

每请求最多计算 60,000 次面板，含原配、固定辅星和借用配装。每个不同目标可用次数为剩余预算除以剩余目标数（向下取整）；最多 40 个目标，每个至少分到 1,500 次，未用额度留给后续目标。

预算不足以继续搜索时，`reason` 优先返回 `search_budget_exhausted`，保留已找到的达标方案。原配达标为 `current_pass`，仅新配装达标为 `options`，尚无达标方案为 `not_found`。前端负责同关 4 个数值格的数量分配和 10 人匹配：每个 key 的总用量不得超过 `stone_pool.count`，原配同样占用数量；跨关可复用，已完成关卡不占用。

## 兼容边界

三星满 4★为 stage=19，无后续节点。历史超限值通过 `huaji_legacy` 保留、有效 stage 置未知；无关更新与导出不截断历史。两名已核对 SP 满五星后可记录觉醒，快捷扣料继续禁止，见[化极契约](./operator-huaji-compatibility.md)。

星石实际突破次数、旧 PATCH、重建、恢复和完成事务见[星石突破契约](./star-breakthrough-state.md)。整十级按未突破估算仅用于面板计算，不写回密探档案或星石状态，也不改变保存、扫描和借用池的规则。

前端已删除旧数值模块和本地公式，自动结果不写入手动/观测事实。编辑防抖 250ms，切换账号或输入立即使旧结果失效，迟到响应丢弃。卡片有未保存草稿时提示保存后更新自动面板。星石突破补录直接保存 StarState，成功后重新计算；它独立于密探编辑页的保存按钮。

### 地宫探秘基础面板

密探编辑器暂不展示地宫基础面板。后端保留限级场景的预览接口；试算不写回档案。

登录接口 `POST /v1/operator/panel/preview` 接受可选的 `scene`。省略或传 `"normal"` 使用普通面板，传 `"dungeon"` 预览地宫场景，其他取值返回 422。两种场景均检查 JWT、Beta 准入和账号归属，使用相同的结果与缺失字段格式。批量档案与公开 BOX 沿用普通面板。

## 面板共建 API

站内路径前缀为 `/v1/operator/panel-contribution`。所有接口沿用密探名册的 JWT 和 Beta 准入，返回 `Cache-Control: no-store`。JSON 沿用 `ApiResult` 和 snake_case 字段，错误检查 `status_code`。`panel_contribution:manage` 仅授予 `PLATFORM_ADMIN` 与 `SUPER_ADMIN`。

| 方法与后缀 | 额外权限 | 用途 |
| --- | --- | --- |
| `GET /window` | — | 读取 `starts_at`、`ends_at`、`server_now`。未配置时起止时间为 null |
| `GET` | — | `window`、`can_manage`、`revision`、默认 `game`、按配置排序的 `operators`，以及 `upload_mode`（`cos` 或 `server`） |
| `GET /submissions?page=0` | 本人 | 读取自己的投稿，按提交时间倒序。每页 20 条，返回 `items` 与 `has_more` |
| `POST /submissions` | 开放窗口 | `server` 模式 multipart 提交，按登录用户限频 5 次/60 秒 |
| `POST /submissions/uploads` | 开放窗口 | `cos` 模式登记待上传截图并签发 PUT URL，按登录用户限频 5 次/60 秒 |
| `POST /submissions/direct` | 开放窗口 | `cos` 模式提交 JSON 和已上传资产，按登录用户限频 5 次/60 秒 |
| `POST /submissions/{id}/withdraw` | 本人 | 撤回待核对投稿，返回含 `withdrawn_at` 的回执。窗口结束后仍可撤回，按用户和投稿限频 5 次/60 秒。越权与缺失返回业务码 404，状态冲突返回 409 |
| `GET /submissions/{id}/images/{index}` | 投稿本人或 `panel_contribution:manage` | 返回本地截图流，COS 截图返回 307 临时跳转。下标从 0 开始，越权与缺失均返回 404 业务码 |
| `GET /submissions/{id}/images/{index}/url` | 投稿本人或 `panel_contribution:manage` | COS 截图返回 `{url, expires_at}`，本地截图的 URL 为空，越权与缺失均返回 404 业务码 |
| `GET /admin/reviews?page=0` | `panel_contribution:manage` | 分页读取待核对投稿、拍摄记录、可核对项及参考值 |
| `POST /reviews/{id}/reference` | `panel_contribution:manage` | 用请求体中的养成重新计算参考值 |
| `PUT /admin/reviews/{id}` | `panel_contribution:manage` | 核对待处理投稿，返回回执 |
| `PUT /admin/config` | `panel_contribution:manage` | 创建或替换配置，移除条目保留历史投稿 |
| `PUT /admin/progress` | `panel_contribution:manage` | 标记或撤回站务整理，可同时处理同一密探的多个项 |

### 配置与进度

`PUT /admin/config` 接收 `expected_revision`、`starts_at`、`ends_at`、`game`、`entries`。时间使用 ISO 8601，窗口含开始时刻、截止时刻不含，最多 72 小时。首次保存的 `expected_revision` 为 0，后续用总览中的版本。每条 `entry` 包含 `operator_id`、`game`、`preset`、`target_ids`（自定义时必填）。密探来自图鉴并支持该游戏。推荐名单由站务在页面填入后保存。

| 预设 | 目标 ID |
| --- | --- |
| `full` | 共 125 项，包含 `level-1` 至 `level-100`、`break-10` 至 `break-90`（步长 10）、`xiuwei-2` 至 `xiuwei-17` |
| `high` | `current-high-{13..19}`，仅匹配给定化极阶段 |
| `max` | `current-max-{1,7,13,19}`，同时匹配 100 级、修为 +17 |
| `custom` | 从上述两类目标任意选取 |

`operators[]` 包含 `entry`、`name`、`avatar`、`rarity`、`prof`、`created_at`、`progress`、`reusable_images` 和 `latest_submissions`。进度以目标 ID 索引，只包含已确认项，每项只给 `source`（`staff`、`player`、`mine`）和时间 `at`。`mine` 按当前 JWT 用户计算。

`reusable_images` 中每类来源取本人、同一游戏、同一密探下最近含该类图片的未撤回投稿，按 `created_at`、`id` 降序查找。每项为 `{ kind, submission_id, index }`。`latest_submissions` 在相同范围内为每个 `target_id` 取最新一份，只返回 `{ target_id, status, suggested_ids }`，同样按投稿时间和 ID 降序排列。客户端从中读取目标格子的投稿状态，以已确认进度优先。

`my_submissions` 提供本人投稿总数 `total`、待核对数 `pending` 和最近一份仍需补拍的回执 `latest_reshoot`。这份回执的目标须仍在名单内且尚未确认，本人随后也没有覆盖该目标的未撤回投稿（含 `suggested_ids`）。没有符合条件的回执时为 null 或省略。投稿分页和总数保留撤回记录，原回执和截图可以继续查看。

`PUT /admin/progress` 接收 `game`、`operator_id`、`target_ids`、`organized`。设为 true 只补未确认项，设为 false 只撤回站务整理。采用、回执和新增确认在同一 Hub Mongo 事务中提交。并发或配置版本冲突由 409 提示刷新。

### 投稿与核对

`POST /submissions` 的 `submission` part 是 `application/json`，包含 `request_id`（UUID）、`operator_id`、`game`、`target_id`、`image_kinds` 和 `cultivation`。页面提示拍图前主辅星全空，并从玩家当前游戏账号记录带上养成快照。无记录时传 `{}`。`cultivation` 支持 `level`、`elite`、`stage`、`level_breakthrough_stage`、`awakened`、`oddity_attack`（攻击蝶）和 `oddity_hp`（生命蝶），各字段未知时可省略或给 null。两个蝶值均为非负整数，上限为 `2147483647`。化极 stage 为 `(星级 - 1) × 6 + 节点数 + 1`。

`image_kinds` 和重复的 `images` parts 按相同下标一一对应，仅描述本次上传的文件。可选的 `reused_images` 为 `{ kind, submission_id, index }` 对象数组，四类均可沿用，每类最多 1 张。来源须为本人在同一 `game`、同一 `operator_id` 下的未撤回投稿。`index` 从 0 开始，必须在范围内且类别与 `kind` 一致。来源的旧 `panel` 或未保存类别的图片按 `level` 校验。

合并后需有 `level`（等级）、`xiuwei`（修为）、`star`（星级）、`oddity`（漆园蝶）各 1 张，共 4 张，且 `images` 至少有 1 张。类别、数量、沿用来源或养成校验失败时，`ApiResult` 返回 `status_code: 400` 和中文 `message`。新传图片支持 JPG、PNG、WebP，浏览器将单张优化至 3 MiB 以内，服务端单张上限为 8 MiB，由媒体存储复核文件头。重试同一批次时复用同一用户下的 `request_id`，比较条件包括按顺序排列的 `image_kinds` 和 `reused_images`。客户端在增删或替换草稿图片后生成新的 `request_id`。窗口关闭后接受已成功请求的重放。

`cos` 模式先向 `POST /submissions/uploads` 发送 `{request_id, game, operator_id, target_id, files:[{kind, mime, size}]}`。新截图 1～4 张、类别各异，单张至少 1 字节、最多 8 MiB，MIME 须为 `image/jpeg`、`image/png` 或 `image/webp`。返回与 `files` 同序的 `[{asset_id, kind, put_url, headers}]`。PUT 签入 `Content-Type`、`Content-Length` 和 `x-cos-forbid-overwrite: true`。浏览器发送原始 Blob，以 Blob 大小自动生成 `Content-Length`。

所有 PUT 成功后调用 `POST /submissions/direct`，提交相同投稿字段，使用 `uploaded_assets:[{asset_id, kind}]` 代替 multipart 图片。`image_kinds` 可省略，若传入须与 `uploaded_assets` 的顺序及类别一致。后端复核资产所属用户、请求编号、游戏、密探、目标、类别、状态和有效期，再通过 HEAD 和最多 16 字节的 Range GET 校验文件大小及魔数。有效资产转为 `ready` 与投稿写入同一事务。文件校验失败返回 `status_code: 400`，标记 `invalid` 并尝试删除对象。每小时清理 `contributions/images/` 下超过 PUT 有效期加 120 秒的 `pending` 或 `invalid` 资产，覆盖无效对象删除失败和原签名尚有效时再次上传的情况。

COS 看图 URL 使用资产的实际 MIME，默认有效 300 秒。本地和 COS 截图均可沿用。撤回保留历史截图及已有引用。

`target_id` 已从名单移除时返回 `status_code: 409`，提示刷新。`suggested_ids` 由所选目标的 `coveredBy` 生成，并按征集条目过滤。站务核对时可逐项选出同批截图实际对应的其他目标。

回执包含 `id`、`game`、`operator_id`、`operator_name`、`target_id`、`image_count`、`image_kinds`、`image_reused`、`created_at`、`status`、`suggested_ids`、`adopted_ids`、`repeated_ids`、`staff_repeated_ids`、`reason`、`problem`、`reviewed_at`、`withdrawn_at`。状态为 `pending`、`reshoot`、`accepted`、`duplicate`、`withdrawn`。`withdrawn_at` 只在撤回时记录。图片按 `reused_images` 顺序在前、`images` 顺序在后。`image_reused` 是与 `image_kinds` 和读图下标对齐的布尔数组。旧投稿中的 `panel` 与未标类别的图片按 `level` 返回，张数、顺序和下标保留。缺少沿用记录时各项均为 `false`。

核对队列每项包含 `receipt`、`submitter_name`、`cultivation`、`target_ids`、`confirmed_ids` 和 `reference`。参考值由面板预览使用的服务端计算器和已启用规则生成，按无星石与投稿记录中的攻击蝶、生命蝶计算。每个缺失的蝶值按 0 计算，审核摘要显示「蝶未填」。参考值只向站务返回生命、攻击或 null。

`POST /reviews/{id}/reference` 直接接收 `cultivation` 对象，用投稿对应的游戏、密探和本次填写的养成计算，成功时 `data` 包含 `hp` 和 `attack`，无可用参考时省略 `data`。该接口只读，养成校验沿用投稿规则，投稿不存在时返回业务码 404。

核对提交含 `decision`（`accepted`、`reshoot`、`duplicate`）和站务对照截图后选出的 `target_ids`。采用时可提交 `cultivation`，校正值另存为 `reviewedCultivation`，省略时使用原投稿快照。补拍必填 `reason`，上限 120 字，可附 `problem`，包含从 0 开始的 `image` 序号和归一坐标 `x`、`y`。采用时，已确认项归入复核，只有首次确认项会增加进度。窗口关闭后站务可继续核对。

### 共建 COS 部署

`share.media.cos.contribution-direct-upload` 通过 `SHARE_COS_CONTRIBUTION_DIRECT_UPLOAD` 配置，默认 `true`，且需启用 `SHARE_COS_ENABLED`。分批发布时可以先设 `SHARE_COS_CONTRIBUTION_DIRECT_UPLOAD=false` 保持旧前端可投稿，待新版前端上线后启用。关闭该子开关恢复 multipart，已提交的 COS 截图继续使用短期 URL，需要保留 COS 连接。

在私有桶的 COS 控制台为 `https://beta-hub.maayuan.com` 和 `https://hub.maayuan.com` 配置 CORS，允许 `PUT`、`GET`、`HEAD` 和请求头 `*`。如现有 CAM 策略只覆盖诊断对象，为 `contributions/images/*` 补齐 `PutObject`、`GetObject`、`HeadObject`、`DeleteObject`。诊断前缀的过期策略继续限定在诊断对象。共建回执和沿用需要保留已提交对象。

建议使用从未开启版本控制的桶，以便 `x-cos-forbid-overwrite` 保护校验后的对象。开启版本控制时，该头不生效，上传仍可正常进行。 [腾讯云 PUT Object 文档](https://www-sg.tencentcloud.com/document/product/436/7749)

投稿的 `suggested_ids` 与 `target_id` 合并去重后，若其中的候选项全部已确认，`decision: "duplicate"` 可省略 `target_ids` 或传空数组。此时用该投稿的 `target_id` 记入 `repeated_ids`，进度保持原值。只要仍有候选项未确认，`duplicate` 仍需显式传入所选 `target_ids`。

### 持久化与接入顺序

- `operator_panel_contribution` 单文档存窗口、默认游戏、顺序条目、配置版本、确认来源和确认时间。业务配置由显式保存创建。
- `operator_panel_contribution_submission` 保存投稿人、提交时的名单项、选定目标、原养成快照、媒体引用及相应类别、沿用来源、核对结果和采用时的校正养成。沿用图保留原 `hub_media` ID，失败回收只处理本次上传产生的媒体。
- 先更新后端，再更新前端。站务进入 `/operator?contribute=1` 并保存配置后，三处入口会在开放窗口内出现。

## 配队入战面板计算器

入战试算与云草稿在生产默认关闭，不影响密探面板、地宫基础面板和原配队。Vite 开发模式与后端 `local` profile 保留管理员预览。开启后，入口为玩家工具 → 入战面板计算器（`/tools/battle-panel`）；试算和草稿不写回图鉴养成或星石装备，云端草稿与原配队分开保存，无需迁移。

准备开放时，先用 `SHARE_BATTLE_PANEL_ENGINE` 和 `SHARE_BATTLE_PANEL_RULES` 指定后端可读的私有运行组件和规则文件，再在后端设置 `SHARE_BATTLE_PANEL_ENABLED=true`。只加载维护者提供的运行组件；开启后文件缺失或无法加载，试算接口返回 503。确认后端可试算，再开启前端 `battlePanel` 构建开关并发布。前端入口和路由仍要求管理员权限；启用后的接口检查登录和 Beta 准入，云草稿另检查账号归属。

# YuanStar embed 同步说明

进入星石背包时，页面同时读取游戏账号列表和星石模块的 JS、CSS。确认游戏账号后，页面检查旧存档、挂载模块，再同步云端背包。账号列表为空时使用本机工作区，读取失败时可点「重试加载」。

首次挂载和紧接着的同步共用同一账号的旧存档检查结果。切换账号时重新检查，云端读取始终等待嵌入模块确认当前账号。

背包整理、养成计划和只读分享的名称汇总都支持通过名称条或组内空白处收起和展开，顶部可批量切换当前筛选结果，养成计划以当前主星／辅星页签为范围。在背包整理和养成计划中，点击星石圆盘仍使用原有编辑入口，批量勾选时显示全部筛选结果。

当前背包、计划背包和只读分享的图片视图按背包栏实际宽度排列星石，每行列数随可用空间变化。

养成计划的图片和表格筛选均使用「仅看计划」，窄屏空间不足时显示「仅计划」。

星石明细会在本机记住当前视图手动选择的排序。背包整理和养成计划的图片与表格视图分别记录，切回或重新加载后恢复。

## 星石突破校准与养成计划（2026-12-01）

- 当前正式来源为 `fix/breakthrough-keep-unknown` 的 `6480a13f2621f1a10f5cc9409363d9633d37b374`。在该提交的干净工作树执行 `pnpm run build:embed`，通过 `scripts/sync-yuanstar-embed.mjs` 同步并校验 12 个资源。本次更新了 JS 和两个构建附属文件 `models/README.md`、`ort/.gitkeep`，CSS 未变。逐文件 SHA-256 见 `docs/yuanstar-embed-manifest.json`。
- 突破关口的次数未知时显示「未知」，不再默认显示「未突破」。保存、JSON 导入导出和本地恢复均原样传递未知值，区分缺字段和显式 `null`。重复识别和确认截图重叠时仍沿用可确认的旧校准；撤销已保存的校准时向云端显式写回 `null`。
- 养成目标按品质限制为白 30、绿 40、蓝 50、紫与橙 60 级。确认完成时核对起点是否已突破只影响本次瓶子消耗，终点选择决定保存的突破状态。

## 星石背包与公开分享（2026-11-30）

- 正式站的星石主页面和公开分享页使用清单中的文件哈希作为 embed JS 与 CSS 的 URL 版本。同步产物后重新构建宿主即可更新请求地址，避免新版页面读取浏览器本地缓存的旧资源。
- 当时正式来源为 `feature/yuanhub-embed` 的 `afeeba05058ac81283dc0e147e8ffd22c34e7732`。从已提交 source commit 的干净工作树正式 build，使用 `scripts/sync-yuanstar-embed.mjs` 校验全部 12 个资源。来源和逐文件 SHA-256 见 `docs/yuanstar-embed-manifest.json`。
- 背包整理与养成计划的图片明细支持按当前范围全部展开或折叠。公开分享复用背包筛选、图片明细和名称汇总，保留只读权限和当前等级；手机使用主辅星页签，桌面滚动区随窗口高度伸展。
- 本次正式构建包含下文 PR #57 的批量删除撤销和恢复导航修复，同时以源代码生成的产物替换历史宿主补丁。

## PR #57 合并后宿主手工补丁（2026-11-24）

- 本次获准直接修改 `yuanstar-embed.js`。清单中的 JS 哈希已不再对应 `_sourceCommit` 的构建产物。该字段记录最近一次正式构建的私有源码提交。
- 实体批删入口 `DA` 经 `cE`、`wn.mutate` 调用宿主 `onPrepareBulkDelete`，把被删实例的云端突破值和原佩戴槽关联到本次撤销记录。`wn.moveHistory` 在撤销时取回记录，重做删除前重新读取佩戴关系。`wn.commitSession` 和 `notifyBusinessCommit` 将本次操作交给宿主并等待保存。养成计划的目标删除沿用原分支。
- Embed 的业务快照省略突破次数和密探槽位。宿主从已同步背包保留突破次数（包括 0 和显式 null），并读取当前佩戴关系。删除使用背包和佩戴版本校验。撤销在同一笔 PATCH 事务中恢复星石、计划和原槽位；原槽位已被占用时提示冲突。发布时先更新支持可选字段 `expected_loadout_revision`、`restore_slots` 的后端，再更新宿主和 Embed。
- `dE({ keepPosition: true })` 保留同账号背包整理与养成计划的视图记录，继续清理编辑草稿。切回时 `uE` 替换已失效的选中项，现有滚动恢复逻辑按新列表范围定位。`OA` 移除了遮罩关闭监听，保留关闭按钮和 Escape。
- YuanStar 源码拥有人需在私有源码同步上述修复及宿主回调约定，再按正式流程从干净提交重新构建，覆盖宿主产物并更新清单与来源提交。

## 草稿保留与本机预览隔离（2026-11-24）

- 当时正式来源为 `feature/yuanhub-embed` 的 `973dd60e82ce8d8935f0713c4cb6f0722bc2f409`。从已提交 source commit 的干净工作树正式 build，经同步脚本校验全部 12 个文件。来源和逐文件 SHA-256 见 `docs/yuanstar-embed-manifest.json`。
- 展开下拉保留当前草稿，组计划切换品质时暂存各品质填写的数量，确认应用后只写入当前品质。养成计划桌面滚动布局对齐 1200px。
- 星石页面从仓内加载 Embed。本机源码预览使用单独的本地入口。

## 批量删除与手机表格滚动（2026-11-23）

- 该轮正式来源为 `feature/yuanhub-embed` 的 `5f72858a84ef52436934491863adaede19a1583d`。从已提交 source commit 的干净工作树正式 build，经同步脚本校验全部 12 个文件。来源和逐文件 SHA-256 见 `docs/yuanstar-embed-manifest.json`。
- 背包整理和养成计划的图片／表格视图均可按当前筛选范围批量删除，也可逐项勾选。勾选模式保留筛选外的已选项，明确显示隐藏数量，确认后整批可撤销。计划背包中的删除只移除对应计划及路线条目。
- 手机表格将列表滚动区限制在表头下方。表格勾选框按表格左缘到名称文字左缘的实际留白居中。图片名称汇总保留组内及组间间距。

## 工作区视图记忆与滚动恢复（2026-11-23）

- 该轮正式来源为 `feature/yuanhub-embed` 的 `74c9cb945e319edc4124bb56899fc365c32eb99f`。从已提交 source commit 的干净工作树正式 build，经同步脚本校验全部 12 个文件。来源和逐文件 SHA-256 见 `docs/yuanstar-embed-manifest.json`。
- 重新打开星石页时恢复上次的背包整理或养成计划。两个工作区分别保留图片／表格和星石明细／名称汇总选择，未选择过时使用图片视图的星石明细。
- 保存、恢复和撤销／重做只更新当前工作区。同账号重新加载保留工作区位置；保存造成星石重排时，表格选中行继续跟随该实例。截图识别成功后留在导入页显示保存结果，可主动切到背包核对；导入档案也不会切换当前工作区。

## 表格背包、筛选与恢复点（2026-11-23）

- 该轮正式来源为 `feature/yuanhub-embed` 的 `add7815f73a40b49c96f4560680d9e4189b51b22`。从已提交 source commit 的干净工作树正式 build，使用 `scripts/sync-yuanstar-embed.mjs` 同步并校验 12 个资源。来源和逐文件 SHA-256 记录在 `docs/yuanstar-embed-manifest.json`。
- 表格背包的主星／辅星通过标签切换，单颗背包编辑需明确保存。桌面图片背包统计两个可见分区，带标签的背包按当前类别和筛选结果计数。手机表格背包随实际结果伸缩，超出上限时内部滚动。
- 恢复点可仅继承养成计划。确认后将匹配到的目标应用到当前背包，无匹配目标时保留当前计划。只读恢复点查询在写入待核实时仍可用。

## 养成计划图片背包与手机布局（2026-11-22）

- 该轮正式来源为 `feature/yuanhub-embed` 的 `bdaad2a0f53af8641a7b584d206f838bd09606ef`。从干净的已提交源码执行 `build:embed`，通过正式同步脚本校验全部 12 个文件。实际来源和逐文件 SHA-256 记录在 `docs/yuanstar-embed-manifest.json`。
- 养成视图下拉提供「星石明细」和「名称汇总」。从汇总下钻后，「名称汇总」显示为「返回名称汇总」，选中后恢复原筛选与滚动位置。教程沿用 `data-growth-drilldown-return`、`data-growth-tutorial-blocked` 与 `data-growth-save-state` 只读标记。
- 两个背包标题旁的「新增」在明细和名称汇总都可用。背包整理可录入实体星石，养成计划从已有星石中选择，明细保存指定实例的计划，汇总按名称和品质预览并确认组目标。提供主星／辅星 Tab 时，新增弹窗默认采用当前 Tab 的大类。
- 桌面养成计划的背包与路线在视口内分别滚动。手机端「仅看待养成」按内容收紧背包高度，「本次选中」左侧保留用量摘要，右侧显示「全选」和「完成所选」。

## 背包图片网格接入

- 背包定点修正可通过现有开发预览验收。先在 YuanStar 执行 `npm run build:embed`，再在 YuanHub 的 `frontend/` 运行 `node scripts/stage-star-completion-preview.mjs <源码工作树>`，打开 `/star?star_bag_preview=1`。该入口使用同一批预览 JS 和 CSS，预览清单记录未提交源码及生成文件的 SHA-256。验收背包整理与公开分享页时，使用 `node scripts/stage-star-completion-preview.mjs <源码工作树> star-sharing-preview`。在 Vite 开发模式下，主背包和普通公开分享链接会自动读取该预览清单，按其中的哈希加载同一份 JS 和 CSS。

- 上一版正式来源为 `feature/yuanhub-embed` 的 `0e6fd827abeef08c7e1cdbd32a020dad218a30f4`。从干净的源码提交执行 `build:embed` 后，通过 `scripts/sync-yuanstar-embed.mjs` 同步并校验全部 12 个资源。嵌入 JS、CSS 和来源清单已更新，worker、模型、ORT 和规则表的哈希与此前一致。
- 宿主通过 `bagDiscUrl(kind, quality)` 传入星石分享使用的圆盘资源映射。传入映射的嵌入背包启用图片网格，嵌入产物通过 `closeBagEditorIfAllowed()` 提供放弃草稿确认。宿主用它保护返回其他页签、导入截图和切换账号等入口。
- 星石明细继续用来源端的分组键。默认综合与当前等级按大类、等级、名称、品质分组，名称排序只用大类与名称。名称汇总按大类与名称分区，使用名称排序的实例顺序。
- 开发预览中的背包整理在桌面提供主星、辅星两列独立滚动，在手机通过「主星／辅星」页签查看同一套星石，两种视图都按背包栏可用宽度自动换行，双栏时每栏每行四至六颗，单栏时每行四至七颗。当前新增入口位于背包标题右侧，手机显示为加号。
- 表单内的等级数字弹窗确认只更新该星石的草稿。点「保存修改」后才通过原工作区保存。经验星曜、养成页瓶子及 OCR 核对仍使用原来的数字编辑路径。

## 宿主等级步进

- 星石等级弹窗在 1 级点击 +10 时跳到 10 级。YuanHub 将这一操作转交给嵌入弹窗已有的等级滑条，仍由原弹窗确认和保存。其他步进以及资源数量沿用嵌入组件行为。

## 云端继承本地采用写入保护（2026-11-05）

- 权威源码为 D 盘现有 YuanStar-dev 工作树的 `feature/yuanhub-embed`，source commit `b10046dc402a5fae314f66e386f2a0f41f7cafe0`。已提交 source commit 的干净工作树正式 build，仅执行 `build:embed` 对应命令，再由 `scripts/sync-yuanstar-embed.mjs` 完整同步 12 个资源并核对字节。
- `cloudPlanInheritance.confirm` 接收本地采用回调，宿主 lease 覆盖 IndexedDB 事务及业务回读；失败保留账号级保护和错误，通过原重新加载入口恢复，不自动重发确认。旧缓存 embed 缺少回调时，宿主在发送确认前要求重新加载。
- 仅生成 JS 与来源 manifest 改变；CSS、worker、模型、ORT、规则文件字节保持原样。未手改生成产物、重构 OCR 或修改页面布局。


## 完整 OCR 佩戴继承提示正式来源（2026-11-02）

- 权威源码分支 `feature/yuanhub-embed`，source commit `31305a2469df2e10c65bc1b8a25ea4c94c60ccc4`。从已提交 source commit 的干净工作树正式 build：执行 `build:embed`，再由 `scripts/sync-yuanstar-embed.mjs` 官方同步完整 12 个资源；manifest 记录此来源及逐文件 SHA-256。
- 完整 OCR 提示改为自动保留能够按名称、品质、当前等级及主辅类型匹配的密探佩戴，无法匹配的槽位清空；旧养成计划继续使用原有继承流程。仅调整现有说明，不增加按钮、弹窗或步骤，不改变历史恢复语义。
- 本次仅生成 JS 和来源 manifest 必要更新；worker、CSS、模型、ORT 与规则资源字节不变。没有手改生成资源或绕过来源校验。
- 首次完整识别成功即提交新 generation；此后的人工纠错走普通 PATCH，不再次继承，也不会自动补回首次未匹配的佩戴。GUI 人工验收与正式部署环境验证仍待后续进行。
- 下述来源均为历史记录，保留供追溯。

## 云端养成计划继承正式来源（2026-11-01）

- 权威源码分支 feature/yuanhub-embed，source commit 5b851bca031c19bae11876905caf584441e057ba。已提交 source commit 的干净工作树正式 build：执行 build:embed，再由 scripts/sync-yuanstar-embed.mjs 官方同步全部12个资源；manifest记录该提交和每个资源SHA-256。
- 新增 cloudPlanInheritance Host参数，云端来源直接复用原 previewPlanInheritance、adjustPlanInheritance、applyPlanInheritance 和同一个 PlanInheritanceDialog；原匹配/弹窗源码及网页OCR本地待办流程保留，不伪造IndexedDB pending。
- 确认/放弃调用账号、来源、generation和revision绑定的云端接口；稍后不修改待办。本地未保存编辑及账号切换继续受保护，不继承佩戴。
- 本次worker、CSS、模型、ORT和规则资源字节未变，仅正式生成JS及manifest哈希更新。没有手改生成资源、跳过SHA或放宽同步脚本。
- 完成来源/字节校验、Host与实际embed的非浏览器定向兼容检查及前端构建；GUI视觉、触控和完整应用人工验收尚未执行。没有push、PR、merge或部署；下述旧来源记录保留供历史追溯。

2026-10-21：宿主与后端增加星石实际突破次数；本轮未同步嵌入产物，私有源码改动由其拥有人接手，见[交接清单](./yuanstar-panel-handoff.md)。下述来源记录保持原样。

## 宿主初始空背包展示修复（2026-10-18）

- 默认空背包仅展示导入引导，宿主隐藏尚未使用的嵌入工作区，避免在未导入截图时露出数量/容量核对警告；根节点仍保持挂载。
- 进入截图导入、手动核对/恢复或已有星石后显示原工作区；识别完成自动返回核对页时，即使识别为 0 颗也显示核对内容。切换账号清除上一账号的手动浏览状态。本次只改宿主可见性，没有修改生成 JS/CSS 或 manifest 来源。

## PR #25 维护者集成补丁（2026-10-18）

- 背包导航与养成教程回归改为实际数字浮层的打开、输入和确认操作，保留等级保存、筛选/滚动恢复、跨页撤销重做及保存期间教程保护断言。
- 宿主使用实际 embed、`fake-indexeddb` 和虚构 File 验证首次三图 Blob 写入失败的原异常、阶段与分类顺序，原 File 重试和重载恢复，追加 Blob/metadata 写入失败的整事务回滚、其他账号保护，以及清空/替换/切账号后的迟到分类。
- 补丁不修改生成 JS/CSS、模型或 manifest 来源；本页下方 source commit 仍对应原作者交付。私有源码未独立重建，华为 QQ 浏览器首次写入及真实浮层视觉/触控仍需人工验收。

## Import Draft 恢复与已验收 UI 正式来源（2026-10-18）

- 权威源码分支 `feature/yuanhub-embed`，source commit `e86a05aa2508e14b9a1e6907de19359cfdb78bfb`。从已提交 source commit 的干净工作树正式 build，执行 `build:embed`，再由 `scripts/sync-yuanstar-embed.mjs` 完整同步 12 个资源；manifest 记录最新 clean 来源和逐文件 SHA-256。
- 包含此前 `598ed0e52ef2147e32e753635edb61ea782e805e` 的 Import Draft 修复：首次 Blob 保存成功后才更新分类 metadata；首次失败保留异常与阶段，并在原 File 仍可用时安全重试；追加失败保护已有草稿。
- 包含已人工验收的桌面养成路线/组编辑区纵向收紧、等级/小数量/资源数量快捷编辑器，以及仅在 initializing 状态显示的 16px 旋转圆环。等级保留滑条，资源支持 ±100；浮层靠近字段，保留原业务确认和保存阶段，关闭不提交草稿，恢复后可继续编辑。
- 本次只有生成 JS、CSS 和对应 manifest 哈希更新；Worker、OCR 模型、ORT 及规则资源与此前正式资源字节一致。保留约 10 秒 / 首图预热、幂等准备、原超时和取消逻辑；不增加模型未就绪时的识别按钮门禁。
- 修复分支通过正常 merge 吸收 YuanHub main `e20e7fd362baa5a06bcdcbc718fccd20979d2528`，无冲突；最新上游的星石宿主页及桌面/移动样式保持不变。不修改 Backend 接口或 YuanStar-public UI。
- 华为 QQ 浏览器底层首次 Blob 写入失败仍需真机验证；本轮交付的是可复现的错误处理与恢复路径。临时预览工具、演示页、环境配置和用户数据不进入正式提交。


## Import Draft 纯修复来源（历史阶段，2026-10-18）

- 权威源码分支 `feature/yuanhub-embed`，source commit `598ed0e52ef2147e32e753635edb61ea782e805e`。从已提交 source commit 的干净工作树正式 build，执行 `build:embed` 后由现有同步脚本完整同步 12 个资源；manifest 记录 clean 来源及逐文件 SHA-256。
- 首次 Blob 写入完成后才保存分类 metadata；失败时保留原始异常与阶段，原 File 仍在页面时可重试。保留追加原子性、账号隔离、清空及 CaptureBatch/OCR 提交流程。
- 本次正式产物仅交付 Import Draft 修复；不包含尚待验收的养成计划紧凑化、等级快捷弹窗及 OCR 加载动画。CSS 与此前正式产物字节一致。
- 华为 QQ 浏览器 IndexedDB 兼容性仍需真机验证；失败注入专项不代表真机验证。本地 UI 预览独立于本正式分支，不提交或推送预览资源。


## 宿主明确拒绝恢复适配（2026-10-14）

PR #23 合并后，仅在 YuanHub 宿主增加明确拒绝的继承标记回退，详见
[恢复说明](./star-rejected-write-recovery.md)。生成 embed 与 manifest 保持本页记录的原来源；未修改或重建私有源仓产物。

## 继承弹窗正文与尺寸（2026-10-13）

- 最终来源 `fix/star-ocr-plan-inheritance`，source commit `c02aa31bd0f59f38de7aaa23f6ea494def5cbfbc`，由已提交的干净源码正式 build:embed 并通过原同步脚本更新完整 12 文件。manifest 来源与逐文件 SHA-256 一致；仅 CSS 资源字节变化，JS、worker 与识别资源保持一致。
- 桌面正文统一 13px，20px 粗标题保持。弹窗宽度上限 640px，高度随内容伸缩并受视口约束；手机正文 14px、表单 16px 和 44px 触控区域保留。继承、取消、确认保存、匹配统计和原操作入口不变。

## 三页面提示与保存状态收口（2026-10-13）

- 来源分支 `fix/star-ocr-plan-inheritance`，source commit `1d7075ee9d76de00ed7cfd6e58af3566fec24f29`。已提交 source commit 的干净工作树正式 build，执行 `build:embed` 后由现有同步脚本复制完整 12 文件；来源 SHA、clean 标识和全部 SHA-256 写入 `docs/yuanstar-embed-manifest.json`。
- 精简导入截图、背包整理、养成计划中的重复提示。数量对比使用已确认的游戏数量，核对原因保留数量/容量归属；恢复点读取失败不显示空列表；计划继承结果按实际目标状态反馈。
- 「查看操作结果」只查询本次完成登记；「重试本次操作」复用原冻结操作 ID 和请求正文，原幂等、账号与库存保护保持有效。确认前说明更新等级、移除完成目标和按实际消耗扣减库存记录。
- 宿主区分读取失败、可恢复的普通保存、替换/计划结果未决和本机待同步。JSON 替换沿用现有持久化保护与重新加载核对，不自动再次替换；库存保存继续保留原记录身份，未知库存保持 `null`。
- 本轮只有本地提交与正式产物同步，未 push、创建 PR、部署或合并远端主分支。专项执行使用虚构数据与现有夹具；真实浏览器文案及本地前后端人工验收仍由用户完成。

## 本地首次突破瓶子录入修复（2026-10-12）

- 来源分支 `codex/local-star-bottle-input`，source commit `854a7493e1744c4b8a4bae3e44dbd3f216ce911c`。从已提交 source commit 的干净工作树正式 build，执行 `build:embed` 后由原正式同步脚本复制完整 12 文件；manifest 记录真实来源与逐文件 SHA-256。
- 未录入瓶子保持 `null`，显示“未录入”；已有读取和保存端口可用时允许首次编辑。加载、保存、待确认或读取错误继续禁用，复用宿主 listed 快照与读回确认，不改其余未知库存。
- 完成按钮保留既有资源判断，并说明未选择、库存未知、库存不足或正在保存的原因。本地 Vite 与正式生产构建均默认开放真实完成；API 目标继续由既有代理配置决定，本地联调使用本地 Backend。发版前须单独确认正式 Backend 已部署兼容接口和事务实现。
- 源修复已完成一次本地提交，本次收口仅涉及 YuanHub 与 Backend，不推送或修改源仓。用户已在本地浏览器人工连续完成多次养成，确认成功提示和养成路线清空；这属于人工验收，不是自动浏览器测试。

## 养成下钻与六步教程兼容（2026-10-11，已人工验收）

- 来源分支 `feat/growth-plan-workspace-p1`，source commit `0b95a91f30aa91989c217e3b81d642993eeb767e`。已提交 source commit 的干净工作树正式 build：执行 `build:embed` 并通过正式同步脚本复制完整产物，来源和每个文件 SHA-256 记录在 `docs/yuanstar-embed-manifest.json`。
- 当时的养成视图按钮复用真实下钻来源，显示「逐颗明细」「名称汇总」或「返回名称汇总」，并引入 `data-growth-drilldown-return`、`data-growth-tutorial-blocked` 与 `data-growth-save-state` 只读标记。
- 只解除养成视图按钮的固定宽度，保持 32px 高度、原 padding 和大类控件尺寸；视图行复用响应式换行。源仓说明见 `docs/growth-tutorial-drilldown-closeout.md`。
- YuanHub 三套六步教程已人工验收，自动触发和已读语义保留，教程仅按可靠状态点击现有视图按钮，不自动选择、保存或完成养成。权威源码及宿主 feature 已普通推送；向上游 main 创建 PR 时 GitHub 连接器返回 `403 Resource not accessible by integration`，当前未创建 PR，需有权限的用户或维护者继续。真实 `STAR_COMPLETION` 仍关闭，公开 Backend P3 尚未确认部署，不宣称线上扣减或 OCR 传输 E2E 通过。

## 此前宿主 main 兼容合并（2026-10-11，历史阶段）

合并时保留 feature 的背包 6:4、养成计划 1:1、独立导入页，以及当时的识别 6 步、使用 7 步、养成 4 步三套手动翻页教程；步骤配置已由上方三套六步收口替代。吸收全站 `TUTORIALS_ENABLED` 和异常、账号过期响应、弹窗与 OCR 让位保护。空背包仅提示先导入，用户自行选择入口；不使用 `BagTutorialDemo`。下面任务单步引导与只读示例章节为 main 的历史实现，不代表当前兼容结果。

本次未重新构建或同步 embed；仍以 `17f28628a126c4255c4d3e502b365f56ed02bcbc` 的正式产物和 `docs/yuanstar-embed-manifest.json` 为准。宿主兼容修复不改变产物、P3 协议或真实完成开关。详见 [兼容合并报告](./star-main-compatibility.md)。

## 当前背包 UI 人工验收后正式来源（2026-10-10）

源码 commit：`17f28628a126c4255c4d3e502b365f56ed02bcbc`，分支 `feat/growth-plan-workspace-p1`。从已提交 source commit 的干净工作树正式 build，再使用现有 `scripts/sync-yuanstar-embed.mjs` 同步。完整 12 文件集合、逐文件字节及 SHA-256 与构建目录一致；manifest 的 `_sourceCommit` 对应该提交，`_sourceWorkingTree.status` 为 `clean`。不使用 dirty staging 充当正式来源。

本次收口包含用户已验收的背包 6:4 单表、编辑与经验摘要、导入页面紧凑留白、上传文案居中、手机重复关系三控件同行与 footer 排列。三个教程入口保留；正文未改写。真实 `STAR_COMPLETION` 仍为 false，公开 Backend 配置及开发演示隔离保留。触控 44px 适配按用户决定延后，操作按钮现有 32px 不变。

源码本次重新运行 TypeScript、pending/bag 17 项、行跟随 10 项、汇总、当前实例编辑、养成计划、Import Draft UI、完成 UI 26 项与 embed build，均通过。此前浏览器人工验收与测量属于开发预览证据，不声明真机、公开服务或真实账号写入验证。宿主构建与专项结果以本轮收口报告为准；历史章节中的“当前”“未提交”等只描述当时阶段。

本轮授权仅提交和安全推送现有 feature，main 只读比较，不 merge、rebase、PR、部署或真实资源扣减。

宿主收口重新运行教程/完成保护/CaptureBatch 接线定向测试 32/32、正式产物与账号恢复行为 57/57、provenance 6/6，以及生产 build 和 OCR gzip 生成校验，均通过。回归用例按已验收的单表和冗余标题移除结果更新；保留实例身份、待养成、OCR 预热/超时、账号隔离与手动教程重放验证。未执行全量测试、真实用户写入或 Backend Mongo 测试。

## 历史 P3-B 人工验收后正式来源（2026-10-10）

源码commit：`836c40c4b55e7787e8ddf1ab47564354b495b82c`，分支`feat/growth-plan-workspace-p1`。最新紧凑弹窗、资源状态、标题独立分行及虚线输入已在源码提交中保留；从已提交 source commit 的干净工作树正式 build，再执行正式同步脚本。全部12个embed文件集合、字节及SHA-256一致，manifest中的_sourceCommit为该提交、_sourceWorkingTree为clean。

本次授权三仓本地提交收口及用户origin同名feature非强制推送；不合并main、不开PR、不部署。真实STAR_COMPLETION仍为false，dev-only隔离演示保留。下面的未提交/未push描述是此前阶段的历史记录，最终推送结果以本次交付报告和远端引用为准。

## 历史 P3-B 完成确认来源（2026-10-09）

源码commit：`d9411b3abf6ad74c01df0c80c11037ede0dd9f9d`，分支仍为`feat/growth-plan-workspace-p1`。为遵守clean来源门禁，在功能及隔离UI验证完成后按用户条件授权做一次本地源码提交；随后从已提交 source commit 的干净工作树正式 build，运行原正式同步脚本。12个文件的集合、字节及SHA-256均相等，manifest使用真实commit和clean来源。脚本只更新阶段无关的说明文字，dirty/HEAD/资源集合门禁不变。

P3-B完成弹窗、实际经验输入、临时突破纠正、固定命令持久恢复和权威Session采用见[交付](./growth-plan-p3b-closeout.md)。普通账号的完成功能默认关闭；隔离演示仅开发环境显式URL启用，Mock模块与虚构fixture未进入生产JS。没有真实账号完成POST，没有push/PR/部署。以下P2-D记录为历史来源。


## 当前 P2-D 本地提交来源（2026-10-09）

源码 commit：`42ae3599a8173fd6c5e81bcde3a9c2fc21a68a1b`，保持 `feat/growth-plan-workspace-p1`。从已提交 source commit 的干净工作树正式 build，再使用 `node scripts/sync-yuanstar-embed.mjs <source-checkout> <committed-SHA>` 完整同步12文件。脚本拒绝dirty source、错误HEAD及未经审查的资源集合变化；核对字节及SHA-256，manifest记录本commit与clean来源。没有手改生成JS/CSS。

已收口 P2-D 名称汇总批量目标编辑、已达标抵扣、稳定实例分配、人工换选、过期保护、原子本地应用与Undo，以及用户认可的紧凑UI。成功提示保留文案和2600ms，只切换普通信息状态；错误提示保持红色。组分配37项、源码typecheck/规则/JSON专项、embed和库存身份/API行为54项、库存writer26项通过。provenance验证全部资源；隔离截图未入库。详细交付及P3只读协议判断见 [收口报告](./growth-plan-p2d-closeout.md)。以下“未提交”段落仅记录此前阶段状态。


## P2-D 组级分配修正（2026-10-09，未提交）

继续从 P2-C source commit 加当前 dirty source 正式 build:embed，完整同步12文件与源码/产物 SHA-256。组目标降序，已达标仅抵扣，待养成分配使用工作区稳定等级/来源位置顺序；预览四列优先与紧凑档位。复用原批量提交、冲突保护及Undo，不改云端/JSON模型或资源扣减。详见 [分配修正报告](./growth-plan-p2d-allocation-review.md)。以下章节是此前阶段记录。

## P2-D 组编辑 UI 收紧（2026-10-09，未提交）

从下述 P2-C commit 加当前 dirty source 正式 build:embed，完整同步12文件并更新源码/产物 SHA-256。仅组编辑模板、样式、统一下拉接线及路线 DOM 高度调整；分配算法与业务持久化保持原样。源码 dirty清单增加 web/src/growth-route-controls.ts。验收见 [UI 调整报告](./growth-plan-p2d-ui-review.md)。旧章节描述为此前交付状态。

## 当前 P2-D 名称汇总批量目标编辑（2026-10-09，未提交）

基于P2-C源码commit `2af9d51a40ea6b083a7f597b28c9d28963f27de5` 的dirty源码正式build:embed，完整同步12文件；manifest记录tracked及新增源码文件hash。名称汇总组目标编辑复用planTargets和原Session/云保存；无groupGoals、无跨generation映射、无资源扣减。保持现有右侧布局/卡片/按钮尺寸。宿主P2-C本地提交为`7cec39af300b197a84b93659b22b9ef9d5ca96e3`；P2-D未提交，不push/PR。下文clean来源为P2-C提交时的历史。

## 当前 P2-C 本地提交来源（2026-10-09）

源码commit：`2af9d51a40ea6b083a7f597b28c9d28963f27de5`，分支保持`feat/growth-plan-workspace-p1`。从已提交的干净工作树正式build:embed，完整12文件与构建目录/manifest SHA-256一致，保留此前用户UI。未确认库存显示未知，可靠冲突显示实际数量，目标仅出现在反馈中；writer幂等状态机不变。本地提交，不push或PR。下文dirty来源为此前开发历史。


## 当前 P2-C 库存冲突恢复（2026-10-08，未提交）

沿用源码 HEAD `847b408f278368016305721fe64f21e6eb8e3890` 和 `feat/growth-plan-workspace-p1`，从 dirty source 正式执行 `build:embed`。完整同步12个文件；没有手改生成 JS/CSS。manifest 保留 dirty 标记及全部源码改动文件的 SHA-256，不把用户后续 UI 调整归属到干净 commit。

仅新增瓶子冲突恢复接线 `onAcceptBreakthroughInventory` 和结构化 pending 反馈：已确认只 GET，可靠基线下用户可接受当前库存，未确认沿用原记录重试。保留当前缺口行与空选择摘要微调；CSS、worker、模型、ORT、规则表相对本轮开始字节不变。详细状态机、验证和人工验收边界见 [P2-C 审查包](./growth-plan-p2c-review.md)。下文其它版本说明为此前历史，不代表当前工作树已提交。

`public/yuanstar-embed/` 下的文件**不是**本仓库的源码，而是 YuanStar 浏览器产品（嵌入构建）
的构建产物，由维护者在同步时手工复制进来：

| 路径 | 来源 |
| --- | --- |
| `public/yuanstar-embed/yuanstar-embed.js` | YuanStar 嵌入构建的 ESM 入口（`export { mountYuanStar }`） |
| `public/yuanstar-embed/yuanstar-embed.css` | 同一次构建的样式产物 |
| `public/yuanstar-embed/assets/browser-vision-worker-<hash>.js` | 同一次构建的浏览器视觉 worker（本轮 120,560 bytes，约 0.115 MiB） |
| `public/yuanstar-embed/models/`、`ort/`、`reference/` | 运行时模型与 ONNX Runtime 资源 |

本仓库内没有构建这些产物的脚本，公开的 YuanStar 仓库也不包含嵌入构建入口，
**因此本仓库无法复现或审计这两份 JS 的源码差异**。这也正是它们被标记为
`linguist-generated` / `-diff`（见 `.gitattributes`）的原因。

## 当前缺口行与空选择摘要微调（2026-10-08，未提交）

从下述 P2-A/B source commit 上的未提交工作树正式 build:embed，完整同步12个资源。缺口小字与紫星曜标签垂直居中，位置提示改为同行最右侧；卡片标签和按钮高度不变。未选择时摘要也展示经验、紫星曜和三种瓶子，以0占位并保持标签/粗体。

manifest 保留 source commit，`_sourceWorkingTree.status` 为 `dirty`，列出本次4个源码/专项测试/审查文档变更及 SHA-256，未伪称干净提交。12个资源的文件集、字节和哈希一致。1440/390px 单项/多项缺口定向检查通过，未执行无关全量测试或真实账号写入；本次不 commit。

## 此前 P2-A / P2-B 审查收口（2026-10-08，本地提交、未发布）

- source commit `847b408f278368016305721fe64f21e6eb8e3890`，分支 `feat/growth-plan-workspace-p1`。已提交 source commit 的干净工作树正式 build；通过 `build:embed` 完整同步12个资源，未手工编辑 JS/CSS。
- manifest 的 `_sourceWorkingTree.status` 为 `clean`，不保留旧 dirty 哈希记录。12个产物与 `web/dist/embed/` 文件集、字节及 SHA-256 完全一致。
- 源码 `web/src/business/growth-route.ts` 统一清理已达成/失效目标，`web/src/growth-route-controls.ts` 管理数字与拖动交互；保留路线多选、账号本机顺序、累计资源估算和约4.5卡内部滚动。云投影不携带顺序，不代表跨设备同步。
- 新增全选、紫星曜缺口折算与摘要标签、数字粗体和序号虚线；既有按钮高度保留。三种教程入口维持对应场景。完成养成仍 disabled，瓶子 writer 和 Backend 均未改。
- 专项验证、文件清单及边界见[审查收口报告](./growth-plan-p2-closeout.md)。只进行两仓本地提交，未 push、merge、rebase 或创建 PR。

## 此前 P1 本地提交集成（2026-10-08，未发布）

- authoritative source仓为`drifty13/YuanStar-dev`，分支`feat/growth-plan-workspace-p1`；source commit：`d0d1760edf2442edea45eaf983fd1f533789e742`。
- 本次为已提交 source commit 的干净工作树正式 build：在`web/`执行`npm.cmd run build:embed`，完整同步12个文件到`public/yuanstar-embed/`。构建前后源码工作树均clean，未手改JS/CSS。
- manifest的`_sourceCommit`为上述P1 commit，`_sourceWorkingTree.status`为`clean`。12个产物的文件集、字节与SHA-256均与构建目录一致；重新构建后的产物与本轮专项行为测试使用的产物字节完全相同。
- 运行reference为`YuanStar_Phase0_6A_经验星曜与突破材料规则_更新.xlsx`，旧workbook已由正式流程替换。
- 保留计划页「应用筛选」及没有「清除」的最终方案。筛选后的选中/草稿按可见集合收敛；路线独立使用当前账号所有targetLevel>level的星石。
- 背包整理与养成计划有意共用最新五色品质背景、对应深色文字和600字重，无描边；尺寸、布局与按钮高度维持用户已验收状态。经验星曜与瓶子资源标签保持独立样式。教程入口位置与文案保持。
- `onReadBreakthroughInventory(accountId)`复用当前账号的inventory/current；`onSaveBreakthroughInventory(accountId,itemId,count)`已接入真实inventory/import单项listed盘点（含0），不是纯静态UI，不覆盖其他库存条目。经验编辑复用原星石工作区保存。
- import确认后的读回冲突可能长期保留pending、阻止再次编辑及账号切换。用户明确将恢复机制归入P2，不阻止本地开发提交；正式发布相关写入功能前必须完成安全重读、重新编辑、确认记录不重复提交及账号恢复保护。
- 右侧多选、数字排序、拖动与顺序持久化、路线累计资源、可完成位置/精确缺口、选择汇总、完成养成和扣料均留待P2；checkbox与完成按钮当前disabled，序号readonly。
- 本轮通过：源码TypeScript、经验规则/突破边界/展示、19项pending-only、10项view-follow、实例更新/汇总/历史、资产流程；宿主43项Node专项、62项行为、6项provenance，以及Vue/JS检查、正式构建与diff检查。Python专项因解释器缺pytest/openpyxl未执行成功，受影响Python语法检查通过。
- 所有写入测试使用mock/隔离fixture；未测试真实账号库存写入，未重跑完整CI/手机真机/视口矩阵。本地commit不代表已发布，不push、merge、rebase或开PR。

完整收口与P2清单见[养成计划P1报告](./growth-plan-p1-closeout.md)。下列其它来源均为此前构建历史，以本节和当前manifest为准。

## 同步时必须记录

每次更新 embed，请在 PR 描述里给出：

1. YuanStar 侧的仓库、分支与 commit（或 tag）；
2. 生成命令（YuanStar web 构建命令）；
3. 本次同步涉及的宿主可见行为变化。

## 当前星石新手引导正式构建（2026-10-05）

以下源码构建信息由 #20 同步者提供。本次维护者集成能校验提交的产物与 manifest 哈希，
并执行真实产物行为测试；当前无法访问该源码 commit，未独立重建 YuanStar embed。

- source repo：`drifty13/YuanStar-dev`；source branch：`feature/yuanhub-embed`。
- source commit：`23a64c8a23ce45310902bd4967397bbaff6e1e7b`；commit message：`fix(ui): 完善重复行图片名称省略`，已 push 到对应 origin 分支。
- 从已提交 source HEAD 的干净工作树，在 `web/` 下执行 `npm.cmd run build:embed`；构建前后 worktree 均 clean。
- 完整同步 12 个文件 `web/dist/embed/` → `public/yuanstar-embed/`，逐字节一致；没有手改 bundle。正式产物与上一开发构建完全一致。
- manifest 的 `_sourceCommit` 指向上述 commit，`_sourceWorkingTree.status` 为 `clean`，不再保留 `changedFiles` / `sourceFileHashes`。全部产物 SHA-256 由 provenance test 校验。
- 包含重复行图片名称省略、操作与箭头空间约束、图片查看桌面宽度收窄和同实例排序视角跟随；删除允许无选中。worker、模型、ORT 与规则表字节不变。
- 当时宿主包含 6 步识别教程与 7 步使用教程；2026-10-07 的任务引导改造见下节。教程状态不写入星石业务数据。

### 2026-10-07：宿主任务驱动 Onboarding

- 删除 6 页识别 + 7 页背包的手动导航。当前提示只读投影 embed 已有 DOM：上传区 → 分类处理中 / 未确认图片 → 确认分类 → 可开始识别。只有实际聚焦重叠控件时才解释重复整行；无重叠可直接 OCR。识别确认弹窗和 OCR 进度期间教程让位。
- 首次成功 OCR、有真实核对证据且没有历史的账号，仅出现一条「先检查识别异常」提示；正常结果不用逐条确认。编辑、名称汇总、养成、经验、撤回和存档收进统一「星石帮助」，按需展开。
- 「稍后再看」/ ESC / 切 Tab 只暂停本次页面访问的该账号引导；「跳过此提示」只隐藏本次当前阶段。仅「完成引导」或「不再自动提示」持久化 `yuanhub:star-onboarding:v2:<站点用户>`，同一用户跨游戏账号共享已读偏好。旧 v1 关闭即已读的记录不迁移；有历史的账号继续保持安静，仍可从帮助重看。
- coachmark 自动避让目标、关联动作、焦点控件与固定导航；空间不足时收起，提供单击展开 / 上下换位。已可见目标不滚动；只在阶段进入且目标完全离开可用视口时定位，保留 reduced-motion、安全区、44px 触控和焦点恢复。没有教程拖动或遮罩阻断产品操作。
- Header、教程示例、截图要求和核对说明合并到同一个帮助结构。MaaYuan 自动采集文案明确仍在接入中；本地原图默认展示带框和短 caption 的局部放大，完整截图为次级动作。二级示例弹窗继续使用既有 Escape / Tab 层级。
- 工作区上方保留独立「重新查看识别教程 / 重新查看使用教程」按钮，准备完成后可一键呼出当前任务引导，无需展开帮助。空背包且无 OCR 核对证据时进入真实上传任务；已有背包或核对证据时显示异常核对提示。手动重看不改变已读偏好；原帮助中的重看、示例入口仍保留。

没有修改 embed 生成产物、OCR、业务持久化或云同步契约。宿主依赖 `.thumbnail-card[data-import-image]` / `.is-classifying` / `.is-unconfirmed`、`[data-confirm-pool]`、`[data-start-ocr]`、`.overlap-controls`、`#toggle-ocr-review` 与 `.ocr-review [data-review-image]`；后续同步 embed 时必须运行实际产物的投影测试，避免 DOM 语义漂移。

本次最小验证：

```sh
node --test test/recognitionTutorial.test.js test/bagTutorial.test.js
npm run test:behavior -- behavior/recognitionTutorial.spec.js behavior/bagTutorial.spec.js behavior/starRecoveryUx.spec.js behavior/embedProduct.spec.js
```

浏览器验证使用既有开发服务上的隔离宿主预览：真实 embed 与本机 OCR，账号 / 云 API 为 fixture；不作为真实登录和后端同步验收。真机 Safari、安全区、弱网与真实账号的跨访问提示偏好仍需人工确认。

### 2026-10-07：此前主线集成与教程可达性

- 保留主线默认“背包与核对”、独立“养成计划”展示及“导入截图”入口；教程重看入口随当前阶段切换。
- 使用教程进入每一步时显示背包工作区，“找到想看的星石”步骤展开筛选，避免被计划视图或空态隐藏。
- 教程关闭/完成后将焦点交还入口；入口被移除时回退到工作区。在底层产品操作时关闭教程不会抢走焦点。
- 移动教程的拖动、关闭、示例与导航按钮至少 44×44 CSS px；coarse pointer 下横屏/平板的桌面卡片同样保持此尺寸。示例弹窗继续复用既有焦点管理。
- 游戏账号切换关闭旧教程并废弃未完成的状态检查，不把切换当作用户读完教程；站点用户的已读记录仍按原教程 key 隔离。
- 保留主线的账号同步队列、CaptureBatch 持久化确认、恢复与导出保护；本次没有手改 embed bundle。

定向验证：

```sh
node --test test/recognitionTutorial.test.js test/bagTutorial.test.js test/starCaptureTransport.test.js test/starCaptureDraftReceipt.test.js test/starCaptureLifecycle.test.js test/legacyHostAccountMigration.indexeddb.test.js test/yuanstarEmbedProvenance.test.js
npm run test:behavior -- behavior/recognitionTutorial.spec.js behavior/bagTutorial.spec.js behavior/starRecoveryUx.spec.js behavior/embedProduct.spec.js
```

### 合并主线空背包修复：按需只读示例

保留主线 `58e83d1` 的独立 `BagTutorialDemo`：空背包用户可在「星石帮助 → 编辑、养成与进阶技巧 → 查看只读示例背包」主动展开天府、武曲和文昌各一颗的示例，切换背包 / 养成示例。示例控件只读、经验数值仅用于说明；不挂载第二个 embed，不连接账号、保存、导入、同步、导出或真实历史接口。关闭帮助后回到原真实页面与视图，重开示例从背包示例开始；切账号关闭旧帮助。

空背包且没有 OCR 核对证据时，「重新查看当前引导」进入真实上传流程；即使识别后背包仍为 0 颗，只要有核对证据就仍提示检查异常。真实工作区保持挂载，不被示例替换或隐藏，概览不会被三颗示例污染。原七页演示、教程控制业务页签和横屏拖动已由任务提示、按需帮助及自动避让替代。

## 此前 UI 修复正式构建（2026-10-05）

- 源码分支为 `feature/yuanhub-embed`，source commit 为 `e65664c8f4407e59f932573e39fa130e363380fb`。
- commit message：`fix(ui): 修正星石背包视图跟随与图片布局`；已 push 到 `origin/feature/yuanhub-embed`。
- 从已提交 source commit 的干净工作树正式 build；在 `web/` 下执行 `npm.cmd run build:embed`。
  当次 manifest 的 `_sourceWorkingTree.status` 为 `clean`，不再使用上一轮未提交 checkpoint 的 provenance。
- 本轮修正重复行标记长文件名约束、图片预览 560px 宽度上限、新增与排序变化后的同实例视角跟随；删除允许清空选中。
- 完整同步 `web/dist/embed/` 的 12 个文件至 `public/yuanstar-embed/`，逐文件 SHA-256 一致。
  worker、模型、ORT 与规则表字节不变；未手改 bundle。
- 继续保留已提交的识别教程 V1 UI 名称与只读 `getRecognitionTutorialStatus()`；教程仍在 Vue 宿主中共用 overlay。
- 当次 YuanHub 的使用教程开发、embed/provenance 同步保留为未提交改动，随后已由用户人工查看确认。

## 2026-10-05：宿主导入确认与移动端衔接

- 当时 embed/sourceCommit 保持 `91ce034f4aae2a68a4b3c387e44149fe6302a922`。
  本机没有 YuanStar 源码；本轮只改宿主、测试与说明，没有手改生成产物或重建 embed。
- 宿主不再无条件把 `importCaptureBatch` 的 `undefined` 当成功：只有当前账号的
  schemaVersion=1 Draft，transport.source/captureId、全局图片顺序、图片 metadata 与持久化 Blob
  均匹配该批次，才受理旧产物的空返回。确认在一个 readonly transaction 内完成，复用现有
  无创建/无升级的 IndexedDB 打开方式；存储异常保留原错误，未知返回值拒绝。
  显式 `true` 按公开成功契约受理，`false` 仍报 superseded。未来上游升级返回值后可移除该兼容读取。
- `imported` 生命周期标记只作为恢复线索：即使已有标记，也要确认同账号/同批次 Draft 的完整
  metadata 和 Blob 才显示“已恢复”；缺失或被替换时重新下载导入。失败保留 pending、路由及重试入口。
  导入/确认阶段不 consume，提交成功并退休 Draft 后的清理顺序不变。
- 首次账号同步结束后才应用最新持久页签。加载时切页只更新偏好；账号变化复用既有 latest queue，
  过期/卸载的准备结果不触发切页、云读取或导入。这是宿主入口的收敛，不声称已统一 embed 内部
  mount/review/无账号初始化的全部加载链；完整修复仍需上游源码。
- 合法跨版本 CaptureBatch 保持放行；宿主在导入成功状态中持续显示截图版本、当前工作区版本和
  实际识别版本提示。提示随账号/批次变化清理，不修改 OCR context 或 CaptureBatch metadata。
- 移动 toast 放到顶部安全区，避开底部恢复工具和页签，并引用现有 toast 层级；toast 无操作按钮，
  不拦截点击。重要导入错误仍由宿主持续状态与重试按钮呈现。coarse pointer 下计划按钮及当前编辑
  按钮至少 44×44 CSS px；桌面保持当前 32px 紧凑视觉。
- `/star` 的 PWA 安装邀请排除已进入宿主基线，本轮不重复修改全局 PWA 组件。
- 已新增/更新只读 Draft、真实 vendored 导入/并发替换、页面加载/换账号/恢复、OCR timeout 后主动
  重试及初始化中卸载测试。**本轮未运行回归套件，也未做浏览器/真机 OCR 或生产 gzip 验收。**

用户最小验证（仓库根目录）：

```sh
node --test test/starCaptureTransport.test.js test/starCaptureDraftReceipt.test.js test/starCaptureLifecycle.test.js test/legacyHostAccountMigration.indexeddb.test.js test/yuanstarEmbedProvenance.test.js
npm run test:behavior -- behavior/embedProduct.spec.js behavior/starRecoveryUx.spec.js
```

布局另验收 390/768/1440、1080±1、388×608 短高度、横屏、安全区与 coarse pointer；必要时补 320px。
Worker mock 只能证明生命周期与重试路径，不能证明真实识别结果或手机网络表现。

## 此前局部 UI 修复来源（2026-10-03）

- 源码分支仍为 `fix/import-draft-lifecycle`，已提交 source commit 为 `91ce034f4aae2a68a4b3c387e44149fe6302a922`，
  commit message 为 `fix(ui): refine star plan action layout`。
- 此 commit 仅修改 `web/src/product.css`：三个计划按钮与左侧当前背包按钮统一为 32px 高；恢复与快捷靠左相邻，重置靠右。
  规则同时适用于宽屏和窄屏，保留既有同宽、自然收缩和单行文字设置，没有改动其它 UI 或 handler。
- 当前 vendored embed 由该已提交 source commit 的干净工作树正式 build 产生；在 `web/` 下执行 `npm.cmd run build:embed`，
  构建前后 source 均 clean。manifest 的 `_sourceCommit` 指向上述 commit，`_sourceWorkingTree.status` 为 `clean`，不含 `changedFiles`。
- 全部 12 个资源与构建目录 SHA-256 一致；仅 `yuanstar-embed.css` 变化，JS、worker、模型、ORT 与经验规则资源字节均不变。
- 320 / 351 / 390 / 430 / 768 / 1024 / 1440px 真页复核通过：按钮 32px 等高，三个计划按钮同行且文字单行，恢复 / 快捷左邻，重置靠右，无横向溢出。
- 下节 external-WASM 构建来源为此前正式基线；当前产物来源以本节记录为准。

## 此前正式构建来源（2026-10-03，external-WASM 修复）

- 源码仓：私有 YuanStar 源码仓；分支为 `fix/import-draft-lifecycle`。
- 已提交 source commit：`6446e4c6f46d0477130f7d9a37ab7827549badef`，
  commit message 为 `perf(ocr): externalize browser runtime wasm`。
- 此前 vendored embed 由此已提交 source commit 的干净工作树正式 build 产生；当时构建前后 source 均 clean。
  本轮 source commit 仅包含 `web/vite.config.mjs`、`web/vite.embed.config.mjs`、`web/package.json`、
  `web/scripts/verify-ocr-build.mjs`、`web/tests/asset-pipeline.test.mjs`；manifest 的 `_sourceWorkingTree.status` 为 `clean`。
- 两个 Vite 配置都保留默认 client conditions，并加入 ORT 1.27.0 官方
  `onnxruntime-web-use-extern-wasm`；Vite 8.2.0 worker 继承 resolver，实际命中 `ort.wasm.min.mjs`。
  没有引入不受支持的 `worker.resolve`，没有修改 `web/src/ocr.ts`。
- 在 `web/` 执行正式 `npm.cmd run build` 和 `npm.cmd run build:embed`；入口仍为 `web/src/yuanstar-embed.ts`。
  两个 build 都附带最小护栏：动态查找唯一 worker、体积小于 1 MiB、没有 WASM data URI、外部 MJS/WASM 非空。
- 完整镜像 `web/dist/embed/` 到 `public/yuanstar-embed/`，全部 12 文件 SHA-256 一致。
  相对基线只更新 worker 与 `yuanstar-embed.js`；CSS、模型、dictionary、ORT 和经验规则资源字节不变。
- 删除 `browser-vision-worker-Bt0Z67D1.js`，新增 `browser-vision-worker-BuVcSjOG.js`；无旧 worker 残留。
  worker 从 36,089,650 bytes（34.418 MiB）降至 120,560 bytes（0.115 MiB），节省 35,969,090 bytes（34.303 MiB，99.67%）。
  两份闲置 embedded WASM 已移除，完整外部 WASM 的 base64 编码及 `data:application/wasm;base64` 均不存在。
- 外部 runtime 保持同一 variant，与 package、public、standalone、embed 和基线资源逐字节一致：
  MJS SHA-256 为 `0a1e718d99c41b22c21f2520ff4f9e883a6b5533856e398d21816ee8eb8185d3`；
  WASM SHA-256 为 `d1ab1b94b16a65b29d710d0b587b29e7bed336827577623913479b8afe8113e6`。
- external-WASM 修复验证阶段运行正式 worker 与旧 baseline worker 的 40 张真实图片，完整结构化业务结果 40/40 一致。
  ignored 插桩入口继承本轮正式 resolver 与原模型，用于内部 tensor/crop 观测；两侧结果逐项匹配正式 worker。
  15 组 Web/WASM tensor bit-identical，40 次 detection boxes 和 1,665 组 crop pixel hashes 一致。
  BrowserOcrRuntime → reconcile → automatic resolution → finalize 回放 40/40 一致，总 inventory 743 项。
  回放使用实际浏览器输出注入引擎，不包含真实账号持久化或后端提交验证。
- Chrome 中正式 worker 初始化实际请求 worker JS、原 ORT MJS/WASM、det/cls/rec 和 dictionary，共 7 项；WASM 仅请求 1 次。
  手机验证见下节用户补充的 HTTP smoke；本轮没有重新验证手机后台挂起、弱网、HTTP cache 或 Brotli。
- `docs/yuanstar-embed-manifest.json` 记录已提交 source commit、干净源码状态与全部资源 SHA-256；provenance 测试逐文件校验。
- 模型、OCR preprocessing/postprocess、阈值、runtime 参数、10 秒 / 首批有效图片双触发预热、300 秒初始化 timeout 和 UI 均不变。
  本轮未做 HTTP 压缩、缓存策略、CDN、Service Worker 或模型量化；这些后续事项尚未完成。

## 2026-10-03：external-WASM commit 收口与手机 HTTP smoke

- 从上述新 source commit 的干净工作树重新执行正式 `npm.cmd run build` 和 `npm.cmd run build:embed`，
  构建前后 source 均 clean，standalone 与 embed 产物相对修复验证阶段没有字节漂移。
- 完整核对并同步重新构建的 12 个 embed 文件；仅保留 `browser-vision-worker-BuVcSjOG.js`，
  worker 仍为 120,560 bytes，两项 build 的 <1 MiB guard 均通过，embedded WASM 不存在。
  外部 MJS/WASM、三个模型和 dictionary 的 SHA-256 与 baseline 完全一致。
- 用户补充的 Android 局域网普通 HTTP `/star` smoke：OCR runtime 已成功运行 2/2 图片，
  worker、external WASM 和 models 均正常；最终应用结果到 workspace 时，因 HTTP 非 secure context 下
  `crypto.randomUUID()` 不可用，按现有安全 UUID 语义拒绝，提示“当前环境无法生成安全的 starInstanceId”。
  该结果归类为 HTTP 环境限制，不作为 external-WASM regression；此记录来自用户手机实测，Agent 未重复该手机测试。
- 不修改 starInstanceId 生成策略，不加入 `Math.random` fallback；正式 HTTPS 环境保持现有安全 UUID 语义。
- 两仓仅提交本阶段 source 修复与 embed/provenance 同步，不 push，不启动后续压缩、缓存或模型阶段。

## 宿主 ↔ embed 契约（宿主依赖，改动需同批同步）

宿主 `src/pages/star/index.vue` 依赖以下行为，缺少任一项会退化成错误状态：

- `importCaptureBatch(batch)`：必须等 Draft 真正持久化后才 resolve。
  契约要求：**若批次被其他操作顶掉、没有写入 Draft，必须返回 `false` 或 reject**，
  不能静默 resolve；宿主据此抛出 `star_capture_import_superseded` 并保留 pendingCapture。
  **当前产物仍未满足显式返回值契约**：成功及部分被替换分支均 resolve `undefined`。
  2026-10-05 起宿主使用上节的只读 Draft 证据确认兼容成功，缺失/不匹配拒绝，不能仅靠空返回报成功。
  无 verifier 或未知返回值报 `star_capture_import_unverified`，同样保留待处理。
  上游仍应成功显式 `return true`、被替换 `return false`（或 reject）后重新同步产物，
  才能去掉宿主对内部持久化 schema 的兼容依赖。
- `onCaptureCommitted({ source: 'maayuan', accountId, captureId, jobId })`：
  在 OCR 结果提交且 Import Draft 退休之后触发；宿主收到后才 consume 后端临时截图。
- `getActiveTab()` / `setActiveTab(tab)`、`onActiveTabChange(tab)`、`setHostAccount(accountId)`：
  宿主切换账号与标签页时使用；程序自动切换阶段通过同一个 callback 同步宿主高亮。

## 2026-10-02：CaptureBatch provenance 与边缘残片同步记录

### 源码与构建来源

- 源码仓：私有 YuanStar 源码仓（公开访问返回 404，故不在本仓库记录链接）。
- 集成工作树：同步者本机工作树（绝对路径属本机信息，不入库）。
- branch：`fix/import-draft-lifecycle`。
- 历史同步 commit：`fd1cf7c89919a495203d0b8e2596572fa920633b`；当前正式来源以上节记录的新已提交 source commit 为准。
- 构建入口：`web/src/yuanstar-embed.ts`。
- 生成命令：在 `web/` 下执行 embed 构建（Windows 为 `npm.cmd run build:embed`）。
- 同步基线完整镜像 `web/dist/embed/` 到 `public/yuanstar-embed/`，共 12 个文件。
- **完整性状态**：12 个文件当前在 YuanHub 中的 SHA-256 记录在 `docs/yuanstar-embed-manifest.json`，
  并由 `test/yuanstarEmbedProvenance.test.js` 逐文件比对。当前产物来源以「当前局部 UI 修复来源」记录为准。
- 当时新 worker：`browser-vision-worker-Bt0Z67D1.js`（数字 `0`），删除了 `browser-vision-worker-Ci-YovYF.js`；
  本轮又以 `browser-vision-worker-BuVcSjOG.js` 替换，当前仅保留上节的新 worker。
- 所有 embed 产物通过 `.gitattributes` 的 `-text` 原样保存构建字节，
  避免 Windows checkout 换行转换改变 hash；保留构建中资源原有的 LF 或 CRLF。
  `models/ppocrv6_chars.txt`、`models/README.md`、`ort/.gitkeep` 相对旧 Git blob
  仅保留本次 build 原有的 CRLF，资源内容没有变化。

产物哈希以 `docs/yuanstar-embed-manifest.json` 为唯一来源（12 个文件全覆盖）；
`test/yuanstarEmbedProvenance.test.js` 会逐文件比对，本节不再重复硬编码，避免文档与
测试各存一份、更新时漏改。

### 宿主可见变化

1. `CaptureBatch.gameVersion` 仅作为合法值受检的兼容 metadata 原样传递，
   不再因与 workspace 不同阻止原始截图导入；当前 workspace/account 的游戏版本
   继续决定 OCR context 和持久化。
   历史风险为跨版本批次静默放行；2026-10-05 宿主已增加导入后的非阻断告警，
   standalone/upstream 的批次入口仍建议同步提示。
2. MaaYuan 自动 CaptureBatch 带明确的 `maayuan_capture` provenance，
   进入内部 `layoutHint: maayuan_mumu`；不通过尺寸、filename 或 sourceImageId 猜来源。
3. 仅在 provenance、720×1280、full viewport、`phone_9_16_v1` 条件全部满足，
   且能检出用于抬高上界的 tab 矩形时，才使用 MuMu fast path
   （检不出 tab 矩形时退回 profile 边界，只会多一些上边缘残片，不会丢数据）；
   canonical top 为 `272 / 1280`，bottom 为 `1044 / 1280`。
4. 边缘残片的分层命名：worker 对 `completeness !== "complete"` 的卡片产出
   `status: excluded_partial`；入口把**所有**非 complete 的卡片收进
   `excludedOrdinaryOccurrences`（`reasonCode: incomplete_card`，不只是上下边缘，
   也含其它不完整原因），再映射为 `kind: "fragment"`、review tier 2、
   `inventoryAction: exclude_fragment`，因此不进入普通 Tier1 review。
   `excluded_partial` 这串只存在于 worker 内，在 `yuanstar-embed.js` 里 grep 不到。
5. provenance 只写入 CaptureBatch 路径（手动上传构造的对象从不带 `origin`），
   因此只有自动采集会进入 MuMu `272 / 1044` 裁剪。
   注意：worker 中「按视觉选中的 tab 下沿抬高上界」的分支对所有被分析图片生效、
   不受 provenance 约束（手动上传也可能触发；通常是 no-op，但 tab bar 偏高时会把
   首行卡片判为残片）。「manual 保持保守路径」只对 provenance 与 fast path 成立。
6. footer OCR：**本次 vendoring 的 diff 无法证实**「已删除此前慢版 footer OCR 路径」——
   新旧 worker 中 `footer` 字样均为 0 次，`tabOcrMs` / `profileContentBoundsMs`
   计数一致。该结论仅来自源码侧声明，本仓库不重复断言其成立。
7. 不自动触发 OCR，仍由用户手动点击识别；import / commit / consume 的接口与语义与上一版
   一致（包含上面已标注的、仍未闭合的 `importCaptureBatch` 返回值缺口）。

### 已有源码侧回归证据（源码侧证据，本仓库无法复核）

以下为本次同步所依据的已完成源码侧真实回归，本轮宿主 vendoring 不重复执行。
这些数字来自源码侧回归环境，本仓库既无源码也无法重跑，**只能作为同步者提供的
证据引用，不构成本仓库可验证的结论**：
8 个真实自动采集 batch、101 张 main/support 截图、28 张 manual 对照，共 1,661 candidates。
fragment 从 135 到 140（top 59 到 64，bottom 76 不变）；Tier1 从 5 到 1。
剩余一条是独立的 `hierarchical_level_order_conflict`，不属于 fragment，仍待后续处理。
其它 1,520 accepted 结果的 name / level / quality / status 不变，manual generic path 无变化，
provenance 无泄漏，extra footer OCR = 0；structured 总耗时约 276.2s，前轮约 277.4s。

## 移动端 OCR 初始化与恢复

- 现象：手机浏览器 / PWA 在开始识别后可能长期停留在“正在初始化识别引擎”，图片进度保持 `0 / N`。
- 根因：浏览器视觉 worker 的 `initialize` 请求原先没有超时边界。
  YuanHub 的 PWA 明确不预缓存 `yuanstar-embed/**`，首次使用需要在线加载较大的 worker、WASM 与模型资源；
  当移动浏览器挂起 worker、网络请求迟迟不结束或初始化无法返回时，Promise 会永久 pending，UI 也就无法进入失败态。
- 当前已提交源码使用下文的双触发后台预热和 300 秒 worker 初始化硬超时；超时会终止 worker 并返回可重试错误。
- 初始化阶段提示首次需要加载较大的本机识别资源；手机端超时提示保持页面前台并使用稳定网络，
  初始化失败提示刷新页面后重试。预热仅准备引擎，识别仍由用户主动开始。
- 本次仅同步正式 source build，没有在 vendored JS 上叠加补丁。

## 2026-10-03：星石 UI 与移动端交互定向修复

- UI 与移动端交互修复已包含在 `fix/import-draft-lifecycle` 的
  `e044691d07f8c97deff7ddcd46214d51b1009ab2`；该阶段产物从此已提交 source HEAD 构建，当前产物来源以上节为准。
- 生成命令：`web/` 下 `npm.cmd run build:embed`；入口仍为 `web/src/yuanstar-embed.ts`。
- 初始化超时、双触发预热与手机恢复指引均已进入源码；
  本轮没有新加 OCR 性能优化、模型、识别规则或算法修改。
- 同步内容为构建生成的 `yuanstar-embed.js` 与 `yuanstar-embed.css`；全部 12 个资源与
  `web/dist/embed/` 逐文件 SHA-256 一致。worker、模型、ORT 与经验规则资源字节不变。
- 宿主以 `onActiveTabChange(tab)` 接收 OCR 完成等程序阶段切换，桌面与手机共用现有 activeTab。
- 原图预览使用单列可收缩 Grid 与 contain，卡片触摸长按激活后跨池移动，激活前滑动保留滚动；
  候选修改态隐藏自己的操作行，取消在左、确认在右。数量与计划按钮只调整文案和宽度。
- 仅执行定向回归及 embed 构建；手机真机拖拽、浏览器安全区和真实 OCR 链路仍需人工验证。

## 2026-10-03：OCR 双触发预热与初始化 timeout

- 双触发预热与 timeout 修复已包含在上节的已提交源码 commit；
  使用 `web/` 下 `npm.cmd run build:embed` 从干净 source HEAD 重新生成产物，没有手改 bundle。
- embedded 与 standalone 共用两个预热触发器：首次有效图片进入立即 prepare；
  否则在 `mountYuanStar` 首次 `renderPage()` 返回后设置 10 秒 timer。
  timer 在账号恢复、工作区加载、经验规则请求之前创建，不等待这些异步任务结束。
- 第一批图片覆盖手动选择、拖入、粘贴、有效 CaptureBatch 接收和待识别 Draft 恢复。
  两个触发器复用 `startProductOcrPreparation`；每个 mount 的 coordinator 只自动尝试一次，
  runtime 同时复用 preparing Promise / ready engine。卸载或挂载失败会清理延迟 timer。
- worker 初始化 timeout 为 300000 ms；timer 仅在 worker client 的 `initialize()` 内、
  创建 worker 后、发送 initialize 请求前创建。10 秒预热延迟不计入 300 秒窗口。
- 当前 run 若加入进行中的 prepare，而 prepare 以 `worker_initialization_timeout` 或
  `engine_initialization_timeout` 失败，直接返回 failed，不自动再 initialize。
  旧 prepare 已失败后才开始的 run、或 timeout 后用户再次主动开始的 run，仍可重新 initialize。
  非 timeout 的 joined prepare 失败保持既有一次恢复尝试；错误分类按明确 code 匹配。
- 保留失败 worker 清理、手机 timeout / initialization failed 恢复提示和现有浏览器缓存行为。
  不改模型、OCR 算法、识别规则、PWA precache、UI 样式或上一轮宿主修改。
- 此前双触发预热修复阶段仅变更 `yuanstar-embed.js`；当时 CSS、worker、模型、ORT、经验规则资源均不变。
  完整 12 文件与构建目录 SHA-256 一致，当前哈希以 manifest 为准。
- 此前修复阶段的定向验证包含源码 TypeScript、runtime / worker / import 测试和执行真实 vendored embed 的
  fake timer 回归，覆盖 10 秒延迟、双 trigger、310 秒 / 303 秒超时边界及卸载清理。
  真实手机网络、后台挂起与 OCR E2E 未在本轮验证；本阶段最终收口只重建、同步与提交 YuanHub，不 push。

## 待办

- 公开的 YuanStar 仓库目前没有嵌入构建入口（`mountYuanStar`、`src/product-import-draft.ts`
  等只存在于构建产物中）。建议把嵌入构建入口与其 CI 一起公开，或改为由 CI 从
  YuanStar 构建后发布到本仓库，从而让 embed 差异可被 review。
- worker 的两份闲置 embedded WASM 已由本轮官方 export condition 移除，当前 worker 约 0.115 MiB；
  不再按每次同步增加约 36 MB 估算。内容 hash 命名与资源存储方式保持现状。
- 上游把 `importCaptureBatch` 被顶掉的分支从裸 `return` 改为 `return false`（或 reject），
  以闭合上面的宿主 ↔ embed 契约缺口；同步后在本仓库补返回值断言。
- 宿主已为跨版本 CaptureBatch 增加非阻断告警；上游 standalone 入口可同步提示，
  保留 `capture_game_invalid` 合法性校验。
- 明确「仅看待养成」开关是否进入视图快照/恢复（当前视图快照不含该开关状态）。

## 2026-10-03：计划编辑按钮布局小修

- 本次仅调整 `web/src/product.css` 的计划按钮规则：两端对齐、均匀分布，宽度充足时同宽，
  空间不足时自然缩至内容宽度；360px 以下收紧按钮内边距和间距，始终保留单行文字和 44px 高度。
- 此前按钮小修阶段由源码执行 `npm.cmd run build:embed`，当时产物差异只有 `yuanstar-embed.css`。
  当时 JS、worker、模型、ORT 与经验规则资源字节均未改变，完整 12 文件与构建目录 SHA-256 一致。
- 已在运行中的 `/star` 真页检查 320 / 351 / 390 / 430 / 1440px；按钮同行，窄屏无水平溢出。
  没有修改按钮 handler 或其它 UI；该修复已进入当前正式 source commit，最终收口不继续调整 UI。

## 2026-10-03：上一阶段最终收口验证（external-WASM 修复前）

- 当时从已提交 source HEAD 执行 `npm.cmd run build:embed` 通过，构建前后源码工作树干净。
- 完整同步后，全部 12 个 vendored 文件与构建目录及 manifest SHA-256 一致；相对同步前产物没有任何字节变化。
- `node node_modules/vitest/vitest.mjs run behavior/embedProduct.spec.js behavior/starRecoveryUx.spec.js`：16 / 16 通过。
- `node --test test/yuanstarEmbedProvenance.test.js test/starCloudStatus.test.js test/starCaptureHostWiring.test.js`：8 / 8 通过，含 provenance 校验。
- 两仓 `git diff --check` 通过；只提交 YuanHub 当前阶段的 8 个文件，不 push。

## OCR 旧计划延后继承

该阶段 embed 来自 fix/star-ocr-plan-inheritance 的已提交干净源码 928dda73193055d967373bb37b1b3402ea0897e7。OCR 先保存空计划的新背包与证据，旧计划来源保存在账号本地恢复点及待继承工作流；核对背包后进入计划视图，读取最新库存进行组级预览，确认只 CAS PATCH 计划，取消不放弃来源。支持同浏览器刷新，跨设备的云端完整旧计划提取仍未支持。

正式同步脚本只允许单个 browser-vision-worker 哈希文件名替换，先拷贝并校验全部新资源，再删除该明确的旧 worker；其他资源集合变化仍拒绝。manifest 和完整产物集合对应同一源码提交。

## 2026-10-13：OCR 工作区收口与精简继承弹窗

当前正式来源为 fix/star-ocr-plan-inheritance 的本地源码提交 07a4b015d72f1272ee1d6b1360a10167360773a0。从干净已提交来源正式 build:embed 后，使用既有同步脚本更新完整12项并核对字节/SHA-256；worker仍为 browser-vision-worker-DebJzGkA.js。未手改生成物。

修复业务快照与CAS元数据混比造成的假失败，保留权威回读与版本校验。正常 OCR 完整保存后立即切到 bag 并展开核对；持续本地失败保留草稿、单独报告恢复状态，不重复 rebuild。待继承只在危险操作时阻断，计划页才自动预览。弹窗按旧背包、新背包、旧计划、新计划精简，宽屏双列、手机单列，并与页面共用柔和下拉的实现和样式。源码详细记录见其 docs/ocr-workspace-handoff-and-inheritance-ui-review.md。

## 2026-10-13：继承成功提示与名称汇总返回位置

已验收阶段先在宿主本地提交为 98b495982aa64dcc9f4b26e9b89f24b5c442e3f6（正式来源 07a4b01）。本阶段正式来源为原私有修复分支 fix/star-ocr-plan-inheritance 的干净提交 0025f2f4ecb3c63cdd9630a72ce9aca0300f8c42；提交后 build:embed，再通过既有同步脚本核对完整12项字节和SHA-256。本轮生成物仅JS与manifest发生变化；CSS、worker和其余运行资源不变，没有手改生成物。

两处旧计划继承成功 Toast 复用 info；名称汇总下钻来源绑定原视口，bag/plan 分别保存导航与列表/整页位置，右侧路线独立保留。无效组安全回退，账号/重建清理；只保存当前挂载内存，不新增云端或后端字段。详情见 docs/ocr-inheritance-ui-followup-review.md 及源码同名审查记录。

### 撤销入口补充

正式来源更新为 fix/star-ocr-plan-inheritance 的干净本地提交7d35b57224ecae0585e0795a85fb35aede5feb02，提交后build:embed及既有同步脚本完整12项字节/hash核验通过。左箭头与Ctrl+Z恢复历史导航时明确绑定其viewport，重做保存离开位置；右侧路线独立保留。CSS和worker未变，未手改生成物。

### 跨页面纯导航历史隔离

来源451d5b699da1366c85b484362acc43522db3dabd，fix/star-ocr-plan-inheritance；干净已提交源码build:embed及既有同步脚本完整12项核验通过。纯UI undo/redo只取当前页记录，真实业务数据历史仍共享；保留另一页纯导航redo，不重构业务历史。新增导航边界测试，未改提示文案。

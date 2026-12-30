# YuanHub 开发规则

Claude Code 和 Codex 共用本文件及所涉及目录的 `AGENTS.md`。个人模型偏好、提示词和终端调度方式放在各自的用户级配置中。

## 工作树与边界

- 编辑前执行 `git rev-parse --show-toplevel`、`git branch --show-current`、`git status --short`；只编辑当前 Worktree，不切换写死的分支，不跳到旧工作区。保护已有修改，不 reset、stash、clean 或覆盖他人成果。
- 这是一个 Monorepo：`frontend/`、`backend-rs/` 和 `backend/` 共享根 Git 与分支，不创建子仓、第二套分支或跨工作区符号链接。前端负责 Vue/Vite 页面、API 调用与公开开发者文档；后端由 Rust 提供 API、权限与持久化，Kotlin/Spring 保留迁移与备用能力。保留两端 AGENTS.md 的领域约束。
- 两端分别安装依赖、测试、构建与部署；API/DTO/协议变更同时检查调用方、两端契约及兼容发布顺序。操作见 [Monorepo 手册](docs/monorepo-operations.md)，旧多仓发布脚本仅作历史资产。
- 未经当前会话明确授权，不 commit、push、创建 PR、merge、远端写入或部署。所有者可在 main 直接开发及 Push，不强制 PR；外部贡献者须 PR 并经所有者审核。

## Codex Native 与项目记忆

- 普通开发直接进行，不强制 PRD、Design、Task、Research、Remember、固定阶段或归档门禁；复杂需求可用 Codex 原生 Plan。
- 由 Codex 主持任务时，默认由主会话完成探索、实现与最小自检。由 Claude Code 主持时，可按用户授权的流程委派给 Codex。额外子 Agent 仅在用户明确要求或适用 Skill 明确需要时启用，DSH 按下文约束由用户启动。
- Mini-Trellis 只存放可复用知识与跨会话记忆。需要既有规则或历史决定时才检索，确认了长期有用的结论才记录；已有主题优先更新原文件，不重复存档。spec promotion 仍须用户确认。
- `.trellis/` 仅供本地使用。未安装 CLI、未初始化记忆或未批准 Hook 不影响开发、测试和构建。
- 先定位再读取，只加载相关规范与局部源码；搜索/日志输出通常控制在约 12 KB 或 160 行，必要安全证据不受此限制。改动接口、配置、脚本或用户行为时同步直接相关文档。

## 公开文档
- 文档面向使用者、贡献者和运维人员，说明当前支持的功能、前提、操作和限制。
- 保留快速开始、开发规范、接口契约、测试说明、部署与回滚手册及必要的架构说明。
- 运维手册写可复用的步骤、判断条件和失败恢复，示例使用虚构值、占位符及仓库相对路径。
- 禁止写入真实环境细节、访问凭据、个人信息、私有目录和可关联的用户记录。
- 研究笔记、任务计划、交接、审查过程和执行日志保存在仓库外或本机忽略目录。
- 决策记录只写背景、决定与影响。日期只用于更新日志和决策记录。
- 修改行为时同步维护对应文档与示例，移除失效描述和链接，避免多处维护同一规则。
- 提交前按公开读者视角检查差异，确认示例可复用且没有泄露内部信息。

## 开发服务与数据安全

- 查询线上反馈和 MaaYuan 诊断时，优先使用 `yuanhub-feedback` MCP。工具、个人令牌配置和读取顺序见[接入说明](tools/yuanhub-feedback-mcp/README.md)。
- 起草玩家反馈回复时，第一句先答玩家问的事。整体写成两三句口语短句，像真人随手回：不写成说明文，不展开内部原因，不用客服腔，写完删掉能删的解释。问了几件事就逐项答，每项一句；需要操作时，用一两句说清从哪进去、怎么做、会看到什么，不写实现细节。没核实的就说明具体哪一点还没确认，不用「已实现」或「有所改善」笼统带过。
  - 已实现的改动要说清已上线还是待更新，版本号放在顺口的位置，不固定开头。已发布的前端改动用包含该改动的实际站内版本；待发布默认取最新 `frontend/v*` tag 的下一个补丁号，另选版本时以实际版本为准。纯后端改动不报前端版本，尚未发布时说明在下次更新里生效。
  - 只起草，发送回复仍须用户确认。
- 统一使用当前树 `./dev.sh`，默认使用 Rust（Rust 2024 工具链和 Cargo）。设置 `YUANHUB_DEV_BACKEND=kotlin` 可切换到 Kotlin（JDK 21 和 Gradle Wrapper），agent-test 自动使用 Kotlin。优先复用现有服务；只有确实需要且尚未运行时才按需执行 `./dev.sh frontend`、`./dev.sh backend` 或 `./dev.sh preview`。不得自行运行 bootRun、npm run dev、vite 等重复启动命令。
- 不擅自重启、停止已有服务；确需操作先说明原因并获确认。端口占用时停止并报告，不终止他人进程。临时数据、日志、依赖与构建输出只放本树忽略目录。
- 默认共用本机 MongoDB 的 MaaBackend/HubBackend 与 Redis DB 0 开发数据，仅隔离应用端口和本地配置；保存、删除会影响共享数据，不自动清库或迁移。`./dev.sh --print-env` 查看地址；`preview` 监听 `0.0.0.0`，局域网可访问；`containers` 才显式使用原私有容器。不操作 Tailscale Serve/Funnel。
- 本地开发与调试可使用上述开发数据；写入限于当前任务已授权范围，破坏性操作仍须确认。此许可不适用于自动测试：自动测试继续使用下述隔离测试库与键命名空间，不把开发数据作为测试夹具或清理对象。
- 自动测试仅使用 TestMongo 分配并注册的随机测试库和 TestRedis 的进程专属键命名空间。不得对共享开发/生产数据运行事务或 Redis 语义测试，不得绕过夹具、flush Redis 或使用开发库；具体约束见 [测试文档](docs/development/testing.md)。鉴权、账号隔离与数据保护不得因减轻流程而弱化。

## 最小充分验证

- 日常改动在任务代码全部改完后运行 1 次与改动直接相关的快速检查，预计合计 1 分钟内完成，例如在 `frontend/` 执行 `npm run test:static` 或运行单个相关测试文件。开发过程中不反复运行；失败修复后只复测失败项 1 次。纯文案、文档改动只看 diff；日常改动不新增测试。
- 全量测试、预计要跑几分钟的测试及生产构建须当前任务明确授权。发布流程和 CI 按各自规则执行，不受此限。
- 鉴权/账号隔离，以及数据迁移、删除、批量写入两类改动须在任务收尾时跑定向测试；复用相关测试类，例如在 `backend/` 执行 `./gradlew criticalTest --tests '<相关类>'`，不跑全量。criticalTest 由 `backend/build.gradle.kts` 中的 `criticalTestClasses` 清单决定，新增关键类时加入该清单，跨模块依赖同步检查 `scripts/release.py` 的 `critical_checks`。
- Push/PR 按组件运行后端 `test`（main 单文件规则改动命中增量缓存时按包测试，其他情况跑完整单测） 和前端 `test:static` + build。前端仅改测试目录时只做静态检查。格式检查保留手动入口。CI 不部署。
- 已有测试中的纯文本断言因正常改动失败时，直接删除该断言，不修补以迎合；不得弱化有效的安全断言或无理由 skip 测试。
- `integrationTest`、contract、behavior、realistic、stress、architecture、apiSchema、mutation、`./scripts/test.sh` 均为手动诊断工具，不是门禁。测试数据隔离与浏览器自动化默认关闭的规则不变，入口见 [测试文档](docs/development/testing.md)。只报告实际执行的检查，不把源码检查当成浏览器或生产验收。

## UI/UX 与浏览器边界

- 所有 UI 设计、修改、分析与评审任务先读取 `b-end-design-system`，并按范围读取 [页面开发与玩家体验规范](frontend/docs/standards/page-development.md)。B 端 Skill 负责通用交互规则、业务结构与组件选型，不给普通玩家页面套后台骨架；涉及移动端追加 `mobile-design-system`。`ui-ux-pro-max` 按需补充调研与建议，不主导最终设计。用户提供界面截图、设计稿或原型图片要求分析、评审或还原时，必须读取这三个 Skill，按职责使用相关章节；不机械叠加完整流程，不可用时如实说明。普通照片识别及纯后端且不影响交互的任务不触发。
- 涉及 UI/UX、页面设计或重要视觉调整时，主控先判断是否调用 `prototype-to-code` Skill（按复杂度选 Fast / Design / Fusion；`/ui-page-polish` 是它的整页改版入口）。明确且简单的样式修改、普通 Bug 走 Fast 直接实施，不启动完整流程。原型放 `frontend/.prototypes/<task>/`，Git 忽略、不进生产构建，运行时代码不得引用。
- 功能扩展默认增量设计，不隐含整页重设计；按页面规范第 6 节说明玩家任务、功能归属、旧任务保护与界面净变化，第 11 节同时检查新能力和受影响旧路径。局部改动可用几句话，不增加固定审批或全量审计。
- 浏览器自动化默认关闭。本任务未获用户明确授权时，不运行 Playwright/Puppeteer/Cypress/Chrome DevTools、真实页面访问/自动登录、E2E 回放、截图/视觉对比或视口矩阵；不为此启动浏览器/服务、安装依赖或修复无关测试环境。普通“测试”“验证”“集中回归”不构成浏览器授权。
- 常设例外（只读，只在 `./dev.sh` 服务已在运行时，不启动或重启服务、不点写数据的按钮）：前端页面、样式或布局改动可按受影响的页面和视口定向运行 `tools/web-test` 的 `sweep`；`prototype-to-code` 流程内可截原型和生产页做视觉比对，默认用手机 390×700 加 1 个视口，手机只截当前可视区，不截整页长图，按偏差定向修正最多 2 轮。build/test/lint/typecheck 仍按上文规则。
- 真实布局、交互、触控与浏览器表现由用户手动验收；按本次影响提供简短的页面、操作、预期及必要视口。取消浏览器自动化不取消必要的非浏览器安全/契约/隔离验证，不删除已有 E2E。
- 子文档、历史方案及 Skill 中的实机、浏览器、截图和视口检查清单统一作为用户手动验收参考，不是 Agent 本地交付门禁；保留的浏览器脚本仅供用户选择使用，Agent 执行仍须当前任务另行明确授权。历史任务的授权与通过记录不延续到新任务。

## DSH 与交付

- DSH 仅在鉴权/账号隔离或数据结构/迁移的大改动时，由用户按需在独立会话启动，平时不用、不自动派发；以原始需求、真实使用预期和最终 diff 独立找反例，不照搬开发者测试设计。
- DSH 按改动检查真实路径、边界、重复操作、失败/恢复及相关账号隔离；UI 扩展同时检查入口可发现与旧主任务，遵守相同浏览器授权和数据隔离边界。
- 核实问题后修复，不削弱断言迎合验收。最终只报变更范围、风险、实际检查、未验证事项与必要下一步；需要 DSH 交接时提供原始目标、改动范围和已知边界，不将自测结论当唯一标准。

## 发布

- Push 到 main 和 PR 自动按组件运行轻量 CI，不部署；集中发布检查在明确准备发布时进行，手动诊断入口保留。
- 根 `./release.sh --prepare` 冻结 main SHA、选择组件版本，并发执行所选组件的本地检查、GitHub JAR 构建和前端构建上传。前端本地只跑 `npm run test:static`，后端跑 `test`，按生产基线差异选取 `criticalTest`、迁移和 beta 测试，`--stress` 跑完整发布检查并追加 `stressTest`。发布基础设施变更才跑对应回归，详见[测试说明](docs/development/testing.md)。全部完成后 `--status` 查询，`--publish` 须另行明确授权。不得修改 VERSION 只为版本 PR，不复用其它 SHA/attempt 的结果。
- `--prepare` 检查通过后，Agent 须汇报候选并询问是否部署。取得明确确认后才能运行 `--publish --yes`。
- GitHub 远端配置、正式 tag、部署、回滚分别确认，保持部署开关现状。见 [发布设置](docs/release-settings/README.md) 与 [操作手册](docs/monorepo-operations.md)。
- 发版前在根 `CHANGELOG.md` 的 `[Unreleased]` 整理玩家说明。prepare 归档，发布后生成公告卡片和站内草稿。公告分发见[发布公告与更新日志](docs/release-notes.md)。

<!-- TRELLIS:START -->
# mini-trellis

This project uses mini-trellis as a memory layer. Working knowledge lives under `.trellis/`:

- `.trellis/spec/` — durable contracts (short markdown; read `index.md` first)
- `.trellis/research/` — topic inbox (`<topic>.md`; `README.md` is not a topic)
- `.trellis/workspace/` — per-developer journals

Record a session with `/mini-trellis:remember` (Claude/OpenCode), `/mini-trellis-remember` (Pi), `$mini-trellis-remember` (Codex), or the `mini-trellis-remember` skill (Cursor and DeepSeek Harness). When earlier decisions or relevant project rules are needed, use `mini-trellis mem recall "<topic or path>"`; expand evidence with `mini-trellis mem read "<ref>"`. No search is required for unrelated work. Promote lasting boundaries into spec with `mini-trellis-update-spec`.

Record only confirmed decisions, reusable research findings, or the session/compact handoff. Skip ordinary turns and unconfirmed guesses. New installs write notes without an automatic git commit; use `mini-trellis doctor` to check host wiring and `mini-trellis refresh --dry-run` before refreshing assets.

Keep confirmed rules short and faithful. Unconfirmed scope, exceptions, and implementation choices stay open or are labeled as inference, not added to the contract.

For a confirmed update, follow this short order: read the existing topic; edit that file; read it back and check the new rule, limits, and negations; run `python3 ./.trellis/scripts/add_session.py --title "..." --summary "..." --topic <actual-topic-path>`; read the journal and check its topic link. Journal-only success is not topic success; report partial writes accurately. New notes follow the requested or discussion language; updates preserve the document language.

When recall excerpts already answer the question with source and qualifiers, cite them and stop. Expand only missing context; do not repeat a lookup or fall back to dialogue-only `search` merely to reconfirm sufficient evidence.

mini-trellis does not create or drive tasks.

Managed by mini-trellis. Edits outside this block are preserved.
<!-- TRELLIS:END -->

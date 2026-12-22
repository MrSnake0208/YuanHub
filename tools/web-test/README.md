# YuanHub 网页体验测试

独立 Node ESM 工具。覆盖 14 个页面的桌面（1440×900）、平板（1024×768）、手机（390×700）首屏。玩家通过照常的业务入口使用 YuanHub，测试命令和报告入口位于本目录。

- `config/pages.mjs` 维护巡检页面、登录场景、视口和可选的 `maskSelectors`。
- `scripts/` 提供登录态保存和只读巡检，`tests/` 提供原生截图 Diff 与 Midscene 体验脚本。
- 登录态、截图、基准和报告默认写入仓库根 `.test-artifacts/web-test/`。

## 安装和连接

在仓库根目录执行：

```bash
cd tools/web-test
npm install
cp .env.example .env
```

使用 Node 20.19+、22.12+ 或 24+，以及已安装的 Google Chrome。默认通过 Chrome channel 启动隔离浏览器，使用独立会话。若使用 Playwright Chromium，将 `.env` 设为 `BROWSER_CHANNEL=`，然后执行 `npx playwright install chromium`。

优先复用已有 YuanHub 开发服务。工具默认从根 `./dev.sh --print-env` 的 `Frontend:` 行读取地址，失败时回退到 `http://127.0.0.1:5173`。需要其他本地地址时在 `.env` 中设 `BASE_URL=http://127.0.0.1:<端口>`。工具通过浏览器访问已启动的前端，服务按仓库根 `./dev.sh` 的约定启动。

需读写夹具时，按 [agent-test 沙箱手册](../../scripts/agent-test/README.md) 从仓库根完成 `setup → start → init`，确认使用隔离数据库、账号与 Redis 命名空间，再将 `BASE_URL` 指向沙箱前端（默认 `http://127.0.0.1:5173`）。为沙箱使用独立登录态，可以通过 `STORAGE_STATE` 指向提前保存好的沙箱文件。相对路径以本工具目录为基准。

## 本机演示账号

日常开发服务的只读截图可在本目录的 `.env` 设置 `WEB_TEST_DEMO=local`，留空 `BASE_URL` 和 `STORAGE_STATE`。工具从当前工作树读取端口，只向本机后端登录，核对返回的用户 ID。凭据保存在根目录下的 `.dev/local-demo/credentials.json`（目录 0700，文件 0600），字段为 `email`、`password`、`id`，仅限独立的 `yuanhub-demo@example.test`。局域网浏览器需自行登录，勿分享令牌或提交凭据。涉及写入的自动化仍使用隔离沙箱。

已有默认 agent-test 沙箱时，可改用以下配置。首次创建沙箱按上面的沙箱手册操作。

```dotenv
BASE_URL=http://127.0.0.1:5173
WEB_TEST_DEMO=1
STORAGE_STATE=
```

沙箱未运行时，在仓库根目录执行 `python3 scripts/agent-test/agent.py start` 并保持运行。巡检按视口、视觉回归和 Midscene 按登录后用例，通过普通玩家登录接口获取独立会话。登录态只在内存中使用，无需运行 `npm run auth:save`。只巡检公开页时不会登录。

两种模式下，临时截图都要使用 `lib/env.mjs` 的 `resolveBaseUrl()` 地址。每次新建浏览器上下文时调用 `demoStorageState()`，例如 `browser.newContext({ viewport, storageState: demoStorageState() })`。不要直接读取旧的个人登录态或打印返回值。

显式指定 `STORAGE_STATE` 优先使用指定文件。切回个人登录态时将 `WEB_TEST_DEMO` 设为 `0` 并清空 `BASE_URL`。不同端口的登录态不能通用。

## 手动保存登录态

```bash
npm run auth:save
```

在弹出的浏览器完成登录，按需切换到目标游戏、通过 Beta 校验，再回终端按回车。默认登录态写入 `.test-artifacts/web-test/auth-state.json`，权限为 `0600`。会话过期时重新运行此命令。使用自定义 `STORAGE_STATE` 时，将新文件移到对应私有路径或更新配置。登录态应与当前 `BASE_URL`、环境及账号对应。报告、基准和缓存可能包含账号界面或诊断数据，分享前按需脱敏。

## 三端巡检

```bash
npm run sweep:public
npm run sweep
PAGES=today,cart VIEWPORTS=desktop,mobile npm run sweep
FULL_PAGE=1 SWEEP_SCOPE=auth npm run sweep
```

每组页面和视口生成首屏 PNG、`summary.json` 记录及单文件 `gallery.html`，完成后打开终端给出的路径。`.test-artifacts/web-test/sweeps/latest-gallery-path.txt` 保存最近一次完成的报告路径。点击「仅看异常」查看溢出、裂图、重定向、白屏风险、Console、未捕获异常和 HTTP 问题，点击截图放大，按 Esc 关闭。巡检完成后在报告中判断页面结果。无登录态的受保护场景显示「未登录跳过」，登录页始终用访客会话。

`SWEEP_SCOPE` 支持 `public`、`auth`、`all`，默认 `all`，与 `PAGES` 取交集。设置 `FULL_PAGE=1` 才保存整页，嵌入式 HTML 体积会随截图增加；手机默认看首屏，仅在明确需要整页时使用此选项。白屏风险根据主体可见文本长度提示，需结合截图判读。应用的 Beta 或功能开关触发跳转时，详情会记录最终路由。

## Playwright 视觉 Diff

```bash
npm run visual:update
npm run visual:diff
npm run report:playwright
```

首次用 `visual:update` 建立本地基准，查看并确认后再运行 `visual:diff`。报告可比对实际截图、期望和差异图。后续只有界面变更符合预期才更新对应基准，例如 `PAGES=cart VIEWPORTS=mobile npm run visual:update`。视觉检查共用巡检的页面范围和视口筛选。基准在 `.test-artifacts/web-test/baselines/`，比较时保持浏览器版本、字体、视口、账号和数据尽量一致。确认稳定性后，可为真实的动态元素在 `config/pages.mjs` 添加具体遮罩选择器。

## Midscene 体验验证

1. **ChatGPT 订阅（默认）**。保留 `.env.example` 中的 SIWC 三行配置，清空 `MIDSCENE_MODEL_BASE_URL` 与 `MIDSCENE_MODEL_API_KEY`（包括从 shell 继承的值）。在本工具目录运行 `npm run midscene:login` 并按终端指引手动授权。可用模型以账号权限为准。[Midscene 订阅配置](https://v1.midscenejs.com/chatgpt-subscription)
2. **旧版 Codex 登录**。移除 `MIDSCENE_MODEL_AUTH_MODE=siwc`，启用示例中的 `codex://app-server` 地址和相应模型。使用 `codex login status` 确认 PATH 和登录。此接入已弃用，通常较慢。[Midscene 旧版接入说明](https://v1.midscenejs.com/chatgpt-subscription#legacy-reuse-your-codex-sign-in)
3. **独立视觉 API Key**。移除 SIWC 设置，填写供应商 URL、密钥、有视觉能力的模型 ID 和对应模型族。示例列出 OpenAI、Gemini、Qwen-VL、豆包兼容地址。旧 `OPENAI_API_KEY` 也可用于认证配置检测。[Midscene 模型 API 配置](https://www.midscenejs.com/model-api-setup)

```bash
npx @midscene/cli model verify
npm run midscene:run
VIEWPORTS=mobile npm run midscene:nocache
```

用例仅切换据点的查看视图、展开或收起导航，由 `aiAssert` 判读界面。未配置模型会显示跳过原因，缺少登录态时只跳过登录后用例。Midscene 报告路径由 reporter 打印，默认在 `.test-artifacts/web-test/midscene/report/`，直接打开 HTML 查看执行步骤和截图。启用缓存后查看回放中的缓存命中情况，视觉断言仍可能调用模型。带写操作的用例模板位于 `tests/midscene-ux.spec.mjs`，仅用于隔离沙箱。

遇到认证错误先从本目录运行 `model verify`，检查是否同时启用了两套配置或模型不可用，SIWC 授权过期时重登。缺少浏览器时检查 `BROWSER_CHANNEL` 或安装 Chromium。今日一览退回访客或 Beta 页时检查地址、游戏、权限和登录态。模型会收到用于判读的页面截图，登录后检查宜使用沙箱账号与示例数据。

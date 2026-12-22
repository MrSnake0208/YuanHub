# 发布公告与更新日志

每次前端发版都要有一份面向玩家的说明。它只有一处人工输入：仓库根目录的 `CHANGELOG.md`。
发布流程自动归档、填写 GitHub Release 正文、生成公告卡片和站内更新日志草稿。正式版卡片由 AstrBot 插件拉取后发送到 QQ 群。

## CHANGELOG.md 格式

```markdown
## [Unreleased]

### ✨ 新功能
- (心纸统计) 新增「离目标最近」排序。 @example-user

### 🚀 优化

### 🐛 Bug 修复
- 修复选中态对比度过低的问题。

### 📚 文档
```

- `## [Unreleased]` 必须是第一个版本区块，不带日期。分类用四个三级标题：`✨ 新功能`、`🚀 优化`、
  `🐛 Bug 修复`、`📚 文档`。空分类导出时会去掉；归档遇到未知分类或不合格式的条目时会报出行号。
- 条目格式 `- (模块名) 面向玩家的中文描述。 @GitHub用户名`：模块名可省略；`@用户名` 可省略，
  也可以一行写多个，但只放在行尾。
- 归档后的区块标题是 `## [X.Y.Z] - YYYY-MM-DD`，版本号与前端版本一致，不带 `frontend/v` 前缀，
  预发布版本写成 `0.6.1-beta.1`。

## 日常怎么记

1. 合并进 main 后，随手往 `[Unreleased]` 对应分类补一条，写玩家看得懂的那一句话，
   不写实现细节、内部编号和未上线的工作。
2. 发版前用 `git log` 视角看一遍有没有漏记：

   ```bash
   python3 -m scripts.changelog log
   python3 -m scripts.changelog log --limit 50
   ```

3. 只看最终会发给玩家的版本：

   ```bash
   python3 -m scripts.changelog extract Unreleased
   python3 -m scripts.changelog extract 0.6.1
   ```

4. 需要结构化数据（调试卡片、接口调用）时：

   ```bash
   python3 -m scripts.changelog json Unreleased
   ```

5. 手动归档单个版本（正常由 `./release.sh --prepare` 自动执行）：

   ```bash
   python3 -m scripts.changelog archive 0.6.1 --date "$RELEASE_DATE"
   ```

   `--date` 必须是合法的 `YYYY-MM-DD` 日期。同一版本重复归档时，新条目追加到已有区块，历史内容保留原样。
   待发布区为空时，仅已有条目的同版本区块可视为已归档。

## 公告卡片

`tools/release-card/` 用 Playwright 以 3 倍像素密度把 `template.html` 截成 1620px 宽的 PNG。
前端切换并通过健康检查后才生成卡片。发布任务优先使用运行器已安装的 Chrome 和 Noto CJK 字体，缺少时再安装 Chromium 或字体。公告步骤出错不会回滚上线版本。
卡片高度至少是宽度的 1.25 倍（宽 1620px 时最小高 2025px），内容较多时自然增高。
数据来自 `python3 -m scripts.changelog json`，所以卡片和归档永远用同一套解析规则。

```bash
node tools/release-card/render.mjs --dry-run          # 输出 .dev/release-card/sample.png
node tools/release-card/render.mjs \
  --changelog CHANGELOG.md --version 0.6.1 \
  --out .dev/release-card/card.png
```

- `--dry-run` 读 `[Unreleased]`，没有条目时用内置样例，适合调样式。
- 本机没装 Playwright 自带浏览器时，用 `RELEASE_CARD_CHANNEL=chrome` 走本机 Chrome。

## 发布时发生什么

`./release.sh --prepare`：

1. 确定前端版本后，先检查 tag 是否冲突，再把 `[Unreleased]` 归档为 `## [X.Y.Z] - 日期`。
   确认归档提交 `docs(changelog): 归档 frontend vX.Y.Z` 已到达 `origin/main` 后，才用该提交冻结候选。
2. 如果待发布区和目标版本区块都没有条目，先补日志再 prepare。确实不需要公告时，prepare 时加
   `--no-changelog`：跳过归档、GitHub Release 公告正文、卡片和站内草稿；部署及基础 Release 照常，没有卡片就不发 QQ 群。
3. `candidate.json` 的 `changelog` 字段记录公告开关 `announce`、归档结果、版本与条目数。publish 沿用冻结候选的开关。

推送失败时，归档提交保留在本地，本次不会冻结候选。先执行 `git fetch origin main` 核对远端：仅本地领先时可重试推送；
若已分叉，先把归档提交整合到最新 main 再推送。等本地与 `origin/main` 一致后，选择同一个前端版本重新 prepare。

`frontend-release.yml` 在 `phase == 'release'` 且健康检查、[网页缓存清除和核对](../frontend/docs/deployment.md#网页缓存与补清)都通过后创建或更新基础 GitHub Release，版本号含 `-` 时标记为预发布。清缓存失败会中止流程，补清工作流不补发公告。
公告步骤只在布尔输入 `announce` 为 `true`（默认）时执行：

1. 从冻结提交的 `CHANGELOG.md` 取该版本区块，写进 GitHub Release 正文（前面是网页版/客户端指引，
   原来的 productVersion、commit、deployedTo 保留在后面）。
2. 渲染公告卡片并用 `gh release upload --clobber` 上传为 `release-card-v<版本>.png`。
3. 调后端 `POST /v1/release/changelog-draft` 生成**草稿**，仍走原来的审核流程。

公告步骤均为 `continue-on-error`，失败不影响已经完成的部署。
该版本在 `CHANGELOG.md` 里没有条目时，整条公告链路跳过。

AstrBot 插件定期查询公开 Release，将正式版卡片发送到配置的 QQ 群。
标记为预发布或版本号含 `-` 的版本不发。插件首次启用时不补发旧版本；QQ 推送不需要 GitHub Actions Secrets。

安装插件后，将它加入 AstrBot 默认配置的「插件 → 可用插件」名单，否则插件指令不会响应。
管理员指令使用 AstrBot 配置的唤醒前缀。若前缀设为 `#`，可使用 `#yuanhub_release status`、
`#yuanhub_release test`、`#yuanhub_release send_latest`。

## 需要配置的东西

Secrets（`frontend-production` Environment）：

| 名称 | 用途 | 缺失时 |
| --- | --- | --- |
| `YUANHUB_CHANGELOG_DRAFT_TOKEN` | 站内草稿接口的写入令牌 | 跳过站内草稿 |

Variables（仓库级，沿用现有配置）：

| 名称 | 用途 |
| --- | --- |
| `YUANHUB_FRONTEND_URL` | 部署校验、GitHub Release 正文的网页入口与 `deployedTo` |
| `YUANHUB_BACKEND_URL` | 站内草稿接口的 HTTPS 地址；请求不跟随重定向 |
| `YUANHUB_FRONTEND_DEPLOY_DIR` / `YUANHUB_FRONTEND_API_BASE` | 部署目录与 API 地址，发布校验已在使用 |

服务器环境变量（后端进程，单独授权后配置）：

| 名称 | 说明 |
| --- | --- |
| `YUANHUB_CHANGELOG_DRAFT_TOKEN` | 与上面 Secret 同值；未配置该变量时接口一律 404 |

`YUANHUB_CHANGELOG_DRAFT_TOKEN` 是独立的写入令牌，不复用只读的 `YUANHUB_RELEASE_METADATA_TOKEN`。
接口先校验令牌：未配置返回 404，令牌不符返回 403。新草稿返回 HTTP 200 和 `data.status: created`，
同版本已有条目（任何状态）返回 HTTP 200 和 `data.status: exists`，不改动原条目。发布流程只认这两种成功响应。
请求体最多 384 KiB、100 条、单条描述 500 字，拒绝未知字段（包括贡献者用户名字段）。
版本号与发布脚本语法一致，入库统一为 `v<版本>`；标题不能为空，日期不得晚于北京时间当天。

## 公测与预发布

版本号带 `-`（例如 `0.6.1-beta.1`）时：

- Release 会被标记为预发布；
- 公告卡片显示测试版警示条与「测试版」标签；
- 站内草稿的版本号保留完整后缀，方便区分。

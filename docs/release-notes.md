# 发布公告与更新日志

每次前端发版都要有一份面向玩家的说明。它只有一处人工输入：仓库根目录的 `CHANGELOG.md`。
归档、GitHub Release 正文、公告卡片、Discord 推送和站内更新日志草稿都由发布流程自动完成。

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

- 顶部固定 `## [Unreleased]`，分类只用四个三级标题：`✨ 新功能`、`🚀 优化`、`🐛 Bug 修复`、`📚 文档`。
  空分类可以留空，导出时会自动去掉。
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
   python3 -m scripts.changelog archive 0.6.1 --date 2026-12-11
   ```

   同一版本重复归档会合并进已有区块，不会生成第二个区块。

## 公告卡片

`tools/release-card/` 用 Playwright 把 `template.html` 截成 1080px 宽的 PNG。
数据来自 `python3 -m scripts.changelog json`，所以卡片和归档永远用同一套解析规则。

```bash
node tools/release-card/render.mjs --dry-run          # 输出 .dev/release-card/sample.png
node tools/release-card/render.mjs \
  --changelog CHANGELOG.md --version 0.6.1 \
  --site-url https://example.com --out .dev/release-card/card.png
```

- `--dry-run` 读 `[Unreleased]`，没有条目时用内置样例，适合调样式。
- 本机没装 Playwright 自带浏览器时，用 `RELEASE_CARD_CHANNEL=chrome` 走本机 Chrome。
- Discord 推送：`YUANHUB_DISCORD_RELEASE_WEBHOOK` 支持逗号分隔多个地址；未配置时直接跳过。

## 发布时发生什么

`./release.sh --prepare`：

1. 算出前端版本后，把 `[Unreleased]` 归档成 `## [X.Y.Z] - 日期`，提交 `docs(changelog): 归档 frontend vX.Y.Z`
   并推到 main，然后用新的 HEAD 作为冻结 SHA，后续流程不变。
2. `[Unreleased]` 为空且没有该版本区块时 prepare 直接失败，提示先整理日志。
   确实不需要公告时加 `--no-changelog`：跳过整条公告链路（归档、出图、Discord、站内草稿）。
3. `candidate.json` 的 `changelog` 字段记录本次是否归档、版本与条目数。

`frontend-release.yml` 在 `phase == 'release'` 且健康检查通过之后：

1. 从冻结提交的 `CHANGELOG.md` 取该版本区块，写进 GitHub Release 正文（前面是网页版/客户端指引，
   原来的 productVersion、commit、deployedTo 保留在后面）。版本号含 `-` 时标记为预发布。
2. 渲染公告卡片并用 `gh release upload --clobber` 上传为附件。
3. 推送到 Discord。
4. 调后端 `POST /v1/release/changelog-draft` 生成**草稿**，仍走原来的审核流程。

以上每一步都是 `continue-on-error`，失败只打 `::warning::`，不影响已经完成的部署。
该版本在 `CHANGELOG.md` 里没有区块时整条链路跳过。

## 需要配置的东西

Secrets（`frontend-production` Environment）：

| 名称 | 用途 | 缺失时 |
| --- | --- | --- |
| `YUANHUB_DISCORD_RELEASE_WEBHOOK` | 公告推送地址，可逗号分隔多个 | 跳过 Discord 推送 |
| `YUANHUB_CHANGELOG_DRAFT_TOKEN` | 站内草稿接口的写入令牌 | 跳过站内草稿 |

Variables（仓库级，沿用现有配置）：

| 名称 | 用途 |
| --- | --- |
| `YUANHUB_FRONTEND_URL` | 公告里的站点地址与 Release 正文的 deployedTo |
| `YUANHUB_BACKEND_URL` | 站内草稿接口的后端公网地址 |
| `YUANHUB_FRONTEND_DEPLOY_DIR` / `YUANHUB_FRONTEND_API_BASE` | 部署目录与 API 地址，发布校验已在使用 |

服务器环境变量（后端进程，单独授权后配置）：

| 名称 | 说明 |
| --- | --- |
| `YUANHUB_CHANGELOG_DRAFT_TOKEN` | 与上面 Secret 同值；未配置该变量时接口一律 404 |

`YUANHUB_CHANGELOG_DRAFT_TOKEN` 是独立的写入令牌，不复用只读的 `YUANHUB_RELEASE_METADATA_TOKEN`。
接口行为：令牌未配置返回 404，令牌不符返回 403，同版本已有条目（任何状态）返回 `status: exists`
且不改动内容。请求体最长 100 条、单条描述 500 字，不接受贡献者用户名字段。

## 公测与预发布

版本号带 `-`（例如 `0.6.1-beta.1`）时：

- Release 会被标记为预发布；
- 公告卡片显示测试版警示条与「测试版」标签；
- 站内草稿的版本号保留完整后缀，方便区分。

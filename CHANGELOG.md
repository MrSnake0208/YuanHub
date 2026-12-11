# 更新日志

面向玩家的更新说明。每次发版前把本次变化整理进 `[Unreleased]`，发布流程会自动归档、
写入 GitHub Release、生成公告卡片并推送站内更新日志草稿。

- 顶部固定 `## [Unreleased]`，下面只使用四个分类标题：`### ✨ 新功能`、`### 🚀 优化`、
  `### 🐛 Bug 修复`、`### 📚 文档`。空分类可以留空，导出时会被忽略。
- 条目格式：`- (模块名) 面向玩家的中文描述。 @GitHub用户名`。模块名可省略，
  `@用户名` 可省略也可写多个，只保留在行尾。
- 已发布区块标题为 `## [X.Y.Z] - YYYY-MM-DD`，版本号就是前端版本（不带 `frontend/v` 前缀，
  可带预发布后缀）。
- 本地命令：`python3 -m scripts.changelog log`、`extract <版本|Unreleased>`、
  `json <版本|Unreleased>`、`archive <版本> [--date YYYY-MM-DD]`。

## [Unreleased]

### ✨ 新功能

### 🚀 优化

### 🐛 Bug 修复
- (招募档案) 修复保存出货后无法将密探加入名册的问题。 @MrSnake0208

### 📚 文档

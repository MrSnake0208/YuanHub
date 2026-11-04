







## 配置与授权状态

| 配置 | 变化 | 保留的约束 |
| --- | --- | --- |








## 五阶段顺序与失败恢复









```bash
# 首先创建 review Ruleset；必须读取返回的规则 ID 并核对，才能继续。
gh api --method POST repos/MrSnake0208/YuanHub/rulesets \
  -H 'X-GitHub-Api-Version: 2026-03-10' \
  --input docs/release-settings/main-review-ruleset.json
# 核对 active review Ruleset 后才能移除旧的 PR/CI 强制条件。
gh api --method PUT repos/MrSnake0208/YuanHub/branches/main/protection \
  --input docs/release-settings/main-protection.json
```

以下均**未授权、未执行**，只供后续逐项审阅；Environment 策略须先按第 4 步核对，不可整段直接执行：

```bash
gh api --method POST repos/MrSnake0208/YuanHub/rulesets \
  --input docs/release-settings/immutable-tags-ruleset.json
# 仅在第 5 步另经授权且新通道发布/回滚均验证后考虑停用。

  --input docs/release-settings/legacy-backend-actions.json
# 对 frontend-production、backend-production、production 分别执行，并逐次读取验证。
gh api --method PUT repos/MrSnake0208/YuanHub/environments/frontend-production \
  --input docs/release-settings/production-environment.json
gh api --method POST repos/MrSnake0208/YuanHub/environments/frontend-production/deployment-branch-policies \
  --input docs/release-settings/main-deployment-policy.json
```



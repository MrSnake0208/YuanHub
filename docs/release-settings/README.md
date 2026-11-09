







## 配置与授权状态

| 配置 | 变化 | 保留的约束 |
| --- | --- | --- |














| 环节 | 版本 / 证据 |
| --- | --- |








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



```bash
gh api --method POST repos/MrSnake0208/YuanHub/rulesets \
  --input docs/release-settings/immutable-tags-ruleset.json
# 仅在第 5 步另经授权且新通道发布/回滚均验证后考虑停用。

  --input docs/release-settings/legacy-backend-actions.json
# 本次仅对 frontend-production、backend-production 执行并逐次回读；production 未改。
gh api --method PUT repos/MrSnake0208/YuanHub/environments/frontend-production \
  --input docs/release-settings/production-environment.json
gh api --method POST repos/MrSnake0208/YuanHub/environments/frontend-production/deployment-branch-policies \
  --input docs/release-settings/main-deployment-policy.json
```



## 2026-11-09 发布提速改动（本地实现，未运行验证或发布）





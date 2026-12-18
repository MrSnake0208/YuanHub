# 历史删除记录漏扣抽数修复

适用于逐条删除出货记录后，批次总抽数仍包含已删记录的情况。先确认服务端删除操作会扣减已知跨度，再对目标账号预演。

排查所有账号是否存在同类记录，使用[全服只读扫描](recruitment-deleted-counts-scan.md)。扫描无需后端发布，也没有写入入口；本页的单账号修复包不能直接用于全服扣数。

删除记录扣除该条已知 `pull_span`，不修改其他记录、当前垫抽或基准；撤销只加回实际扣过的抽数。未知跨度不推测。例：60 抽批次删除 20 抽和 37 抽记录，剩余 3 抽保留，不能据此把整个池清零。

补扣不处理导入文件原有的批次余量。不得通过重复应用消除其他差额。

## 1. 核对账号并预演

在仅管理员可读的独立目录中准备经审核的 `backend/scripts/migrations/20261015-recruitment-deleted-counts.run.js` 及 `source.json`。后者仅用于定位目标账号。抽数、删除记录和档案版本以当前数据库为准。通过受保护的环境变量 `HUB_MONGO_URI` 指定业务库，妥善保管含个人记录的文件。

```sh
YUANHUB_REPAIR_ACTION=dry-run mongosh "$HUB_MONGO_URI" --quiet --file 20261015-recruitment-deleted-counts.run.js
```

默认只读预演，核对 `database`、`archiveRevision`、`knownTotalBefore`、`knownTotalAfter`、`deduction` 和逐批次 `corrections`。`no_changes` 表示没有可安全补扣的记录。不得改用旧重复池修复入口。

## 2. 按预演版本应用

将 `123` 替换为预演返回的 `archiveRevision`，并暂停目标账号的并行编辑。版本变化会导致拒绝，须重新预演并核对。

```sh
YUANHUB_REPAIR_REVISION=123 YUANHUB_REPAIR_ACTION=apply mongosh "$HUB_MONGO_URI" --quiet --file 20261015-recruitment-deleted-counts.run.js
```

修复仅扣除仍有效批次中、具有正删除版本且未标记已扣数的已删除记录的已知跨度。导入的版本零 tombstone、已删整批和已扣过的记录不参与。若扣后为负或不足以覆盖有效记录跨度，整次拒绝，不猜测。重复用同一版本执行返回 `already_applied`，不再扣数。

所有操作按实际 `userId + accountId` 隔离，在现有账号 fence / CAS 事务内同时写入批次、内部已扣标记、递增档案版本和原始 BSON 审计备份；不硬删记录，不修改备注、顺序、当前垫抽或其他账号。任一步失败整体回滚。要求 MongoDB 支持事务，与应用生产要求相同。

## 3. 刷新验收或回滚

让用户刷新招募页并导出新备份，核对预演后的抽数。再删除一条已知 N 抽记录并保存，应减少 N 抽；未删除记录和垫抽保持原值。真实页面和生产数据由管理员、用户验收。

需要回滚时，`YUANHUB_REPAIR_REVISION` 仍填写应用时使用的原预演版本：

```sh
YUANHUB_REPAIR_REVISION=123 YUANHUB_REPAIR_ACTION=rollback mongosh "$HUB_MONGO_URI" --quiet --file 20261015-recruitment-deleted-counts.run.js
```

回滚恢复修复前的原始历史和标记，并单调递增档案版本。修复后如已有新操作，会拒绝回滚以免覆盖用户数据；不得强改版本绕过。已回滚的同一计划不能重放，需重新预演。

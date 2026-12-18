# Kotlin 后端开发规则

## 开发与验证

- Git、服务管理、授权与验证范围见[根开发规则](../AGENTS.md)，测试任务和 CI 选择规则见[测试说明](../docs/development/testing.md)。在 `backend/` 执行 Gradle 任务，从仓库根目录使用 `./dev.sh` 管理服务。
- 定向检查可用 `./gradlew criticalTest --tests '<相关类>'`。默认 `test` 排除 integration、architecture、api-schema、realistic 和 stress 标签。格式检查使用 `./gradlew ktlintCheck`。

## 数据、交互与用户修改保护

- Mongo/Redis 集成验证复用本机服务，只能使用 TestMongo 分配并注册的随机测试库与 TestRedis 的进程专属键命名空间，不依赖 Docker。不得访问 MaaBackend/HubBackend 或生产数据，不绕过夹具，不 flush Redis。
- 上述数据禁用范围针对自动测试。本地开发与调试可按根规则使用 MaaBackend/HubBackend 和 Redis DB 0 的开发数据；写入须在任务授权范围内，破坏性操作另行确认。
- 影响界面和交互时遵守[前端开发规则](../frontend/AGENTS.md)，浏览器授权范围以根规则为准。

## Inventory domain standards

For inventory, rewards, imports, exports and snapshots, follow these documents:

- `docs/standards/inventory/backend-design.md`
- `../frontend/docs/exchange-specs/inventory-v2.md`

Machine-readable protocol schema:

- `../frontend/docs/exchange-specs/schemas/inventory-exchange-v2.schema.json`

The V2 specification defines exchange behavior. The schema covers structural validation.

### Inventory invariants

- Current inventory state and historical reward records are different facts; do not derive ordinary current-stock reads by replaying the full reward history.
- `reward_delta` is an increment event; `stock_snapshot` is an absolute observation. Do not interchange their semantics.
- `record_id` is the idempotency key for exchanged records; repeated imports of the same record must not apply stock changes twice.
- Cross-platform object identity uses the stable `(entity_type, id)` pair. Display names are not database or protocol identity keys.
- Apply snapshot baseline rules before updating stock. Delayed rewards may remain in history without changing the balance.

发布、回退和版本管理见[操作手册](../docs/monorepo-operations.md)。

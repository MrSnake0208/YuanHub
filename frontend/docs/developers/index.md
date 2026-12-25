# 将 YuanHub 数据接入你的应用

为你的小程序、网站、App 或桌面软件接入 YuanHub 游戏数据。开发者负责选择能力、集成 API 和管理应用内连接；应用用户拥有数据并知情、自愿授权；YuanHub 校验 Token、Scope 和账号边界。

**开发者的测试 Token 只能访问绑定的测试账号。正式应用中，每位用户都需要分别连接，不能用开发者的一个 Token 读取所有用户的数据。**

## 从这里开始

1. 阅读[第三方应用接入指南](./guide.md)，先区分公开与私有数据并选择最小 Scope。
2. 接入个人数据时，用自己拥有的测试账号调通，再为应用用户实现独立连接与数据隔离；公共目录无需先创建 Token。
3. 接入密探时，参考[第三方应用密探数据接入指南](/developers/use-cases/operator-read)，查看服务端示例并复制完整需求给 Codex。
4. 在你的产品中引用[用户创建与撤销连接码说明](./guide.md#用户操作说明)，不要求用户提供站内登录密码或 JWT。

## 应用可以接入什么

| 应用场景 | 当前认证与能力 | 文档 |
|---|---|---|
| 使用公共游戏目录 | 无需授权；目录 ID 与名称不含个人养成或库存 | [公共目录](../exchange-specs/catalogs.md) |
| 读取用户密探养成 | 每位用户 Token + `operator:read`；当前档案 DTO，非完整 V5 备份 | [密探 API](./api-operator.md) |
| 读取用户背包库存 | 每位用户 Token + `inventory:read`；导出需独立 Scope | [库存 API](./api-inventory.md) |
| 接入活动日历 | OpenAPI 活动和订阅接口均需用户 Token + `calendar:read` | [日历 API](./api-calendar.md) |
| 读取用户每日养成待办 | 每位用户 Token；仅读取推荐 `operator:read` | [养成待办 API](./api-calendar.md#每日养成待办读取) |
| 招募档案读写与备份 | 绑定子账号的 Token，需 Beta 资格 | [招募 API](./api-recruitment.md) |
| 同步星石背包 | `star:sync:write` | [星石 API](./api-star.md) |
| 增量同步成就状态和进度 | `achievement:sync:write` | [成就同步](./api-achievement.md) |

第三方 Token 无法导出完整密探 V5 备份。不要向用户索取 JWT，详见[接入限制](./gaps.md)。

## 当前接入限制

采用用户手动创建、绑定一个游戏子账号并提供 OpenAPI Token 的方式，未实现 OAuth 或一键账号授权。每子账号最多 5 个 Token，长期有效至用户撤销；创建、修改 Scope 和 API 访问受 Token 所有者的 Beta 资格限制。

为 500 名玩家开发小程序时，每位玩家都需要独立授权并满足当前资格；第三方后端按应用用户隔离保存凭据与数据。应用删除凭据只代表本应用断开，真正撤销需用户在 YuanHub 个人中心“停止连接”。详见[上线约束](./guide.md#5-多用户隔离与上线约束)。

## 协议与技术参考

保留[API 参考](./api.md)、[协议支持矩阵](./protocols.md)、JSON Schema、有效示例与下载；选择协议前先确认接口实际支持的版本。

| 数据 | 推荐协议 | 能力边界 |
|---|---|---|
| 库存、心纸、奖励 | [库存 V2](../exchange-specs/inventory-v2.md) | JWT 与 Token 支持导入、导出；Token 仍需对应 Scope |
| 完整密探备份 | [密探 V5](../operator-growth-data-exchange-protocol-v5.md) | 站内 JWT 完整备份；Token 仅受限扫描写入，export 仍 V2 |
| 招募档案 | [招募备份 V1](./recruitment-v1.md) | JWT 和 Token 均支持导出、预览和提交 |

协议变化见[协议更新记录](./changelog.md)，面向玩家的说明见[站点更新日志](/changelog)。

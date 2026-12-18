# 统一子账号与令牌权限

一个子账号对应一个游戏账号，库存、密探、特别关注和其他个人档案共享同一账号 ID。客户端以 ID 识别账号，名称仅用于展示。

## 账号管理

| 方法 | 路径 | 请求体 | 说明 |
| ---- | ---- | ------ | ---- |
| POST   | `/v1/accounts`             | `{"name": "大号"}` | 创建（需登录） |
| GET    | `/v1/accounts`             | —                  | 列表（按创建时间升序） |
| PATCH  | `/v1/accounts/{accountId}` | `{"name": "改名"}` | 改名 |
| DELETE | `/v1/accounts/{accountId}` | —                  | **整账号级联删除** |

删除前明确提示受影响的档案和绑定令牌。账号切换后清空旧状态并丢弃迟到响应。字段、游戏切换限制和错误码见[站内接口契约](../../frontend/docs/api-contract.md)。

## 第三方接入

连接码绑定单个子账号。工具只能访问用户允许的权限范围，不得用调用参数改换身份。库存和密探权限可按需要组合。接入和撤销规则见[第三方应用接入指南](../../frontend/docs/developers/guide.md)。

## 活动订阅的账号生命周期

存在任意本期订阅历史（包括已取消且保留进度的记录）时，修改账号game返回409 `activity_calendar_game_locked`，需要使用另一游戏账号；同游戏改名不受影响。删除账号在既有事务中同时清理活跃/已取消订阅及个人关卡进度，失败整体回滚。前端账号删除确认同步说明订阅和进度也会清除；订阅页沿用当前账号，不向URL写入account_id。接口及验证见[活动日历说明](activity-calendar.md)。

## 首页建档摘要

`GET /v1/accounts/{accountId}/today-summary` 使用站内 JWT 和内测权限，并校验子账号属于当前用户。接口无查询参数，游戏来自子账号。成功时 `data` 包含 `account_id`、`operator_count` 和 `star_count`。密探按旧通用 `*`、`universal`、账号所属游戏的顺序覆盖同一 ID，统计化极大于零的条目。星石按当前背包实例计数。无记录计为 0，异常数据对应字段为 `null`。首页库存仍读取 `/v1/inventory/current?account_id=…&entity_type=item`。

旧版后端明确报告该路由不存在时，首页回退至原密探和星石当前状态接口。业务 404 与权限错误由首页显示为未知。

当前账号的 SSE `operator_current_changed` 和 `star_state_changed` 在对应写入提交后发送，携带 `account_id`。正式采集继续使用已有 `operator_scan_import` 和 `star_inventory_synced`，空密探全量采集有实际更新且没有可推送条目时使用 `operator_current_changed`。以上事件均应使该账号的首页建档摘要缓存失效。

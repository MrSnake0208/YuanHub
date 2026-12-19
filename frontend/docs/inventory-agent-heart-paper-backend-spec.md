# 密探特别关注与心纸编辑

特别关注按子账号保存，跨设备同步。关注或取消关注不改变库存。切换账号时清空旧列表，忽略先前账号的迟到响应。

库存页读取名单或确认点星后，派遣和据点情报的同步提示只高亮当前登录用户、当前子账号已确认关注的密探。归属不明时不高亮。离开库存、切换账号或停止事件流后清除高亮名单，提示本身不会额外请求关注数据。

- 查询使用 `GET /v1/inventory/agent-favorites?account_id=…`。
- 关注与取消分别使用 `PUT`、`DELETE` 请求 `/v1/inventory/agent-favorites/{agentId}?account_id=…`。重复操作不产生额外记录。
- 心纸数量通过库存 V2 的 `agent` 快照维护。只编辑指定密探时使用 `listed`，完整盘点使用 `full`。数量允许为零，不得更改图鉴字段。

字段、错误响应和发布顺序见[后端契约](../../backend/docs/inventory-agent-heart-paper-backend-spec.md)。快照合并规则见[库存 V2](exchange-specs/inventory-v2.md)。

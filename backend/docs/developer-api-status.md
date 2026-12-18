# 开发者接口维护

公开入口为 `/developers`。接入范围以[开发者 API](../../frontend/docs/developers/api.md)和[协议矩阵](../../frontend/docs/developers/protocols.md)为准。静态 OpenAPI 文件仅作参考，实际路由和授权检查以对应版本的控制器、权限定义及安全配置为准。

变更接口时同步核对请求、响应、账号归属、内测门禁和令牌权限。公开文档按[开发者中心维护说明](../../frontend/docs/developers/README.md)发布，管理接口不自动进入白名单。

`ApiResult` 使用 snake_case 的 status_code/message/data，null 字段可省略。库存/密探 export 返回原始文档，招募 export 包装在 data。公共文档可读不取消 API 的账号所有权或 Beta 限制；Token 创建与 Scope 变更仍要求用户资格。

招募备份结构见[后端 Schema](schema/recruitment-exchange-v1.schema.json)。通过 `frontend/scripts/sync-developer-schema.mjs` 同步公开副本，不手工编辑生成文件。后台成就管理权限见[成就目录管理](achievement-catalog-admin.md)。

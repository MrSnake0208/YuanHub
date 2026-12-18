# 星石本地识别传输

星石同步传输结构化背包数据。网页端在浏览器中识别截图，识别结果可通过预览和确认写入当前子账号。

当前使用 `/open-api/star/inventory-sync` 完整结构化同步；网页补传使用用户 JWT `/v1/star/inventory-sync/preview` 与 `/v1/star/inventory-sync`，复用同一服务及事务。详见 [同步契约](standards/star-inventory-sync-v1.md) 和 [前端 API 说明](../../frontend/docs/developers/api-star.md)。网页截图 OCR 保留。

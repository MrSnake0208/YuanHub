# 对外协议更新记录

## 待更新 · 第三方工具授权

普通连接按本人确认的上限生效，旧码不再按备注自动补权。修改权限与停止连接需要所见版本。新增单条纯上传、单次任务派发与空体结果提交。见 [API 参考](./api.md) 和 [密探及养成](./api-operator.md)。下方旧版本的预设自动扩充规则不再适用。


本页记录文件格式、兼容约定及开发者 API 的变化，区别于[普通用户更新日志](/changelog)。以下日期按协议记录整理，不表示线上发布时间。

## 未发布 · YuanAssist 密探读取

已有和新建的 YuanAssist 预设连接自动获得 `operator:read`，可读取绑定游戏账号的密探数据与养成状态，无需重新授权或更换连接码。

## 2026-12-07 · YuanAssist 预设权限自动扩充

已有和新建的 YuanAssist 预设连接会自动获得预设新增的权限，包括招募档案与星石背包的读写权限。连接列表会显示生效权限，无需重新授权或更换连接码。

## 2026-12-07 · 星石背包连接码

新增 `star:inventory:read` 和 `star:inventory:write`。连接码可以读取绑定账号的星石背包，逐颗新增、修改或删除星石。详见[星石 API](./api-star.md)。

## 2026-12-07 · 招募档案连接码

新增 `recruitment:read` 和 `recruitment:write`。连接码可以读取、修改、导入和导出绑定子账号的招募档案。JWT 接口与备份格式不变。详见[招募档案 API](./api-recruitment.md#openapi-token)。

## 2026-11-19 · MaaYuan 诊断只读授权

新增可按人授予的「MaaYuan 诊断只读」角色。开发者可在个人中心创建和撤销专用集成令牌，交给 AI 读取诊断问题、事件摘要与截图。见[只读接入步骤](./api.md#让-ai-只读诊断)。

## 2026-11-18 · 已发布成就目录

新增 `GET /open-api/achievements/catalog`，使用部署方提供的固定只读 Key，响应与站内目录接口一致。详见[成就目录 API](./api.md#已发布成就目录)。

## 2026-11-10 · MaaYuan 百宝箱私有诊断接收

新增 `POST /open-api/maayuan/diagnostics`，接收密探采集非成功摘要和最多三张 JPEG 裁剪图片。使用现有连接码，不新增 Scope，不提供匿名入口。按 `event_id` 幂等写入现有私有反馈；返回真实 HTTP 状态，受用户/子账号配额、图片硬预算和 14/90 天保留期约束。此项为代码实现记录，不表示生产已经部署。详见 [API 参考](./api.md)。

## 2026-11-02 · 星石 JSON 补传与旧截图传输退役

`star:sync:write`（30003）用于完整结构化背包同步；网页 JSON 补传使用 JWT 预览/确认并复用同一同步事务。旧 captures/scans 跨端图片及报告核对接口、页面、30001/30002 权限退役，历史数据本次不删除。网页手动截图 OCR 与原 JSON 备份保留。详见[星石 API](./api-star.md)。

## 2026-10-18 · 文档基线核对

统一开发者入口，补齐 `calendar:read`、`operator:daily-tasks:write`、`star:capture:write` 及对应 API。修正普通成功响应为 `status_code/message/data`，null 字段可省略。Work V1 已实现；不再沿用总索引里的 Draft 判断。

完整密探备份推荐 V5；Token export 仍为 V2。本次只整理说明与前端文档，不新增任何后端 API、Scope 或数据迁移。

## 2026-10-17 · 密探 V5

新增 `level_breakthrough_stage:0..9|null`、历史 `observed_inputs.level_breakthrough_stage` 和 `section_status.breakthrough`。沿用 V4 化极、账号映射与扫描限制。整十级无法从等级推断是否已突破；扫描未知不清除已确认当前值，也不倒填旧观测。

迁移建议：完整备份显式请求 V5。V2/V3/V4 继续接收，但旧版导出损失突破事实；不自动降级。详见[密探 V5](../operator-growth-data-exchange-protocol-v5.md)。

## 2026-10 · 密探 V4

新增独立 `huaji:{owned,stage,awakened}`；旧 V2/V3 的 `star_level` 不原地换义。旧普通 25..30 适配至 stage25，旧31只确认觉醒，不能反推出当前阶段。SP 与隐密由目录语义继续校验。

迁移建议：升级读取器后使用 V5 保留独立化极和等级突破；[V4](../operator-growth-data-exchange-protocol-v4.md)继续兼容。

## 2026-10-03 · 主观状态扩展

V3–V5 曾允许在主观备份中使用 `growth_state: discarded`。该值现已废弃，服务端仍接受旧备份，新导出使用现行养成状态。详见 [V3 协议](../operator-growth-data-exchange-protocol-v3.md#旧养成状态兼容)。

## 已有稳定格式

[库存 V2](../exchange-specs/inventory-v2.md)：区分 `reward_delta` 与 `stock_snapshot`，区分快照 `full/listed`，保留稳定 `record_id`。

[招募 V1](./recruitment-v1.md)：完整历史备份，JWT 与 Token 均支持预览/提交、版本控制及抽数风险确认；不覆盖删除目标独有记录。

[Work V1](../exchange-specs/work-v1.md)：原生语义协议、服务端创作与公开读取已实现。Adapter 持续按[兼容规则](../exchange-specs/work-adapters-v1.md)报告 exact/partial/unsupported，不因协议正式而承诺任意 Pipeline 可转换。

## 后续维护约定

新增字段、扩大或收窄枚举、行为和覆盖边界改变时，记录兼容影响及迁移建议；旧读取器的限制需要明确写出。新增或调整公开 API 同时更新 API 参考及支持矩阵。未确认日期或线上状态不编造发布记录。

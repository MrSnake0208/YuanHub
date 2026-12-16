# 账号公开分享契约

一个档案共用一个长期分享码。密探 BOX（`operator`）和星石背包（`star`）各自授权。持有任一链接的人都可用同一码请求另一视图，服务端逐次判断。扩大范围前必须提示旧链接持有者也能看到新增内容，玩家可先换码。撤销和换码无法收回已保存的图片或副本。

## 查看与公开字段

新链接为同源 `/operator/share#code=<code>` 或 `/star/share#code=<code>`。前端也接受小写 UUID v4 裸码、同源旧路径 `/<view>/share/<code>` 和旧 BOX 路径的 `?view=star`。构建时可额外指定一个旧站 HTTPS 来源，粘贴时严格匹配并只在本地解析分享码。入口在启动恢复前清除地址中的码，当前查看页只在内存中保留它。刷新或恢复后如果丢码，重新打开原链接。换域名后不能借此跨站传递登录身份。

| 接口 | 条件 |
| --- | --- |
| `POST /v1/operator/share/view`、`POST /v1/star/share/view` | 正文只接收 `{"code":"<code>"}`，不接收查询参数。只读，不走登录续期或自动重试 |
| `GET /v1/operator/share/view/{code}`、`GET /v1/star/share/view/{code}` | 旧链接兼容。与相同视图的 POST 共用 IP 限额、授权检查和响应投影 |

- 读取前及返回前检查实例模式、当前码和作废记录、有效所有者、档案及所属游戏、视图授权与最后关闭代次。本人和管理员使用公开链接时也只能看到该范围。成功的 `available_views` 只含当前可见视图。
- BOX 只列同游戏图鉴中持有的密探。展示练度、化极、养成状态、经图鉴校验的命盘、奇闻数值及佩戴星石。命盘使用通用配置名。佩戴星石只含槽位、规范名称和等级，优先读取同代装配，已保存空槽不回填旧值。关闭背包不影响 BOX 的合法佩戴信息。
- BOX 的 `display_panel` 只含最终 `attack` 与 `hp`，缺失为 null，0 是有效值。游客依次取手填、识别。仅会话仍有效的本站登录访客可按主人偏好使用完整计算结果。禁止客户端补算。不返回计算来源、原始面板、私人备注、账号身份或档案名。
- 背包返回 `game`、`available_views`、`has_state`、`updated_at`、`inventory` 和可空的 `bag`、`experience` 汇总。条目为种类、规范名称、品质、等级与合法突破阶段，保留重复实例。未保存时 `has_state=false`，已保存的空背包为 true。无法证明归属的状态不可读。不含实例 ID、计划与装配关系。
- 实例禁用返回 404 `feature_disabled`。无效码、撤销、缺少授权和待重新确认统一返回 404 `share_not_found`，不提示其他视图。切换封流或保护状态异常时停止公开读取。分享接口禁止缓存、来源转发和索引，代理须同时屏蔽旧路径及请求体日志。

## 本人管理

常规管理要求本站有效 JWT、内测资格和档案归属。下表路径均以 `/v1/accounts/share/v2` 为根并带 `?account_id=<档案>`。除 GET 外必须原样发送上次响应的 `version` 至单个 `If-Match` 头，保留引号。不要用裸修订号代替。409 后重读并由本人决定下一步，超时不重放。

| 动作 | 请求与效果 |
| --- | --- |
| GET 根路径 | `scopes` 是已保存范围，`available_views` 是当前可见范围。仅后者非空时返回 `share_code`。逐项 `states` 为 `off`、`visible`、`paused`、`confirmation_required` 或 `unknown`。另有 `closed_at`、`requires_revocation`、`custom_confirmed`、`revision`、`content_epoch`、`version` |
| PATCH 根路径 | `{"scope":"star","enabled":true,"acknowledged":true}`。新增 BOX 或背包须明确确认。关闭单项传两个 false。关闭 BOX 一并去掉 `operator_tags` |
| POST `/confirm-view` | `{"view":"star","closed_at":2}`。代次取自该视图的 `closed_at`。仅确认已保存但失效的这一项 |
| POST `/preview-content` 和 `/confirm-content` | 先无正文预览实际标签、可见成员、范围变化及 `preview`。确认后再发 `{"preview":"<原值>"}`。两次使用同一设置版本 |
| POST `/regenerate` 和 DELETE 根路径 | 前者换码并保留已有视图授权状态，后者全撤。旧码永久作废，均不扩大范围 |

`structured` 不返回自定义文字和分组。`full` 下标签还要求 BOX 可见、存在有效成员、本人确认了现行预览。只返回本次序号、标签名和可见成员，隐藏私人标签 ID、空分组、异常名称与不可见成员。改码、改变范围、收紧内容模式、组织版本或公开成员变化后，旧确认不再生效。直接 PATCH 开标签返回 409。

旧 `/v1/accounts/share` 及 `/v1/operator/share` 只返回可见子集。旧协议可单向关闭或撤销，密探 DELETE 只关 BOX，账号 DELETE 全撤。旧创建请求不能新增授权，旧换码需刷新使用新版。不可去掉版本头回退到旧写法。

## 账户安全与所属游戏

1. 即使没有内测资格，本人仍可在「账号与连接码 → 账号安全」重验本站密码并单选一个档案。独立入口 `POST /user/share-revocation/{verify,prepare,confirm,receipt}` 依次只接收 `password`、`selection`、`intent`、`request` 单字段 JSON。确认时 `intent=revoke_all`，`If-Match` 使用带引号的确认凭证。该流程不返回分享码和已选范围。
2. 验证最多 5 分钟，确认最多 2 分钟，均受会话期限限制。超时只核对本次回执，`completed` 表示已完成，`processing` 和 `unknown` 不再提交，只有 `not_submitted` 且凭证仍有效时允许本人明确重试。
3. 修改同一档案所属游戏前，先向 `POST /v1/accounts/{accountId}/game-check` 提交目标名称、游戏。已有业务记录、重名、未结批次或单档连接等阻断优先处理。有残余授权时，用 `revocation_version` 另行确认全撤，并再次预判。最终单独 `PATCH /v1/accounts/{accountId}/game`，携带新 `version` 和相同输入。游戏修改失败不会复活旧码。改名、切换查看档案或修改面板偏好无需撤销。

## 上线与回退

先按[实例配置手册](../deploy/instance-features.md)离线初始化、部署后端，再更新前端。原站有守卫时用 `share-handoff` 保留视图代次。旧站尚无守卫时，逐项核实连续开放记录并交给 `initialize`。保持原游戏、档案与范围的有效码可沿用，仅证据不足的视图保留码并等待本人确认。仅凭旧范围不可公开标签。旧版没有范围字段的有效码最多继承 BOX。已保存的空范围不授权。

单纯从 full 改为 structured 保留仍开放的结构化授权。关闭再开时，仅关闭过的视图需要重新确认。保留档案修订、作废码摘要、撤销回执及实例代次。禁止回退到无法执行这些限制的版本，禁止用旧数据库快照复活授权。切域前另行核实旧域名入口、代理和历史日志策略。

直接点击旧链接由旧域入口承接，单靠新网页的粘贴识别无法生效。成功切站后按六个月过渡期保留旧证书和入口。仅对已核实的 GET、HEAD 页面请求临时跳转到固定新站，拒绝额外参数、未知视图、非规范码及任意目标地址。

| 旧页面 | 跳转后的页面 |
| --- | --- |
| `/operator/share` 或 `/star/share`，码在片段 | 保持相同路径，跳转目标不加片段，由浏览器保留原片段 |
| `/operator/share/<code>` | `/operator/share#code=<code>` |
| `/star/share/<code>`、`/operator/share/<code>?view=star` | `/star/share#code=<code>` |

过渡跳转使用 302，配置 `Cache-Control: no-store` 和 `Referrer-Policy: no-referrer`。代理和 CDN 禁止记录含码路径、查询串及响应位置。不从请求 Host 或查询串拼出目标域，不传递登录凭据。工具 API 走受控反代，不套用网页跳转。过渡期结束停止旧页面跳转，仍有效的原码可在新站复制新链接。

手动验收可在 390、768 和 1440 像素下分别检查分享弹窗、链接清址与切换视图、切号清空、预览后修改标签、账号安全撤销和换游戏二次保存。隔离测试使用 [TestMongo 与 TestRedis](../../docs/development/testing.md)，不使用开发档案作测试数据。

# 年度回顾

年度回顾当前仅超级管理员可见，且不受日期窗口限制。开发和生产环境的 `YEAR_REVIEW` 开关均为关闭状态，仅持有 `SUPER_ADMIN` 的用户可预览。其他用户看不到今日入口，直接访问 `/year-review` 会回到今日页。

今日一览的固定入口按上海时间选择年份，1 月进入上一年，其他月份进入当年。页面地址为 `/year-review?year=2026`，省略年份时沿用入口规则。入口独立于首页模块偏好，不预取统计。保留 12 月 15 日至次年 1 月 31 日的窗口供正式开放时使用。正式开放需先调整后端授权，再开启前端开关。

## 读取接口

`GET /v1/year-review?account_id=…&year=2026` 仅供站内 JWT 调用，沿用游戏账号的访问限制。服务端先验证当前用户持有 `SUPER_ADMIN`，角色不符返回 HTTP 403。通过后才校验子账号归属与游戏。只接受已经开始的四位数年份。响应使用 `ApiResult`，禁止缓存。

`data` 中的 `year`、`timezone`、`from_date`、`through_date`、`generated_at` 和 `account.{id,name,game}` 描述统计范围。时区为 `Asia/Shanghai`，从 1 月 1 日到今天与该年 12 月 31 日中较早的一天，含两端。流水使用 `effectiveAt`，结束边界为截至日次日零点，不含此时刻。

各分区分别返回 `status`、`data`、`error_code`。成功时为 `ready`，读取失败时为 `unavailable`，数据为 null，错误码为分区名加 `_unavailable`。失败的分区不进海报，页面提示并提供重试。切换用户、子账号、游戏或年份会取消旧请求。先更新后端再更新前端，旧版翻页回顾使用的字段仍保留。

## 记录志

`records` 返回 `total`、`days`、`first_record_date`、`months`（1 至 12 月）、`modules[{key,n}]`、`busiest_day{date,n}`。按北京时间的站内接收日计数，同日跨模块只计一天，单日最多并列取最早一天。无记录时首次日期和最多日为 null。

- 库存按现存有效的奖励、盘点和主动使用或兑换流水计数，每个唯一 recordId 一次，按 receivedAt 归日。升级扣减、星石养成、重置和撤销流水不计。
- 招募的独立手动出货事件、手动抽数批次各按 createdAt 计一次，批内事件不另计。同步以未撤销的原始批次 committedAt 计一次。交换导入以 importedAt 归日，同一导入编号下的有效事件和批次合计一次。
- 密探按交换快照 receivedAt、v3 导入回执 importedAt、手动校正和未撤销升级回执 createdAt 计数。只取当前游戏，缺少游戏标识的旧升级回执不计。升级含等级、修为、化极和觉醒。派生校正和 v3 逐人校正不重复计数。

## 白金币与盘点

`baijinbi` 返回 `reward_acquired`、`recorded_spent`、`months_in[12]`、`months_out[12]` 和 `spent_parts[{key,value,tickets}]`。按 effectiveAt 归月，超出 JavaScript 安全整数范围时该分区不可用。

- 收进只累计现存 reward_delta 正数，使用修正后数量。盘点、茱萸兑换所得和未领取储备不计入。
- 密探养成（growth）计 consumption_delta 正数，兼容无交易编号或无回执的旧升级。明确已撤销的升级即使跨年撤销也不计。星石养成沿用旧消耗口径，归入其他使用（other）。重置和未知交易不计。
- 主动使用和兑换仅计操作编号、账号、命令、道具及渠道相符的 resource_delta 白金币负数的绝对值。直接使用归入 other。普通及月卡商店兑换归入 exchange，张数取同笔符传或天机符传的正数条目。

`inventory` 返回截至日及之前最近一次覆盖白金币的盘点 `snapshot_date`、`baijinbi` 和 `tickets`（余额除以 200 向下取整）。完整快照缺项为零，局部快照须列出白金币。没有盘点时 data 为 null，海报不显示余额。盘点可早于当年，不用收支差额推算。

## 卡池与出金

`pulls` 返回 `total`、`golds`、`four_stars`、`unknown_span_count`、`incomplete` 和 `pools[{id,name,start,end,type,pulls,unknown_span_count}]`。名称、时间、类型按招募目录投影，优先使用映射后的卡池。只列有抽数或出货记录的池。

- 非常驻池按开池日归年，须在年初与截至日之间。计入已知尾抽，排除上年开池的跨年池。
- 常驻池独立事件按 acquiredDate 归年，缺失时用 createdAt。批次及其出货按批次 createdAt 整体归年。常驻尾抽、全局基准不计。
- 独立绝密累计已知 pullSpan，批次按 totalPullCount 只加一次。机密只计获得次数。绝密间隔未知时仍列出出金，抽数标注「已记录」，不显示平均。
- `recruitment.gold_events` 与抽数使用同一组有效记录，逐次返回 event_id、agent_id、operator_id、name、date、pool_id，保留重复出金。按获得日期、sortOrder、eventId 升序排列，未填日期的排在最后并隐藏日期。`first_gold` 取首条，`top_gold` 取至少两次的最高频密探，并列取先出现者。保留 gold_count、按密探汇总的 golds 和 top_pool。

## 名册与分享

`operators` 按当前游戏的养成档案，经 OperatorHuajiRules 归一化后返回已拥有数 owned、觉醒数 awakened、五星以上数 five_plus（阶段 25）及各最多六个展示头像的 owned_ids、awakened_ids。当前名册不代表历史年末状态。翻页回顾继续使用 current_recorded_count、featured_ids 和 sort。原有 journey 为用户名下现存子账号最早建档日及至截至日的天数差，hearts 保留心纸奖励前三。

最后一页预览和导出同一张 1080 像素宽 PNG。海报按今年首次记录至截至日展示，包含首尾两天，不带账号信息、心纸或收支差额。有白金币收支或至少三次出金时使用 540 × 720 封面，下接记录志、白金币账页和卡池图鉴，缺页时连续编号。其余情况用交错人物档案或记录头条与觉醒头像，下接编年记事。仅有抽数时列出卡池，仅有名册时优先展示觉醒密探。

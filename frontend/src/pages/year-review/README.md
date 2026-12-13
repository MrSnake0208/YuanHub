# 年度回顾

年度回顾当前仅超级管理员可见，且不受日期窗口限制。开发和生产环境的 `YEAR_REVIEW` 开关均为关闭状态，仅持有 `SUPER_ADMIN` 的用户可预览。其他用户看不到今日入口，直接访问 `/year-review` 会回到今日页。

今日一览的固定入口按上海时间选择年份，1 月进入上一年，其他月份进入当年。页面地址为 `/year-review?year=2026`，省略年份时沿用入口规则。入口独立于首页模块偏好，不预取统计。保留 12 月 15 日至次年 1 月 31 日的窗口供正式开放时使用。正式开放需先调整后端授权，再开启前端开关。

## 读取接口

`GET /v1/year-review?account_id=…&year=2026` 仅供站内 JWT 调用，沿用游戏账号的访问限制。服务端先验证当前用户持有 `SUPER_ADMIN`，角色不符返回 HTTP 403。通过后才校验子账号归属与游戏。只接受已经开始的四位数年份。响应使用 `ApiResult`，禁止缓存。

`data` 中的 `year`、`timezone`、`from_date`、`through_date`、`generated_at` 和 `account.{id,name,game}` 描述统计范围。时区为 `Asia/Shanghai`，从 1 月 1 日到今天与该年 12 月 31 日中较早的一天，含两端。流水使用 `effectiveAt`，结束边界为截至日次日零点，不含此时刻。

其余五个字段各自包含 `status`、`data` 和 `error_code`。正常时为 `ready`，读取失败时为 `unavailable`、数据为 null、错误码为对应字段名加 `_unavailable`。页面跳过缺项并允许重试，海报标注不可用项。数字超出 JavaScript 安全整数范围时相应收支或心纸统计不可用。

| 字段 | data | 统计规则 |
| --- | --- | --- |
| journey | start_date, days | 唯一跨子账号的统计。取本用户名下现存子账号最早的有效建档日，天数为截至日与建档日之差。无日期或晚于截至日时 data 为 null。 |
| operators | current_recorded_count, featured_ids, sort | 当前游戏的养成档案按密探 ID 去重。逐项更新时间齐全时按时间降序、ID 升序取前 12 位，sort 为 recent。缺时间时按稀有度降序、图鉴 ID 升序，sort 为 catalog。 |
| baijinbi | reward_acquired, recorded_spent | 仅统计现存、已记录的奖励与支出。页面用收进减花出得到净额。 |
| hearts | 数组，元素含 operator_id, count | 正奖励按密探 ID 汇总，按数量降序、ID 升序取前三。 |
| recruitment | gold_count, golds, top_gold, top_pool | 当前游戏未删除、稀有度为 5 的记录按获得日期计入统计区间。未填时按卡池快照开始日计入，两者都缺失则跳过。gold_count 含重复出金。golds 按 agent_id 汇总，每项含 agent_id、operator_id、name、count，按次数降序，并列按最早记录的 sortOrder、eventId 升序。首项至少 2 次时返回 top_gold，否则为 null。top_pool 按 poolId 取出金次数最多的卡池，并列取最早记录所在池，含快照名称 name、出金次数 count 和按 golds 顺序去重的最多 4 个 agent_ids。只有一个卡池也返回，无记录时为 null。 |

## 收支与分享边界

白金币和心纸的收进复用 acquired-summary，按现存 `reward_delta` 正数统计，使用修正后数量。库存快照、兑换所得与未领取储备不计入。

白金币花出统计升级和星石养成的 `consumption_delta` 正数。没有交易编号的旧版升级、带 `upgrade_` 编号但查不到回执的升级都计入。按用户、账号和交易编号查到升级回执且 `undoneAt` 有值时排除该笔消费，跨年撤销也适用。星石养成按 `star_completion_` 编号识别，其他未知前缀的消费跳过。

站内主动使用、普通兑换和月卡商店兑换只计入 `resource_delta` 中白金币负数的绝对值。操作 ID、账号、命令、道具或渠道无法核实时跳过该笔。重置、撤销和其他修正不计入。同一笔流水只取首个白金币条目，没有该条目时跳过。读取失败或数值溢出时，白金币分区返回 `unavailable`。

切换用户、子账号、游戏或年份后重新读取。海报只展示第一次记录与同行天数、当前密探数和最多三个头像、收支、心纸前三、出金次数和可用的抽卡高光，另附年份、截至日、品牌和缺失提示。抽卡高光展示抽到最多的绝密和出金最多的卡池，卡池最多展示四个不同的密探头像。导出 PNG 宽 1080 像素，不带账号信息或全年绝密列表。

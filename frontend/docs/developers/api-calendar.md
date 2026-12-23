# 活动日历与每日养成待办 API

状态：所列 Token 能力正式支持。使用绑定账号，不接收 account_id 或 plan_id 来切换用户数据；成功响应为 `ApiResult`，私有快照使用 `Cache-Control: no-store`。

## 活动日历

| 方法与路径 | 认证 / Scope | 参数 | 成功 data |
|---|---|---|---|
| `GET /open-api/calendar/subscriptions` | Token / `calendar:read` | 可选 from、to、category、include_completed | `{account_id,generated_at,window:{from,to},items}` |
| `GET /open-api/calendar/events` | Token / `calendar:read` | 无 | `{account_id,game,generated_at,items}` |

subscriptions 默认从上海时区今天起至30天后，窗口最大180天；from/to 为 `YYYY-MM-DD`，`include_completed` 默认 false。category 使用服务端活动类别值，不用 UI 标签反推。没有匹配活动返回空 items，不返回404。events 返回绑定账号所属游戏的全部公开活动，包含未订阅项。

订阅 items 含 `event_id,title,category,game,start_date,end_date,start_time,end_time,time_zone,subscribed,completed`；events 的 items 是活动目录 DTO，并非同一拍平订阅结构。这里只读，不开放 Token 订阅或完成活动的写接口。

events 的关卡派生项使用 `source_type=LEVEL`、`source_ref=<levelKey>` 及 `id=level:<game>:<levelKey>`。相同 ID 也作为对应订阅的 `event_id`。

`FROM_DATE`、`TO_DATE` 使用 `YYYY-MM-DD` 格式。

```bash
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  --get --data-urlencode "from=$FROM_DATE" --data-urlencode "to=$TO_DATE" \
  --data-urlencode 'include_completed=false' "$BASE_URL/open-api/calendar/subscriptions"
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/calendar/events"
```

401 无效 Token；403 缺少 Scope；404 账号不存在；400/422 日期、类别或窗口不合法。

## 活动播报快照

`GET /open-api/calendar/broadcast` 供获授权的播报服务使用，携带单个 `Authorization: Bearer <CALENDAR_BROADCAST_KEY>`。不接收账号参数，玩家连接码、JWT 和成就目录 Key 均不能替代。每个 IP 每分钟最多 60 次。未启用返回 503，缺失或无效凭据返回 401。

成功响应使用 `Cache-Control: no-store`，`data` 含快照生成时间 `generated_at`、完整标志 `complete` 和双服活动数组 `items`。仅 HTTP 200、`status_code=200` 且 `complete=true` 的完整结果可以替换本地快照。活动按 `game` 和 `id` 区分。

- 启用项含 `enabled=true`、`title`、`category`、`source_type`、`start_date`、`time_zone` 以及可空的 `subtype`、`end_date`、`start_at`、`end_at`。时间戳为带时区的绝对时间，只有日期时不要虚构具体时刻。快照包含未来活动，客户端应等到实际开启再通知。
- 明确停用的手工项仅含 `game`、`id`、`enabled=false`。目录派生项可能缺席，不能将缺席当作取消。快照不含个人订阅、私人事项、账号或站务记录。

## 每日养成待办读取

`GET /open-api/operator/daily-tasks?date=YYYY-MM-DD`，需 Token，`operator:read` 或 `operator:daily-tasks:write` 任意其一。date 默认上海时区今天；只读取绑定账号的当前方案，缺少 active 时选择第一方案，没有可用方案仍返回 HTTP200、空 tasks、`source_status=no_schedule`。

成功 data 含 `account_id,plan_id,plan_name,date,version,needs_update,source_status,tasks,schedule_revision,planned_tasks`。null 字段可能省略。历练的 `tasks` 是正式待办，`planned_tasks` 是规划候选，仅 `source_status=ready` 时有内容。

`source_status=not_started` 表示清单尚未开始；`plan_paused` 表示日程日期已进入暂停区间。两种状态不返回候选，已有正式待办仍返回。完成接口不允许以版本 0 自动承接这两种日程。

tasks/planned_tasks 项含 `id,group_id,group_name,stage_level,count,completed_count,cost_per`。未知 group_name 允许为空，客户端以 group_id 兜底。

6-24 单独返回：`stage624` 是正式待办，`planned_stage624` 是候选。两者的形状均为 `{"count":8,"completed_count":0,"cost_per":10}`，没有对应项目时省略；候选只在 `source_status=ready` 时返回。两条历练列表仍只含历练。即使它们为空，也可能有 6-24；`needs_update` 同时反映历练和 6-24 的目标变化。

```bash
curl --fail-with-body -H "Authorization: Bearer $OPENAPI_TOKEN" \
  "$BASE_URL/open-api/operator/daily-tasks"
```

## 完成勾选

`PUT /open-api/operator/daily-tasks/{entryId}/completion`，需 Token 和 `operator:daily-tasks:write`。请求体必须恰好四个字段：

```json
{"date":"YYYY-MM-DD","expected_version":0,"expected_schedule_revision":0,"completed":true}
```

版本数字仅为结构示例；提交时用最近读取的 `version/schedule_revision`。历练用列表中的 ID，6-24 固定用 `stage624`。版本为 0 时，可用候选的 ID 在同一次请求中加入当日日程并勾选该项。版本必须为非负安全整数；额外字段不被接受。

```bash
curl --fail-with-body -X PUT -H "Authorization: Bearer $OPENAPI_TOKEN" \
  -H 'Content-Type: application/json' --data-binary @daily-completion.json \
  "$BASE_URL/open-api/operator/daily-tasks/REPLACE_WITH_TASK_ENTRY_ID/completion"
```

成功返回与读取相同的完整快照，应直接用于刷新界面。401 无效 Token；403 Scope；409 版本或规划变更，重新读取后由用户确认；422 字段、日期、任务或无可用方案。不要忽略409或拿旧快照循环覆盖。

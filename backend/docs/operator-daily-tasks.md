# 每日养成待办 API

需要 YuanHub JWT，用户身份只来自 `AuthenticationHelper.requireUserId()`。所有路由携带 `account_id` 与 `date=YYYY-MM-DD`，成功响应沿用 `ApiResult` 的 `data` 包装及全局 snake_case 序列化，`Cache-Control: no-store`。GET 校验账号归属及清单存在，缺失或无权限返回 404；没有待办记录返回版本 0，不创建数据。

| 方法 | 路径 | 请求 JSON |
| --- | --- | --- |
| GET | `/v1/operator/training-plans/{planId}/daily-tasks` | 无 |
| PUT | 同上 | `{"expected_version":0,"expected_schedule_revision":3}` |
| PUT | 上述路径加 `/reserve` | `{"expected_version":0,"items":[{"group_id":"ds","stage_level":12,"count":3}]}` |
| PUT | 上述路径加 `/{entryId}` | `{"expected_version":1,"completed":true}` 或 `{"expected_version":1,"completed_count":3}` |

写入仅允许北京时间 05:00 划分的当天及当前清单。请求严格校验字段与版本。记录进度时须在布尔值 `completed` 与整数 `completed_count` 中二选一，完成次数须在 `0..max(count, completed_count)` 内，上限按写入前的记录计算，越界返回 422。正文增加 `"source":"reserve"` 可指定补足列表，同一历练 `entryId` 可能同时出现在两个列表。省略 `source` 时操作日程待办，6-24 使用固定的 `entryId=stage624`。GET 返回已加入的待办和当前日程的候选。

`PUT /reserve` 整体替换补足目标，允许没有当天日程。每行仅接收 `group_id`、整数 `stage_level`、正整数 `count`，同组同层只能出现一次。允许的层数与日程来源一致，服务端生成行 ID，`cost_per` 固定为 20。空数组移除未完成的目标并保留已完成次数。服务端校验每类上限，首页负责根据储备和日历算出推荐。

OpenAPI 投影日程待办，不含储备补足；6-24 正式待办和候选分别为 `stage624` 与 `planned_stage624`。完成接口仍使用布尔值 `completed`。仅加入储备补足时，开放接口返回日程版本 0，首次勾选仍可承接当日日程。

响应 `data` 示例（日期、版本及任务均为演示）：

```json
{
  "account_id":"a", "plan_id":"p", "date":"2026-10-16", "version":1,
  "source":{
    "status":"ready", "revision":3,
    "items":[{"id":"ds-10","group_id":"ds","stage_level":10,"count":1,"cost_per":20,"completed_count":0}],
    "stage624":{"count":8,"completed_count":0,"cost_per":10}
  },
  "tasks":[{"id":"ds-10","group_id":"ds","stage_level":10,"count":1,"cost_per":20,"completed_count":1}],
  "stage624":{"count":8,"completed_count":2,"cost_per":10},
  "reserve_tasks":[{"id":"ds-12","group_id":"ds","stage_level":12,"count":2,"cost_per":20,"completed_count":0}],
  "schedule_adopted":true,
  "needs_update":false
}
```

`source.status`：`ready` 为可采用；`no_schedule` 未保存；`no_day` 无当日记录或早于当前阶段起点；`invalid` 超支停止推算、日程错误或非法刷取配置；`needs_recalculation` 待重算；`unsupported` schema/rules 不受支持；`daily_limit` 新安排与已完成次数合并后超过同类每日 6 次。支持 schema 1 / rules 13。

未开始的清单返回 `not_started`，设置了开始日期时同时返回 `source.start_date`；暂停生效日及以后返回 `plan_paused`。两者都不提供日程候选，拒绝新增待办、补足及 OpenAPI 首次自动承接。已保存的任务仍可读取和记录进度。

投影读取当日 `planned.spends`，忽略派遣和自定义支出。历练按 `kind=training` 提取并合并同类型/层数；风火、地水、阴阳 1–12 层，经验 1–8 档，每次 20 体力。

6-24 匹配 `id=stage624` 或 `kind=stage624`，跳过整数 `value: 0`，将各项正整数 `value` 相加。负数、小数、缺失、非数字或超出 32 位整数范围的次数或合计均使来源为 `invalid`。6-24 每次 10 体力，不计入历练分组、限次、每日历练要求或储备补足。响应中 `source.stage624` 是候选，顶层 `stage624` 是已加入的待办；两者各自在没有对应项目时省略。正式待办可仅有 6-24，历练数组仍为空。

`count` 为最近明确采用的计划次数，`completed_count` 为用户确认的完成次数。显式更新按历练 `group-level` ID 或固定 `stage624` ID 保留完成次数；删除或减少目标不抹去历史完成，删除的已完成行以 `count=0` 保留。取消完成清零，零目标且零完成行移除。剩余次数为 `max(0, count-completed_count)`，勾选完成全部剩余次数。按次数写入时，`completed_count` 直接设为提交的完成总次数。记录进度不影响库存、规划或自动执行。

日程导入校验来源修订和待办版本，相同任务内容的重试不重复写入或清零完成。首次零安排不能创建空待办，已采用日程时允许明确采用零安排以移除未完成的日程项。`schedule_adopted` 表示曾采用该日日程。`needs_update` 只比较当前来源和最近采用的日程目标。日程导入保留 `reserve_tasks`，储备更新只合并 `reserve_tasks`，两者共用待办版本。已加入的任务在日程来源不可采用时仍可勾选或取消。

每类至多 6 次，按两个列表的 `sum(max(count, completed_count))` 计算，覆盖更换层数后保留旧完成记录的情况。日程采用前也会检查合并后的合计。若日程变化使待采用方案超限，储备更新仍可减少该组已有次数以恢复容量。

错误沿用 operator 契约：未登录 401、账号/清单不可见 404、版本冲突/跨日/切换清单 409 `training_tasks_conflict`、字段或来源非法 422 `schema_validation_failed`。写入失败后客户端必须重新读取并让用户核对，不自动重试。

## 存储与并发

Hub 集合 `operator_daily_tasks`：`userId/accountId/planId/date/tasks/reserveTasks/scheduleAdopted/version/updatedAt`，另有可选的 `stage624: {count, completedCount, costPer}`。缺失的 `scheduleAdopted` 视为已采用，缺失的 `reserveTasks` 视为空列表，缺失的 `stage624` 视为没有该待办。确定性 `_id` 为四个范围字段分别做 UTF-8 URL-safe Base64 后用冒号连接，首次创建由 `_id` 唯一性保证；后续按全范围及 `version` 原子 CAS。实体另声明同范围唯一复合索引，正确性不依赖预先创建该索引。

变更使用 `hubTransactionTemplate`，先校验账号并调用已有账号写栅栏，与子账号删除串行；子账号删除在其事务中清理本集合。写入冲突或重复创建转换为 409。事务提交后通过现有账号 SSE 发布 `operator_training_tasks`，data 包含 `account_id/plan_id/date`；事件只提示重新读取，不携带任务内容。

按清单/日期保存记录，切换清单不复制任务，换日不顺延，也不自动新增记录。回滚前端不删除云端记录。部署后端在前、前端在后；不需要迁移旧规划、库存或用户偏好。

## 定向验证

```bash
./gradlew test --tests '*OperatorDailyTasksServiceTest' --tests '*OperatorDailyTasksControllerContractTest' --tests '*SubAccountServiceTest' --console=plain
./gradlew integrationTest --tests '*OperatorDailyTasksMongoTest' --console=plain
```

第二条按根目录规则在需要定向验证时执行，复用本机 Mongo 服务，仅使用 `TestMongo` 分配并注册的随机测试库，不依赖容器；覆盖首次创建竞争、CAS、所有者/子账号/清单/日期隔离、账号范围删除和事务回滚。自动测试不得访问共享开发库或生产数据；本地调试可在任务授权范围内使用开发数据。真实服务器事件同步与前端手机布局另由用户人工验收。

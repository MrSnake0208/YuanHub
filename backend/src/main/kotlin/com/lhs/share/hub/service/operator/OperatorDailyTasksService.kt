package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.operator.response.OperatorDailyTaskSource
import com.lhs.share.hub.controller.operator.response.OperatorDailyTasksResponse
import com.lhs.share.hub.repository.OperatorDailyTasksRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorDailyTasks
import com.lhs.share.hub.repository.entity.OperatorStage624Task
import com.lhs.share.hub.repository.entity.OperatorTrainingTask
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.recruitment.RecruitmentService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Clock
import java.time.LocalDate
import java.time.ZoneId

@Service
class OperatorDailyTasksService(
    private val planner: OperatorPlannerService,
    private val repository: OperatorDailyTasksRepository,
    private val accounts: SubAccountRepository,
    private val events: AccountEventService,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
    private val clock: Clock = Clock.systemUTC(),
) {
    fun get(user: String, account: String, plan: String, date: String): OperatorDailyTasksResponse {
        validateDate(date)
        val snapshot = planner.schedule(user, account, plan)
        val source = source(snapshot, date, findPlan(planner.workspace(user, account), plan))
        return response(account, plan, date, source, repository.find(user, account, plan, date))
    }

    fun adopt(user: String, account: String, plan: String, date: String, body: JsonNode): OperatorDailyTasksResponse {
        fields(body, setOf("expected_version", "expected_schedule_revision"))
        val expected = version(body, "expected_version")
        val scheduleRevision = version(body, "expected_schedule_revision")
        return write(user, account, plan, date) { trainingPlan ->
            val source = source(planner.schedule(user, account, plan), date, trainingPlan)
            if (source.revision != scheduleRevision) conflict("日程已变化，请读取最新方案后重试")
            if (source.status in inactivePlanSources) invalid("清单尚未开始或已暂停，无法加入待办")
            if (source.status != "ready") invalid("当前日程不可加入待办，请先在养成页更新日程")
            val current = repository.find(user, account, plan, date)
            val tasks = merge(source.items, current?.tasks.orEmpty())
            val stage624 = OperatorStage624Task(source.stage624?.count ?: 0, current?.stage624?.completedCount ?: 0)
                .takeIf { it.count > 0 || it.completedCount > 0 }
            if (exceedsDailyLimit(tasks + current?.reserveTasks.orEmpty())) {
                invalid("新方案加上已完成或储备补足次数超过同类历练每日 6 次")
            }
            // Retrying an identical import never resets or duplicates task history.
            if (current?.scheduleAdopted == true && current.tasks == tasks && current.stage624 == stage624) {
                return@write response(account, plan, date, source, current)
            }
            if ((current?.version ?: 0) != expected) conflict()
            if (current?.scheduleAdopted != true && tasks.isEmpty() && stage624 == null) invalid("今日没有可加入的刷取安排")
            val saved = repository.replace(user, account, plan, date, expected, tasks, clock.instant(), stage624) ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    fun replaceReserve(user: String, account: String, plan: String, date: String, body: JsonNode): OperatorDailyTasksResponse {
        fields(body, setOf("expected_version", "items"))
        val expected = version(body, "expected_version")
        val planned = reserveItems(body.path("items"))
        return write(user, account, plan, date) { trainingPlan ->
            val source = source(planner.schedule(user, account, plan), date, trainingPlan)
            if (source.status in inactivePlanSources) invalid("当前清单不可加入储备补足")
            val current = repository.find(user, account, plan, date)
            if ((current?.version ?: 0) != expected) conflict()
            val oldReserve = current?.reserveTasks.orEmpty()
            val reserve = merge(planned, oldReserve)
            if (reserve == oldReserve) return@write response(account, plan, date, source, current)
            val tasks = current?.tasks.orEmpty()
            if (exceedsDailyLimit(tasks + reserve)) invalid("日程和储备补足合计同类历练每日最多 6 次")
            val projected = merge(source.items, tasks)
            val oldTotals = groupTotals(projected + oldReserve)
            // A schedule change can exceed the cap before adoption. Allow reserve reductions to resolve it.
            if (source.status == "ready" && groupTotals(projected + reserve).any { (group, total) ->
                    total > DAILY_LIMIT && total > oldTotals.getOrDefault(group, 0)
                }
            ) {
                invalid("日程和储备补足合计同类历练每日最多 6 次")
            }
            val saved = repository.replaceReserve(user, account, plan, date, expected, reserve, clock.instant()) ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    private fun reserveItems(items: JsonNode): List<OperatorTrainingTask> {
        if (!items.isArray || items.size() > 44) invalid("历练项目列表不正确")
        val entries = items.map { item ->
            fields(item, setOf("group_id", "stage_level", "count"))
            val group = item.path("group_id").textValue() ?: invalid("历练分组不正确")
            val level = item.path("stage_level")
            val count = item.path("count")
            if (
                !level.isIntegralNumber || !level.canConvertToInt() || level.intValue() !in 1..maxStage(group) ||
                !count.isIntegralNumber || !count.canConvertToInt() || count.intValue() !in 1..DAILY_LIMIT
            ) {
                invalid("历练层数或次数不正确")
            }
            OperatorTrainingTask("$group-${level.intValue()}", group, level.intValue(), count.intValue())
        }
        if (entries.distinctBy { it.id }.size != entries.size) invalid("历练项目不可重复")
        return entries
    }

    fun complete(user: String, account: String, plan: String, date: String, entry: String, body: JsonNode): OperatorDailyTasksResponse {
        val count = body.path("completed_count")
        val sourceField = body.path("source")
        val reserve = !sourceField.isMissingNode
        val names = setOf("expected_version", if (count.isMissingNode) "completed" else "completed_count")
        fields(body, if (reserve) names + "source" else names)
        if (reserve && sourceField.textValue() != "reserve") invalid("source 不正确")
        val expected = version(body, "expected_version")
        val completed = body.path("completed")
        if (count.isMissingNode && !completed.isBoolean) invalid("completed 必须为布尔值")
        if (!count.isMissingNode && !count.isIntegralNumber) invalid("completed_count 必须为整数")
        fun progress(limit: Int): Int = when {
            count.isMissingNode -> if (completed.booleanValue()) limit else 0
            !count.canConvertToInt() || count.intValue() !in 0..limit -> invalid("completed_count 必须在 0 到 $limit 之间")
            else -> count.intValue()
        }
        return write(user, account, plan, date) { trainingPlan ->
            val source = source(planner.schedule(user, account, plan), date, trainingPlan)
            val current = repository.find(user, account, plan, date) ?: conflict("请先加入今日待办")
            if (current.version != expected) conflict()
            val previous = if (reserve) current.reserveTasks else current.tasks
            val isStage624 = !reserve && entry == OperatorStage624Task.ENTRY_ID
            val tasks = if (isStage624) previous else completeTraining(previous, entry, ::progress)
            val stage624 = if (isStage624) completeStage624(current.stage624, ::progress) else current.stage624
            if (tasks == previous && stage624 == current.stage624) return@write response(account, plan, date, source, current)
            val saved = if (reserve) {
                repository.replaceReserve(user, account, plan, date, expected, tasks, clock.instant())
            } else {
                repository.replace(user, account, plan, date, expected, tasks, clock.instant(), stage624)
            } ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    private fun completeTraining(previous: List<OperatorTrainingTask>, entry: String, progress: (Int) -> Int): List<OperatorTrainingTask> {
        val task = previous.find { it.id == entry } ?: invalid("历练待办不存在")
        val completed = progress(maxOf(task.count, task.completedCount))
        return previous.map { if (it.id == entry) it.copy(completedCount = completed) else it }
            .filter { it.count > 0 || it.completedCount > 0 }
    }

    private fun completeStage624(previous: OperatorStage624Task?, progress: (Int) -> Int): OperatorStage624Task? {
        val task = previous ?: invalid("6-24 待办不存在")
        return task.copy(completedCount = progress(maxOf(task.count, task.completedCount)))
            .takeIf { it.count > 0 || it.completedCount > 0 }
    }

    /**
     * OpenAPI 最小写入:在同一事务内按需承接今日待办并记录一次完成勾选。
     *
     * 复用日程投影、完成逻辑及待办 CAS;
     * expectedVersion == 0 表示当天尚未承接日程,此时先按规划承接再落库,否则只更新已有记录。
     */
    fun completeFromOpenApi(
        user: String,
        account: String,
        plan: String,
        date: String,
        entry: String,
        expectedVersion: Long,
        expectedScheduleRevision: Long,
        completed: Boolean,
    ): OperatorDailyTasksResponse {
        return write(user, account, plan, date) { trainingPlan ->
            val source = source(planner.schedule(user, account, plan), date, trainingPlan)
            val current = repository.find(user, account, plan, date)
            val adopting = expectedVersion == 0L
            if (adopting) {
                if (current?.scheduleAdopted == true) conflict()
                when (source.status) {
                    "ready" -> Unit
                    "needs_recalculation", "daily_limit" -> conflict("今日规划已变化，请刷新后核对")
                    "not_started", "plan_paused" -> invalid("清单尚未开始或已暂停，无法加入待办")
                    else -> invalid("今天没有可完成的刷取安排")
                }
                if (source.revision != expectedScheduleRevision) conflict("日程已变化，请刷新后重试")
            } else {
                if (current == null) conflict("请先加入今日待办")
                if (current.version != expectedVersion) conflict()
            }
            val previous = if (adopting) source.items else current?.tasks.orEmpty()
            val previousStage624 = if (adopting) source.stage624 else current?.stage624
            val isStage624 = entry == OperatorStage624Task.ENTRY_ID
            fun progress(limit: Int) = if (completed) limit else 0
            val tasks = if (isStage624) previous else completeTraining(previous, entry, ::progress)
            val stage624 = if (isStage624) completeStage624(previousStage624, ::progress) else previousStage624
            if (!adopting && tasks == previous && stage624 == previousStage624) {
                return@write response(account, plan, date, source, current)
            }
            if (adopting && exceedsDailyLimit(tasks + current?.reserveTasks.orEmpty())) {
                conflict("同类历练每日最多 6 次，请先调整规划")
            }
            val saved = repository.replace(
                user,
                account,
                plan,
                date,
                current?.version ?: 0L,
                tasks,
                clock.instant(),
                stage624,
            ) ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    private fun write(
        user: String,
        account: String,
        plan: String,
        date: String,
        action: (JsonNode?) -> OperatorDailyTasksResponse,
    ): OperatorDailyTasksResponse {
        validateDate(date)
        if (date != clock.instant().atZone(ZoneId.of("Asia/Shanghai")).minusHours(5).toLocalDate().toString()) {
            conflict("已跨过北京时间 05:00，请刷新今日待办")
        }
        try {
            return transaction.execute {
                val owner = accounts.findByUserIdAndAccountId(user, account)
                    ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "Account not found")
                if (!accounts.fenceRecruitmentWrite(user, account, owner.game)) conflict()
                val workspace = planner.workspace(user, account)
                if (workspace.path("active_plan_id").asText() != plan) conflict("当前清单已切换，请刷新后重试")
                action(findPlan(workspace, plan))
            }!!
        } catch (error: RuntimeException) {
            if (error is DuplicateKeyException || RecruitmentService.isWriteConflict(error)) conflict()
            throw error
        }
    }

    private fun publish(user: String, account: String, plan: String, date: String) =
        events.publishChange(user, account, "operator_training_tasks", mapOf("plan_id" to plan, "date" to date))

    private fun response(
        account: String,
        plan: String,
        date: String,
        source: OperatorDailyTaskSource,
        record: OperatorDailyTasks?,
    ): OperatorDailyTasksResponse {
        val tasks = record?.tasks.orEmpty()
        val reserve = record?.reserveTasks.orEmpty()
        val stage624 = record?.stage624
        val displayedSource = if (source.status == "ready" && exceedsDailyLimit(merge(source.items, tasks) + reserve)) {
            source.copy(status = "daily_limit")
        } else {
            source
        }
        val adopted = record?.scheduleAdopted == true
        val needsUpdate = adopted && source.status == "ready" &&
            (
                (stage624?.count ?: 0) != (source.stage624?.count ?: 0) ||
                    tasks.filter { it.count > 0 }.map { it.copy(completedCount = 0) }.sortedBy { it.id } != source.items
                )
        return OperatorDailyTasksResponse(
            account,
            plan,
            date,
            record?.version ?: 0,
            displayedSource,
            tasks,
            needsUpdate,
            reserve,
            adopted,
            stage624,
        )
    }

    private fun validateDate(date: String) {
        if (!date.matches(Regex("\\d{4}-\\d{2}-\\d{2}")) || runCatching { LocalDate.parse(date) }.isFailure) invalid("日期不正确")
    }

    private fun fields(body: JsonNode, names: Set<String>) {
        if (!body.isObject || body.fieldNames().asSequence().toSet() != names) invalid("请求字段不正确")
    }

    private fun version(body: JsonNode, field: String): Long {
        val value = body.path(field)
        if (!value.isIntegralNumber || !value.canConvertToLong() || value.longValue() !in 0L until 9007199254740991L) invalid("$field 不正确")
        return value.longValue()
    }

    private fun conflict(message: String = "待办已在其他设备更新，请读取最新状态后重试"): Nothing =
        throw OperatorApiException(HttpStatus.CONFLICT, "training_tasks_conflict", message)

    private fun invalid(message: String): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    companion object {
        private const val DAILY_LIMIT = 6
        private val inactivePlanSources = setOf("not_started", "plan_paused")

        private fun findPlan(workspace: JsonNode, id: String): JsonNode? = workspace.path("plans").find { it.path("id").asText() == id }

        private fun maxStage(group: String) = when (group) {
            "fh", "ds", "yy" -> 12
            "experience" -> 8
            else -> 0
        }

        private fun groupTotals(tasks: Collection<OperatorTrainingTask>) =
            tasks.groupBy { it.groupId }.mapValues { (_, group) -> group.sumOf { maxOf(it.count, it.completedCount) } }

        private fun exceedsDailyLimit(tasks: Collection<OperatorTrainingTask>) = groupTotals(tasks).values.any { it > DAILY_LIMIT }

        internal fun merge(planned: List<OperatorTrainingTask>, old: List<OperatorTrainingTask>): List<OperatorTrainingTask> {
            val byId = old.associateBy { it.id }
            val ids = planned.map { it.id }.toSet()
            return (
                planned.map { it.copy(completedCount = byId[it.id]?.completedCount ?: 0) } +
                    old.filter { it.id !in ids && it.completedCount > 0 }.map { it.copy(count = 0) }
                ).sortedBy { it.id }
        }

        internal fun source(snapshot: JsonNode, date: String, plan: JsonNode? = null): OperatorDailyTaskSource {
            val revision = snapshot.path("revision").asLong()
            fun empty(status: String) = OperatorDailyTaskSource(status, revision)
            if (plan != null) {
                when (planStatus(plan)) {
                    "scheduled" -> return OperatorDailyTaskSource("not_started", revision, startDate = plan.path("start_date").textValue())
                    "paused" -> if (date >= plan.path("paused_at").asText()) return empty("plan_paused")
                }
            }
            if (snapshot.path("schema_version").asInt() != 1 || snapshot.path("rules_version").asInt() != 13) return empty("unsupported")
            val schedule = snapshot.path("schedule")
            if (!schedule.isObject) return empty("no_schedule")
            val context = schedule.path("context")
            if (context.path("display_start_date").asText("") > date) return empty("no_day")
            val day = (schedule.path("history").toList() + schedule.path("result").path("timeline").toList())
                .find { it.path("date").asText() == date } ?: return empty("no_day")
            if (day.path("paused").asBoolean() || day.path("errors").size() > 0) return empty("invalid")
            val baseline = context.path("plan_baselines").path(date)
            if ((!baseline.isMissingNode && baseline != day.path("planned")) ||
                schedule.path("result").path("awaiting_recalculation").asBoolean()
            ) {
                return empty("needs_recalculation")
            }
            val spends = day.path("planned").path("spends")
            if (!spends.isArray) return empty("invalid")
            val items = mutableMapOf<String, OperatorTrainingTask>()
            var stage624Count = 0
            for (spend in spends) {
                val kind = spend.path("kind").asText()
                if (kind == OperatorStage624Task.ENTRY_ID || spend.path("id").asText() == OperatorStage624Task.ENTRY_ID) {
                    val value = spend.path("value")
                    if (!value.isIntegralNumber || !value.canConvertToInt()) return empty("invalid")
                    val count = value.intValue()
                    if (count == 0) continue
                    if (count !in 1..(Int.MAX_VALUE - stage624Count)) return empty("invalid")
                    stage624Count += count
                    continue
                }
                if (kind != "training") continue
                val count = spend.path("value").asDouble(-1.0)
                if (count == 0.0) continue
                val group = spend.path("group_id").asText()
                val level = spend.path("stage_level").asDouble(-1.0)
                if (
                    count % 1 != 0.0 || count !in 1.0..DAILY_LIMIT.toDouble() ||
                    level % 1 != 0.0 || level !in 1.0..maxStage(group).toDouble() || spend.path("cost_per").asDouble() != 20.0
                ) {
                    return empty("invalid")
                }
                val id = "$group-${level.toInt()}"
                items[id] = OperatorTrainingTask(id, group, level.toInt(), (items[id]?.count ?: 0) + count.toInt())
            }
            if (exceedsDailyLimit(items.values)) return empty("invalid")
            val stage624 = if (stage624Count > 0) OperatorStage624Task(stage624Count) else null
            return OperatorDailyTaskSource("ready", revision, items.values.sortedBy { it.id }, stage624)
        }
    }
}

package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.operator.response.OperatorDailyTaskSource
import com.lhs.share.hub.controller.operator.response.OperatorDailyTasksResponse
import com.lhs.share.hub.repository.OperatorDailyTasksRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorDailyTasks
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
        val source = source(planner.schedule(user, account, plan), date)
        return response(account, plan, date, source, repository.find(user, account, plan, date))
    }

    fun adopt(user: String, account: String, plan: String, date: String, body: JsonNode): OperatorDailyTasksResponse {
        fields(body, setOf("expected_version", "expected_schedule_revision"))
        val expected = version(body, "expected_version")
        val scheduleRevision = version(body, "expected_schedule_revision")
        return write(user, account, plan, date) {
            val source = source(planner.schedule(user, account, plan), date)
            if (source.revision != scheduleRevision) conflict("日程已变化，请读取最新方案后重试")
            if (source.status != "ready") invalid("当前日程不可加入待办，请先在养成页更新日程")
            val current = repository.find(user, account, plan, date)
            val tasks = merge(source.items, current?.tasks.orEmpty())
            if (exceedsDailyLimit(tasks + current?.reserveTasks.orEmpty())) {
                invalid("新方案加上已完成或储备补足次数超过同类历练每日 6 次")
            }
            // Retrying an identical import never resets or duplicates task history.
            if (current?.scheduleAdopted == true && current.tasks == tasks) return@write response(account, plan, date, source, current)
            if ((current?.version ?: 0) != expected) conflict()
            if (current?.scheduleAdopted != true && tasks.isEmpty()) invalid("今日没有可加入的历练")
            val saved = repository.replace(user, account, plan, date, expected, tasks, clock.instant()) ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    fun replaceReserve(user: String, account: String, plan: String, date: String, body: JsonNode): OperatorDailyTasksResponse {
        fields(body, setOf("expected_version", "items"))
        val expected = version(body, "expected_version")
        val planned = reserveItems(body.path("items"))
        return write(user, account, plan, date) {
            val source = source(planner.schedule(user, account, plan), date)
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
        return write(user, account, plan, date) {
            val source = source(planner.schedule(user, account, plan), date)
            val current = repository.find(user, account, plan, date) ?: conflict("请先加入今日待办")
            if (current.version != expected) conflict()
            val previous = if (reserve) current.reserveTasks else current.tasks
            val task = previous.find { it.id == entry } ?: invalid("历练待办不存在")
            val limit = maxOf(task.count, task.completedCount)
            val completedCount = when {
                count.isMissingNode -> if (completed.booleanValue()) limit else 0
                !count.canConvertToInt() || count.intValue() !in 0..limit -> invalid("completed_count 必须在 0 到 $limit 之间")
                else -> count.intValue()
            }
            val tasks = previous.map { if (it.id == entry) it.copy(completedCount = completedCount) else it }
                .filter { it.count > 0 || it.completedCount > 0 }
            if (tasks == previous) return@write response(account, plan, date, source, current)
            val saved = if (reserve) {
                repository.replaceReserve(user, account, plan, date, expected, tasks, clock.instant())
            } else {
                repository.replace(user, account, plan, date, expected, tasks, clock.instant())
            } ?: conflict()
            publish(user, account, plan, date)
            response(account, plan, date, source, saved)
        }
    }

    /**
     * OpenAPI 最小写入:在同一事务内按需承接今日待办并记录一次完成勾选。
     *
     * 复用 [write]/[source]/[merge]/repository CAS/publish/response,与 JWT 路径共享同一套算法;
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
        return write(user, account, plan, date) {
            val source = source(planner.schedule(user, account, plan), date)
            if (expectedVersion == 0L) {
                val current = repository.find(user, account, plan, date)
                if (current?.scheduleAdopted == true) conflict()
                when (source.status) {
                    "ready" -> Unit
                    "needs_recalculation", "daily_limit" -> conflict("今日规划已变化，请刷新后核对")
                    else -> invalid("今天没有可完成的历练")
                }
                if (source.revision != expectedScheduleRevision) conflict("日程已变化，请刷新后重试")
                val planned = merge(source.items, emptyList())
                if (planned.none { it.id == entry }) invalid("历练待办不存在")
                val tasks = planned.map {
                    if (it.id == entry) it.copy(completedCount = if (completed) maxOf(it.count, it.completedCount) else 0) else it
                }
                if (exceedsDailyLimit(tasks + current?.reserveTasks.orEmpty())) conflict("同类历练每日最多 6 次，请先调整规划")
                val saved = repository.replace(user, account, plan, date, current?.version ?: 0L, tasks, clock.instant()) ?: conflict()
                publish(user, account, plan, date)
                response(account, plan, date, source, saved)
            } else {
                val current = repository.find(user, account, plan, date) ?: conflict("请先加入今日待办")
                if (current.version != expectedVersion) conflict()
                val task = current.tasks.find { it.id == entry } ?: invalid("历练待办不存在")
                val completedCount = if (completed) maxOf(task.count, task.completedCount) else 0
                val tasks = current.tasks.map { if (it.id == entry) it.copy(completedCount = completedCount) else it }
                    .filter { it.count > 0 || it.completedCount > 0 }
                if (tasks == current.tasks) {
                    response(account, plan, date, source, current)
                } else {
                    val saved = repository.replace(user, account, plan, date, expectedVersion, tasks, clock.instant()) ?: conflict()
                    publish(user, account, plan, date)
                    response(account, plan, date, source, saved)
                }
            }
        }
    }

    private fun write(
        user: String,
        account: String,
        plan: String,
        date: String,
        action: () -> OperatorDailyTasksResponse,
    ): OperatorDailyTasksResponse {
        validateDate(date)
        if (date != clock.instant().atZone(ZoneId.of("Asia/Shanghai")).minusHours(5).toLocalDate().toString()) {
            conflict("已跨过北京时间 05:00，请刷新今日历练")
        }
        try {
            return transaction.execute {
                val owner = accounts.findByUserIdAndAccountId(user, account)
                    ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "Account not found")
                if (!accounts.fenceRecruitmentWrite(user, account, owner.game)) conflict()
                if (planner.workspace(user, account).path("active_plan_id").asText() != plan) conflict("当前清单已切换，请刷新后重试")
                action()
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
        val reserve = record?.reserveTasks.orEmpty()
        val displayedSource = if (source.status == "ready" && exceedsDailyLimit(merge(source.items, record?.tasks.orEmpty()) + reserve)) {
            source.copy(status = "daily_limit")
        } else {
            source
        }
        return OperatorDailyTasksResponse(
            account,
            plan,
            date,
            record?.version ?: 0,
            displayedSource,
            record?.tasks.orEmpty(),
            record?.scheduleAdopted == true && source.status == "ready" &&
                record.tasks.filter { it.count > 0 }.map { it.copy(completedCount = 0) }.sortedBy { it.id } != source.items,
            reserve,
            record?.scheduleAdopted == true,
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

        private fun maxStage(group: String) = when (group) {
            "fh", "ds", "yy" -> 12
            "experience" -> 8
            else -> 0
        }

        private fun groupTotals(tasks: Collection<OperatorTrainingTask>) =
            tasks.groupBy { it.groupId }.mapValues { (_, group) -> group.sumOf { maxOf(it.count, it.completedCount) } }

        private fun exceedsDailyLimit(tasks: Collection<OperatorTrainingTask>) =
            groupTotals(tasks).values.any { it > DAILY_LIMIT }

        internal fun merge(planned: List<OperatorTrainingTask>, old: List<OperatorTrainingTask>): List<OperatorTrainingTask> {
            val byId = old.associateBy { it.id }
            val ids = planned.map { it.id }.toSet()
            return (
                planned.map { it.copy(completedCount = byId[it.id]?.completedCount ?: 0) } +
                    old.filter { it.id !in ids && it.completedCount > 0 }.map { it.copy(count = 0) }
                ).sortedBy { it.id }
        }

        internal fun source(snapshot: JsonNode, date: String): OperatorDailyTaskSource {
            val revision = snapshot.path("revision").asLong()
            fun empty(status: String) = OperatorDailyTaskSource(status, revision)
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
            for (spend in spends.filter { it.path("kind").asText() == "training" }) {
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
            return OperatorDailyTaskSource("ready", revision, items.values.sortedBy { it.id })
        }
    }
}

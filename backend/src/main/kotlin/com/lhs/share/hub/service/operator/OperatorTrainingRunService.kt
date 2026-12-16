package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.repository.OperatorReserveWorkspaceRepository
import com.lhs.share.hub.repository.TrainingRunReceiptRepository
import com.lhs.share.hub.repository.entity.OperatorReserveWorkspace
import com.lhs.share.hub.repository.entity.OperatorTrainingRun
import com.lhs.share.hub.repository.entity.TrainingRunBatch
import com.lhs.share.hub.repository.entity.TrainingRunEntry
import com.lhs.share.hub.repository.entity.TrainingRunReceipt
import com.lhs.share.hub.service.account.SubAccountService
import com.mongodb.MongoException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.UUID

@Service
class OperatorTrainingRunService(
    private val accounts: SubAccountService,
    private val workspaces: OperatorReserveWorkspaceRepository,
    private val receipts: TrainingRunReceiptRepository,
    private val mapper: ObjectMapper,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
) {
    fun get(user: String, account: String): OperatorTrainingRun? {
        accounts.requireAccount(user, account)
        return workspaces.findByUserIdAndAccountId(user, account)?.trainingRun
    }

    fun replace(user: String, account: String, body: JsonNode): OperatorTrainingRun {
        accounts.requireAccount(user, account)
        body.fieldsExactly("reserve_plan_id", "reserve_revision", "entries")
        val planId = body.text("reserve_plan_id")
        val revision = body.path("reserve_revision")
        if (!revision.isIntegralNumber || !revision.canConvertToLong() || revision.longValue() < 0) invalid("储备版本无效")
        val rows = body.path("entries")
        if (!rows.isArray || rows.size() !in 1..48) invalid("计划须包含 1–48 条历练")
        val entries = rows.map {
            it.fieldsExactly("group_id", "stage_level", "runs")
            val group = it.text("group_id")
            TrainingRunEntry(group, it.level(group), it.number("runs", 1..999))
        }
        if (entries.distinctBy { it.groupId to it.stageLevel }.size != entries.size) invalid("同一历练层数不能重复")
        return write {
            val workspace = workspaces.findByUserIdAndAccountId(user, account) ?: reserveChanged()
            if (workspace.revision != revision.longValue()) reserveChanged()
            val plan = mapper.readTree(workspace.payloadJson).path("plans").firstOrNull { it.path("id").textValue() == planId }
                ?: reserveChanged()
            if (workspace.trainingRun?.openBatch != null) batchInProgress()
            val now = now()
            save(
                workspace,
                OperatorTrainingRun(UUID.randomUUID().toString(), "active", planId, plan.path("name").textValue(), now, now, entries),
            )
        }
    }

    fun cancel(user: String, account: String): OperatorTrainingRun? {
        accounts.requireAccount(user, account)
        return write {
            val workspace = workspaces.findByUserIdAndAccountId(user, account)
            val run = workspace?.trainingRun ?: return@write null
            if (run.openBatch != null) batchInProgress()
            if (run.status == "cancelled") run else save(workspace, run.copy(status = "cancelled", updatedAt = now()))
        }
    }

    fun claim(user: String, account: String, body: JsonNode): TrainingRunBatch {
        body.fieldsExactly("run_id", "execution_id", "instance_id", "group_id", "stage_level", "runs")
        val runId = uuid(body.text("run_id"))
        val execution = uuid(body.text("execution_id"))
        val instance = body.text("instance_id")
        if (instance.codePointCount(0, instance.length) !in 1..64) invalid("instance_id 需要 1–64 个字符")
        val group = body.text("group_id")
        val level = body.level(group)
        val runs = body.number("runs", 1..6)
        return write {
            val workspace = workspaces.findByUserIdAndAccountId(user, account) ?: runChanged()
            val run = workspace.trainingRun ?: runChanged()
            if (run.runId != runId || run.status != "active") runChanged()
            val open = run.openBatch
            if (open != null) {
                if (open.executionId == execution && open.instanceId == instance && open.groupId == group &&
                    open.stageLevel == level && open.runs == runs
                ) {
                    return@write open
                }
                batchInProgress()
            }
            if (receipts.existsById(execution)) runChanged()
            val entry = run.entries.firstOrNull { it.groupId == group && it.stageLevel == level }
            if (entry == null || runs > entry.plannedRuns - entry.completedRuns) invalid("该层剩余次数不足")
            val now = now()
            val batch = TrainingRunBatch(execution, instance, group, level, runs, "claimed", now)
            if (!accounts.fenceBatchClaim(user, account, workspace.gameSnapshot)) runChanged()
            save(workspace, run.copy(openBatch = batch, updatedAt = now))
            receipts.insert(TrainingRunReceipt(execution, user, account))
            batch
        }
    }

    fun result(user: String, account: String, execution: String, body: JsonNode): OperatorTrainingRun {
        body.fieldsExactly("status", "actual_runs")
        val status = body.text("status")
        val range = when (status) {
            "completed" -> 1..6
            "not_started", "uncertain" -> 0..0
            else -> invalid("回执状态无效")
        }
        return finish(user, account, uuid(execution), status, body.number("actual_runs", range), manual = false)
    }

    fun resolve(user: String, account: String, execution: String, body: JsonNode): OperatorTrainingRun {
        accounts.requireAccount(user, account)
        body.fieldsExactly("actual_runs")
        val actual = body.number("actual_runs", 0..6)
        return finish(user, account, uuid(execution), if (actual == 0) "not_started" else "completed", actual, manual = true)
    }

    private fun finish(
        user: String,
        account: String,
        execution: String,
        status: String,
        actual: Int,
        manual: Boolean,
    ): OperatorTrainingRun = write {
        val workspace = workspaces.findByUserIdAndAccountId(user, account) ?: runChanged()
        val run = workspace.trainingRun ?: runChanged()
        val receipt = receipts.findByIdAndUserIdAndAccountId(execution, user, account) ?: runChanged()
        if (receipt.result != null) {
            if (receipt.result == status && receipt.actualRuns == actual) return@write run
            runChanged()
        }
        val batch = run.openBatch?.takeIf { it.executionId == execution } ?: runChanged()
        if (actual > batch.runs) invalid("实际完成次数不能超过领取次数")
        if (status == "uncertain") {
            if (batch.status == "uncertain") return@write run
            return@write save(workspace, run.copy(openBatch = batch.copy(status = "uncertain"), updatedAt = now()))
        }
        if (batch.status == "uncertain" && !manual) batchInProgress()
        val entries = run.entries.map {
            if (it.groupId == batch.groupId && it.stageLevel == batch.stageLevel) it.copy(completedRuns = it.completedRuns + actual) else it
        }
        val done = entries.all { it.plannedRuns == it.completedRuns }
        val updated =
            save(workspace, run.copy(status = if (done) "completed" else "active", entries = entries, updatedAt = now(), openBatch = null))
        receipts.save(receipt.copy(result = status, actualRuns = actual))
        updated
    }

    private fun save(workspace: OperatorReserveWorkspace, run: OperatorTrainingRun): OperatorTrainingRun {
        val query = Criteria.where("_id").`is`(workspace.id).and("userId").`is`(workspace.userId).and("accountId").`is`(workspace.accountId)
            .and("revision").`is`(workspace.revision).and("trainingRunVersion").`is`(workspace.trainingRunVersion)
        val update = Update().set("trainingRun", run).set("trainingRunVersion", (workspace.trainingRunVersion ?: 0) + 1)
        if (mongo.updateFirst(Query.query(query), update, OperatorReserveWorkspace::class.java).matchedCount != 1L) runChanged()
        return run
    }

    private fun <T> write(action: () -> T): T {
        // 竞争者提交后重读，区分幂等重放、已领取和已替换。
        repeat(4) {
            try {
                @Suppress("UNCHECKED_CAST")
                return transactions.execute { action() } as T
            } catch (e: RuntimeException) {
                val conflict = generateSequence<Throwable>(e) { it.cause }.filterIsInstance<MongoException>()
                    .any { it.code == 112 || it.hasErrorLabel("TransientTransactionError") }
                if (!conflict && e !is DuplicateKeyException) throw e
            }
        }
        runChanged()
    }

    private fun JsonNode.fieldsExactly(vararg fields: String) {
        if (!isObject || fieldNames().asSequence().toSet() != fields.toSet()) invalid("请求字段不正确")
    }

    private fun JsonNode.text(field: String): String = path(field).textValue() ?: invalid("$field 须为字符串")

    private fun JsonNode.number(field: String, range: IntRange): Int {
        val node = path(field)
        if (!node.isIntegralNumber || !node.canConvertToInt() || node.intValue() !in range) invalid("$field 超出允许的整数范围")
        return node.intValue()
    }

    private fun JsonNode.level(group: String) = number(
        "stage_level",
        when (group) {
            "experience" -> 1..8
            "fh", "ds", "yy" -> 1..12
            else -> invalid("不支持的历练类型")
        },
    )

    private fun uuid(value: String): String = runCatching { UUID.fromString(value).toString() }.getOrNull()
        ?.takeIf { it.equals(value, ignoreCase = true) } ?: invalid("批次和计划 ID 须为 UUID")

    private fun now() = Instant.now().truncatedTo(ChronoUnit.MILLIS)

    private fun invalid(message: String): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    private fun runChanged(): Nothing = throw OperatorApiException(HttpStatus.CONFLICT, "run_changed", "刷取计划或批次已变化，请重新读取")

    private fun batchInProgress(): Nothing = throw OperatorApiException(HttpStatus.CONFLICT, "batch_in_progress", "请先确认当前批次的刷取结果")

    private fun reserveChanged(): Nothing = throw OperatorApiException(HttpStatus.CONFLICT, "reserve_changed", "储备方案已变化，请重新读取")
}

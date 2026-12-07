package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ArrayNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.repository.OperatorAnnotationRepository
import com.lhs.share.hub.repository.OperatorDailyTasksRepository
import com.lhs.share.hub.repository.OperatorPlannerImportRepository
import com.lhs.share.hub.repository.OperatorStaminaScheduleRepository
import com.lhs.share.hub.repository.OperatorTrainingWorkspaceRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorPlannerImport
import com.lhs.share.hub.service.account.AccountEventService
import com.mongodb.MongoException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DataAccessException
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.time.LocalDate
import java.util.UUID

@Service
class OperatorPlannerService(
    private val accounts: SubAccountRepository,
    private val workspaces: OperatorTrainingWorkspaceRepository,
    private val schedules: OperatorStaminaScheduleRepository,
    private val imports: OperatorPlannerImportRepository,
    private val annotations: OperatorAnnotationRepository,
    private val subjective: OperatorSubjectiveService,
    private val validator: OperatorPlannerValidator,
    private val mapper: ObjectMapper,
    private val events: AccountEventService,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
    private val dailyTasks: OperatorDailyTasksRepository,
) {
    fun workspace(userId: String, accountId: String): ObjectNode {
        requireAccount(userId, accountId)
        return readWorkspace(userId, accountId)
    }

    fun putWorkspace(userId: String, accountId: String, request: ObjectNode): ObjectNode {
        requireAccount(userId, accountId)
        val content = validator.workspace(request.deepCopy())
        val expected = validator.revision(request)
        val result = conflictBoundary(WORKSPACE_CONFLICT) {
            if (content.path("plans").any { planStatus(it) == "scheduled" }) {
                transactions.execute {
                    fencePlanWrite(userId, accountId)
                    validateWorkspaceLifecycle(userId, accountId, content)
                    writeWorkspace(userId, accountId, expected, content)
                }!!
            } else {
                validateWorkspaceLifecycle(userId, accountId, content)
                writeWorkspace(userId, accountId, expected, content)
            }
        }
        publish(userId, accountId, "operator_training_workspace", result.path("revision").asLong())
        return result
    }

    fun schedule(userId: String, accountId: String, planId: String): ObjectNode {
        requireAccount(userId, accountId)
        requirePlan(readWorkspace(userId, accountId), planId)
        return readSchedule(userId, accountId, planId)
    }

    fun putSchedule(userId: String, accountId: String, planId: String, request: ObjectNode): ObjectNode {
        val result = conflictBoundary(SCHEDULE_CONFLICT) {
            transactions.execute {
                fencePlanWrite(userId, accountId)
                val plan = requirePlan(readWorkspace(userId, accountId), planId)
                val content = validator.schedule(request.deepCopy())
                validateScheduleLifecycle(plan, content)
                writeSchedule(userId, accountId, planId, validator.revision(request), content)
            }!!
        }
        publish(userId, accountId, "operator_stamina_schedule", result.path("revision").asLong(), planId)
        return result
    }

    fun transitionPlan(userId: String, accountId: String, planId: String, request: ObjectNode): ObjectNode {
        validator.fields(request, setOf("action", "business_date", "expected_workspace_revision", "expected_schedule_revision", "snapshot"))
        val action = request.path("action").asText()
        val from = when (action) {
            "start" -> "scheduled"
            "pause" -> "active"
            "resume" -> "paused"
            else -> validator.invalid("Unknown plan action", "action")
        }
        val day = validator.lifecycleDate(request.path("business_date"), "business_date")
        val expectedWorkspace = validator.revision(request, "expected_workspace_revision")
        val expectedSchedule = validator.revision(request, "expected_schedule_revision")
        val draft = if (action == "pause") {
            if (request.has("snapshot")) validator.invalid("Pause uses the saved schedule", "snapshot")
            null
        } else {
            val snapshot = request.path("snapshot") as? ObjectNode ?: validator.invalid("Missing schedule snapshot", "snapshot")
            if (validator.revision(snapshot) != expectedSchedule) conflict(SCHEDULE_CONFLICT)
            validator.schedule(snapshot)
        }
        val result = conflictBoundary(WORKSPACE_CONFLICT) {
            transactions.execute {
                fencePlanWrite(userId, accountId)
                if (day != validator.businessDate()) conflict("planner_business_date_changed")
                val current = readWorkspace(userId, accountId)
                if (current.path("revision").asLong() != expectedWorkspace || current.path("active_plan_id").asText() != planId) {
                    conflict(WORKSPACE_CONFLICT)
                }
                val plan = requirePlan(current, planId)
                if (planStatus(plan) != from) conflict(WORKSPACE_CONFLICT)
                val previous = readSchedule(userId, accountId, planId)
                if (previous.path("revision").asLong() != expectedSchedule) conflict(SCHEDULE_CONFLICT)
                val fixed = previous.path("schedule").isObject
                if (fixed != (action != "start")) conflict(SCHEDULE_CONFLICT)
                if (draft == null) {
                    val record = dailyTasks.find(userId, accountId, planId, day.toString())
                    val keepToday = record != null && (
                        record.scheduleAdopted || record.reserveTasks.isNotEmpty() ||
                            record.tasks.any { it.completedCount > 0 } || (record.stage624?.completedCount ?: 0) > 0
                        )
                    val effective = if (keepToday) day.plusDays(1) else day
                    plan.put("status", "paused").put("paused_at", effective.toString())
                    truncateSchedule(previous, effective)
                } else {
                    if (draft.path("schedule").path("baseline_date").asText() != day.toString()) {
                        validator.invalid("The schedule must start calculating today", "schedule.baseline_date")
                    }
                    validateActiveResult(draft)
                    plan.remove(listOf("status", "start_date", "paused_at"))
                }
                val payload = draft ?: previous
                val resumeUntil = day.takeIf { action == "resume" }
                val savedSchedule = writeSchedule(
                    userId,
                    accountId,
                    planId,
                    expectedSchedule,
                    payload,
                    serverPause = draft == null,
                    resumeUntil = resumeUntil,
                )
                val savedWorkspace = writeWorkspace(userId, accountId, expectedWorkspace, workspaceContent(current))
                mapper.createObjectNode().set<ObjectNode>("workspace", savedWorkspace).set<ObjectNode>("snapshot", savedSchedule)
            }!!
        }
        publish(userId, accountId, "operator_training_workspace", result.path("workspace").path("revision").asLong())
        publish(userId, accountId, "operator_stamina_schedule", result.path("snapshot").path("revision").asLong(), planId)
        return result
    }

    private fun truncateSchedule(payload: ObjectNode, effective: LocalDate) {
        payload.remove(listOf("account_id", "plan_id", "revision", "updated_at"))
        val boundary = effective.toString()
        val schedule = payload.path("schedule") as ObjectNode
        val oldResult = schedule.path("result")
        val kept = mapper.createArrayNode().addAll(oldResult.path("timeline").filter { it.path("date").asText() < boundary })
        val result = mapper.createObjectNode().put("status", "paused").putNull("eta_days")
        result.set<ArrayNode>("timeline", kept)
        result.set<JsonNode>("remaining", kept.lastOrNull()?.path("end") ?: schedule.path("context").path("initial_state"))
        result.putArray("blocked")
        if (oldResult.path("awaiting_recalculation").asBoolean()) result.put("awaiting_recalculation", true)
        schedule.set<ObjectNode>("result", result)
        val history = schedule.path("history") as ArrayNode
        for (index in history.size() - 1 downTo 0) if (history[index].path("date").asText() >= boundary) history.remove(index)
        for (drafts in listOf(payload.path("manual_plans"), schedule.path("context").path("plan_baselines"))) {
            (drafts as? ObjectNode)?.let { it.remove(it.fieldNames().asSequence().filter { date -> date >= boundary }.toList()) }
        }
        val periods = (schedule.path("pause_periods") as? ArrayNode) ?: schedule.putArray("pause_periods")
        periods.addObject().put("from_date", boundary)
    }

    fun removeMember(userId: String, accountId: String, planId: String, operatorId: String, request: ObjectNode): ObjectNode {
        requireAccount(userId, accountId)
        validator.operator(operatorId)
        validator.fields(request, setOf("expected_revision", "graduate", "expected_annotation_revision"))
        val expected = validator.revision(request)
        if (!request.path("graduate").isBoolean) validator.invalid("graduate must be boolean", "graduate")
        val graduate = request.path("graduate").booleanValue()
        val annotationExpected = if (graduate) validator.revision(request, "expected_annotation_revision") else null
        val result = conflictBoundary(WORKSPACE_CONFLICT) {
            transactions.execute {
                val current = readWorkspace(userId, accountId)
                if (current.path("revision").asLong() != expected) conflict(WORKSPACE_CONFLICT)
                val plan = requirePlan(current, planId)
                val members = plan.path("operator_ids") as ArrayNode
                for (index in members.size() - 1 downTo 0) if (members[index].asText() == operatorId) members.remove(index)
                if (planId == "favorites") {
                    val excluded = plan.path("excluded_operator_ids") as ArrayNode
                    if (excluded.none { it.asText() == operatorId }) excluded.add(operatorId)
                }
                val saved = writeWorkspace(userId, accountId, expected, workspaceContent(current))
                val response = mapper.createObjectNode().set<ObjectNode>("workspace", saved)
                if (graduate) {
                    val annotation = annotations.findByUserIdAndAccountIdAndOperatorId(userId, accountId, operatorId)
                    if ((annotation?.revision ?: 0L) != annotationExpected) conflict("annotation_revision_conflict")
                    val patch = mapper.createObjectNode().put("growth_state", "graduated").put("expected_revision", annotationExpected!!)
                    response.set<JsonNode>("annotation", mapper.valueToTree(subjective.putAnnotation(userId, accountId, operatorId, patch)))
                }
                response
            }!!
        }
        publish(userId, accountId, "operator_training_workspace", result.path("workspace").path("revision").asLong())
        if (graduate) publish(userId, accountId, "operator_annotation", result.path("annotation").path("revision").asLong())
        return result
    }

    /** Client submits its explicitly selected workspace and schedules together. No implicit merge. */
    fun importLocal(userId: String, accountId: String, request: ObjectNode): ObjectNode {
        requireAccount(userId, accountId)
        validator.fields(request, setOf("migration_id", "workspace", "schedules"))
        val migrationId = request.path("migration_id").takeIf { it.isTextual }?.asText()
            ?.takeIf { it.length in 1..128 } ?: validator.invalid("migration_id must contain 1..128 characters", "migration_id")
        findReceipt(userId, accountId, migrationId, request)?.let { return it }
        val workspaceRequest = request.path("workspace") as? ObjectNode ?: validator.invalid("workspace is required", "workspace")
        val content = validator.workspace(workspaceRequest.deepCopy())
        val scheduleRequests = request.path("schedules") as? ObjectNode ?: validator.invalid("schedules must be a map", "schedules")
        val payloads = scheduleRequests.fields().asSequence().associate { (id, value) ->
            requirePlan(content, id)
            id to validator.schedule(value.deepCopy<JsonNode>() as? ObjectNode ?: validator.invalid("Invalid schedule", "schedules"))
        }
        val result = try {
            conflictBoundary(WORKSPACE_CONFLICT) {
                transactions.execute {
                    findReceipt(userId, accountId, migrationId, request)?.let { return@execute it }
                    validateWorkspaceLifecycle(userId, accountId, content)
                    val saved = writeWorkspace(userId, accountId, validator.revision(workspaceRequest), content)
                    val savedSchedules = mapper.createObjectNode()
                    payloads.forEach { (id, payload) ->
                        validateScheduleLifecycle(requirePlan(content, id), payload)
                        savedSchedules.set<JsonNode>(
                            "$id",
                            writeSchedule(userId, accountId, id, validator.revision(scheduleRequests.path(id)), payload),
                        )
                    }
                    val now = Instant.now()
                    val response = mapper.createObjectNode().put("migration_id", migrationId).put("imported_at", now.toString())
                    response.set<JsonNode>("workspace", saved)
                    response.set<JsonNode>("schedules", savedSchedules)
                    imports.insert(
                        OperatorPlannerImport(
                            "$userId:$accountId:$migrationId",
                            userId,
                            accountId,
                            migrationId,
                            request.toString(),
                            response.toString(),
                            now,
                        ),
                    )
                    response
                }!!
            }
        } catch (error: OperatorApiException) {
            if (error.status == HttpStatus.CONFLICT) findReceipt(userId, accountId, migrationId, request)?.let { return it }
            throw error
        }
        publish(userId, accountId, "operator_training_workspace", result.path("workspace").path("revision").asLong())
        return result
    }

    private fun findReceipt(userId: String, accountId: String, id: String, request: ObjectNode): ObjectNode? =
        imports.findByUserIdAndAccountIdAndMigrationId(userId, accountId, id)?.let {
            if (mapper.readTree(it.requestJson) != request) conflict("training_workspace_migration_conflict")
            mapper.readTree(it.responseJson) as ObjectNode
        }

    private fun requireRoutineClient(content: ObjectNode, previous: String?) {
        if ((validator.hasRoutinePeriods(content) || previous?.let { validator.hasRoutinePeriods(mapper.readTree(it)) } == true) &&
            content.path("client_features").none { it.asText() == "routine-periods-v1" }
        ) {
            conflict("routine_periods_client_outdated")
        }
    }

    private fun validateWorkspaceLifecycle(userId: String, accountId: String, content: ObjectNode) {
        val previous = readWorkspace(userId, accountId).path("plans").associateBy { it.path("id").asText() }
        val next = content.path("plans").associateBy { it.path("id").asText() }
        val capable = content.path("client_features").any { it.asText() == PLAN_LIFECYCLE_FEATURE }
        if (!capable && (previous.values + next.values).any { planStatus(it) != "active" }) {
            lifecycleClientOutdated()
        }
        for ((id, plan) in next) {
            val old = previous[id]
            val status = planStatus(plan)
            if (old != null && status == planStatus(old) && plan.get("start_date") == old.get("start_date") &&
                plan.get("paused_at") == old.get("paused_at")
            ) {
                continue
            }
            val schedule = readSchedule(userId, accountId, id).path("schedule")
            val pausedAt = schedule.path("pause_periods").lastOrNull()?.takeUnless { it.has("end_date") }?.get("from_date")
            if (old != null && planStatus(old) == "paused") {
                conflict("plan_lifecycle_transition_required")
            }
            if (pausedAt != null && old == null && capable && status != "scheduled") {
                (plan as ObjectNode).put("status", "paused").set<JsonNode>("paused_at", pausedAt)
                continue
            }
            if (status == "paused" || pausedAt != null || status == "scheduled" && schedule.isObject) {
                conflict("plan_lifecycle_transition_required")
            }
            if (plan.has("start_date") && plan.get("start_date") != old?.get("start_date") &&
                validator.lifecycleDate(plan.path("start_date"), "plans.start_date") <= validator.businessDate()
            ) {
                validator.invalid("The earliest start date is tomorrow", "plans.start_date")
            }
        }
    }

    private fun validateScheduleLifecycle(plan: JsonNode, content: ObjectNode) {
        val status = planStatus(plan)
        if (status != "active" && content.path("client_features").none { it.asText() == PLAN_LIFECYCLE_FEATURE }) {
            lifecycleClientOutdated()
        }
        if (status == "paused" || status == "scheduled" && !content.path("schedule").isNull) {
            conflict("plan_lifecycle_transition_required")
        }
        validateActiveResult(content)
    }

    private fun validateActiveResult(content: ObjectNode) {
        if (content.path("schedule").path("result").path("status").asText() == "paused") {
            validator.invalid("A paused result is created by the pause action", "result.status")
        }
    }

    private fun lifecycleClientOutdated(): Nothing =
        throw OperatorApiException(HttpStatus.CONFLICT, "plan_lifecycle_client_outdated", "当前页面不支持清单开始与暂停，请刷新页面后重试")

    private fun writeWorkspace(userId: String, accountId: String, expected: Long, content: ObjectNode): ObjectNode {
        val old = workspaces.findByUserIdAndAccountId(userId, accountId)
        val previous = old?.let { mapper.readTree(it.payloadJson) }
        // Older list editors preserve omitted account settings verbatim.
        for (field in listOf("stamina_sources", "routine_defaults")) {
            val value = previous?.get(field) ?: continue
            if (!content.has(field)) content.set<JsonNode>(field, value)
        }
        if (content.get("stamina_sources") != previous?.get("stamina_sources")) requireRoutineClient(content, old?.payloadJson)
        content.remove("client_features")
        val saved = workspaces.replace(userId, accountId, expected, content.toString(), Instant.now()) ?: conflict(WORKSPACE_CONFLICT)
        return response(saved.payloadJson, accountId, saved.revision, saved.updatedAt)
    }

    private fun writeSchedule(
        userId: String,
        accountId: String,
        planId: String,
        expected: Long,
        content: ObjectNode,
        serverPause: Boolean = false,
        resumeUntil: LocalDate? = null,
    ): ObjectNode {
        val old = schedules.findByUserIdAndAccountIdAndPlanId(userId, accountId, planId)
        if ((old?.revision ?: 0L) != expected) conflict(SCHEDULE_CONFLICT)
        if (!serverPause) requireRoutineClient(content, old?.payloadJson)
        val previous = old?.let { mapper.readTree(it.payloadJson) as ObjectNode }
        val usesCustomDispatch = validator.hasCustomDispatchSettings(content) || previous?.let(validator::hasCustomDispatchSettings) == true
        if (!serverPause && usesCustomDispatch && content.path("client_features").none { it.asText() == "dispatch-settings-v1" }) {
            throw OperatorApiException(HttpStatus.CONFLICT, "dispatch_settings_client_outdated", "当前页面不支持自定义派遣时长与飞云派驻，请更新页面后重新保存")
        }
        val usesCustomRules = validator.hasCustomDailySpends(content) ||
            previous?.let(validator::hasCustomDailySpends) == true
        if (!serverPause && usesCustomRules && content.path("client_features").none { it.asText() == "custom-daily-spends-v1" }) {
            throw OperatorApiException(HttpStatus.CONFLICT, "custom_daily_spends_client_outdated", "当前页面不支持持续每日安排，请更新页面后重新保存")
        }
        content.remove("client_features")
        val next = content.path("schedule") as? ObjectNode
        if (!serverPause && next != null) {
            next.remove("pause_periods")
            val periods = previous?.path("schedule")?.get("pause_periods")?.deepCopy<JsonNode>() as? ArrayNode
            if (periods != null) {
                if (resumeUntil != null) {
                    val open = periods.last() as ObjectNode
                    if (open.path("from_date").asText() < resumeUntil.toString()) {
                        open.put("end_date", resumeUntil.toString())
                    } else {
                        periods.remove(periods.size() - 1)
                    }
                }
                if (!periods.isEmpty) next.set<ArrayNode>("pause_periods", periods)
            }
        }
        if (previous?.path("preferences")?.has("source_periods") == true &&
            !content.path("preferences").has("source_periods")
        ) {
            conflict("stamina_sources_client_outdated")
        }
        validator.preserveHistory(previous, content)
        val saved = schedules.replace(userId, accountId, planId, expected, content.toString(), Instant.now()) ?: conflict(SCHEDULE_CONFLICT)
        return response(saved.payloadJson, accountId, saved.revision, saved.updatedAt).put("plan_id", planId)
    }

    private fun readWorkspace(userId: String, accountId: String): ObjectNode = workspaces.findByUserIdAndAccountId(userId, accountId)?.let {
        response(it.payloadJson, accountId, it.revision, it.updatedAt)
    } ?: validator.emptyWorkspace().put("account_id", accountId).put("revision", 0).putNull("updated_at")

    private fun readSchedule(userId: String, accountId: String, planId: String): ObjectNode =
        schedules.findByUserIdAndAccountIdAndPlanId(userId, accountId, planId)?.let {
            response(it.payloadJson, accountId, it.revision, it.updatedAt).put("plan_id", planId)
        } ?: validator.emptySchedule().put("account_id", accountId).put("plan_id", planId).put("revision", 0).putNull("updated_at")

    private fun response(payload: String, accountId: String, revision: Long, updated: Instant): ObjectNode = (
        mapper.readTree(
            payload,
        ) as ObjectNode
        ).put("account_id", accountId).put("revision", revision).put("updated_at", updated.toString())

    private fun workspaceContent(response: ObjectNode): ObjectNode = response.deepCopy().also {
        it.remove(listOf("account_id", "revision", "updated_at"))
    }

    private fun requirePlan(workspace: ObjectNode, planId: String): ObjectNode {
        validator.planId(planId)
        return workspace.path("plans").find { it.path("id").asText() == planId } as? ObjectNode
            ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "training_plan_not_found", "Training plan not found")
    }

    private fun requireAccount(userId: String, accountId: String) {
        if (accounts.findByUserIdAndAccountId(userId, accountId) == null) {
            throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "Account not found")
        }
    }

    // Share the daily-task lock: adoption cannot race the decision to keep today's schedule.
    private fun fencePlanWrite(userId: String, accountId: String) {
        val owner = accounts.findByUserIdAndAccountId(userId, accountId)
            ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "Account not found")
        if (!accounts.fenceRecruitmentWrite(userId, accountId, owner.game)) conflict(WORKSPACE_CONFLICT)
    }

    private fun publish(userId: String, accountId: String, event: String, revision: Long, planId: String? = null) {
        events.publish(
            userId,
            accountId,
            event,
            UUID.randomUUID().toString(),
            mapOf(
                "account_id" to accountId,
                "revision" to revision,
                "plan_id" to planId,
            ),
        )
    }

    private fun <T> conflictBoundary(code: String, action: () -> T): T = try {
        action()
    } catch (_: DuplicateKeyException) {
        conflict(code)
    } catch (error: DataAccessException) {
        if (generateSequence<Throwable>(error) { it.cause }.filterIsInstance<MongoException>().any {
                it.code == 112 ||
                    it.hasErrorLabel("TransientTransactionError")
            }
        ) {
            conflict(code)
        }
        throw error
    }

    private fun conflict(code: String): Nothing =
        throw OperatorApiException(HttpStatus.CONFLICT, code, "Planner data changed; reload before saving")

    companion object {
        const val WORKSPACE_CONFLICT = "training_workspace_revision_conflict"
        const val SCHEDULE_CONFLICT = "stamina_schedule_revision_conflict"
    }
}

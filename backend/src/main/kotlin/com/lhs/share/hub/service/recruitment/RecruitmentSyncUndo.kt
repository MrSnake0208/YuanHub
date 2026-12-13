package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.annotation.JsonProperty
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.controller.recruitment.request.RecruitmentRequestDecoder
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.RecruitmentSyncPairRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import org.springframework.http.HttpStatus
import java.time.Instant
import java.util.UUID

private data class SyncUndoInput(
    val protocol: String,
    val accountId: String,
    val game: String,
    val requestId: String,
    val syncBatchId: String,
    @param:JsonProperty(required = true) val expectedHubRevision: Long,
    val previewId: String? = null,
    val planHash: String? = null,
)

internal class RecruitmentSyncUndo(
    private val accounts: SubAccountRepository,
    private val store: RecruitmentRepository,
    private val sync: RecruitmentSyncPairRepository,
    private val mapper: ObjectMapper,
    private val events: AccountEventService,
    private val readHub: (SubAccount) -> RecruitmentExchangeDocument,
) {
    private val decoder = RecruitmentRequestDecoder(mapper)
    private val validation = RecruitmentExchangeValidation(mapper)
    private val history = RecruitmentSyncHistory(mapper, store)

    fun batches(user: String, accountId: String, limit: Int): JsonNode {
        val account = accounts.findByUserIdAndAccountId(user, accountId) ?: notFound()
        val uploads = sync.uploads(user, accountId, account.game, limit)
        val names = sync.connectionNames(user, accountId, uploads.mapTo(mutableSetOf()) { it.connectionId })
        val now = syncNow()
        val current by lazy { readHub(account) }
        return mapper.createObjectNode().apply {
            val items = putArray("items")
            for (batch in uploads) {
                val reason = try {
                    checkWindow(batch, now)
                    if (batch.beforeRevision == batch.afterRevision) "sync_no_changes" else {
                        if (batch.afterRevision != current.archiveRevision) conflict()
                        val full = sync.batch(user, accountId, batch.syncBatchId) ?: notFound()
                        prepare(full, current, batch.afterRevision, now)
                        null
                    }
                } catch (error: RecruitmentApiException) {
                    error.code
                }
                val status = when (reason) {
                    null -> "available"
                    "sync_already_undone" -> "undone"
                    "sync_undo_expired" -> "expired"
                    "sync_no_changes" -> "unchanged"
                    else -> "changed"
                }
                items.addObject().apply {
                    put("batch_id", batch.syncBatchId)
                    put("committed_at", batch.committedAt.toString())
                    put("connection_name", names[batch.connectionId].orEmpty().ifBlank { "连接 · " + batch.connectionId.takeLast(4) })
                    put("before", batch.before)
                    put("after", batch.after)
                    put("hub_revision", batch.afterRevision)
                    put("status", status)
                    put("reason_code", reason)
                    val grouped = batch.actionCounts == null && batch.changes.any { it.actions.isNotEmpty() }
                    put("grouped_actions", grouped)
                    val counts = putObject("actions")
                    for (action in listOf("append", "edit", "delete", "restore", "progress", "batch", "order")) {
                        val count = batch.actionCounts?.getOrDefault(action, 0) ?: legacyCount(batch, action)
                        counts.put(action, count)
                    }
                }
            }
        }
    }

    private fun legacyCount(batch: RecruitmentSyncBatch, action: String): Int = batch.changes.sumOf { change ->
        when {
            change.selection == "same" -> 0
            action == "progress" -> if (change.previousProgress != change.progress) 1 else 0
            action == "batch" && change.batchIds.isNotEmpty() -> 1
            action == "append" && change.actions.isEmpty() -> change.eventIds.size
            action == "order" && change.actions.isEmpty() && change.eventIds.isNotEmpty() -> 1
            action in change.actions -> 1
            else -> 0
        }
    }

    private fun checkWindow(batch: RecruitmentSyncBatch, now: Instant) {
        if (batch.undoBatchId != null) syncConflict("sync_already_undone", "该批次已撤销")
        if (!batch.undoExpiresAt.isAfter(now)) {
            throw RecruitmentApiException(HttpStatus.GONE, "sync_undo_expired", "已超过可撤销期限")
        }
    }

    private fun prepare(batch: RecruitmentSyncBatch, current: RecruitmentExchangeDocument, expected: Long, now: Instant):
        Pair<Pair<RecruitmentExchangeDocument, Set<String>>?, List<SyncGroup>> {
        if (batch.afterRevision != expected || current.archiveRevision != batch.afterRevision ||
            digest(current) != batch.afterDigest || current.archiveRevision >= Long.MAX_VALUE - 1
        ) conflict()
        val restored = batch.beforeJson?.let { history.reverse(batch, current, now) }
        val groups = if (restored != null) history.reverseGroups(batch, current, restored.first) else reverseGroups(batch, current)
        return restored to groups
    }

    fun execute(user: String, node: JsonNode, commit: Boolean): JsonNode {
        val input = decoder.read(node, SyncUndoInput::class.java)
        if (input.protocol != SYNC_PROTOCOL || !syncUuid.matches(input.requestId) || !syncUuid.matches(input.syncBatchId) ||
            !RECRUITMENT_EXCHANGE_ID.matches(input.accountId) || input.expectedHubRevision < 0 ||
            commit && (!syncUuid.matches(input.previewId.orEmpty()) || input.planHash.isNullOrBlank()) ||
            !commit && (input.previewId != null || input.planHash != null)
        ) throw recruitmentInvalid("撤销请求字段不正确")
        val account = accounts.findByUserIdAndAccountId(user, input.accountId) ?: notFound()
        if (account.game != input.game) notFound()
        val requestHash = digest(input)
        if (commit) {
            sync.batchRequest(user, input.accountId, input.requestId)?.let {
                if (it.originalBatchId != input.syncBatchId || it.requestHash != requestHash) requestConflict()
                return response(it)
            }
        }
        val batch = sync.batch(user, input.accountId, input.syncBatchId) ?: notFound()
        if (batch.game != account.game || batch.originalBatchId != null) notFound()
        val now = syncNow()
        checkWindow(batch, now)
        val current = readHub(account)
        val (restored, groups) = prepare(batch, current, input.expectedHubRevision, now)
        val planHash = digest(listOf(user, account.id, account.game, batch.syncBatchId, batch.afterDigest, batch.afterRevision, groups))
        val target = "undo:${batch.syncBatchId}"
        if (!commit) {
            sync.previewed(user, input.accountId, input.requestId)?.let {
                if (it.requestHash != requestHash || it.pairId != target) requestConflict()
                if (!it.expiresAt.isAfter(now)) previewExpired()
                return mapper.readTree(it.responseJson)
            }
            val slot = sync.previewSlot(user) ?: throw RecruitmentApiException(HttpStatus.TOO_MANY_REQUESTS, "sync_quota", "预览数量已达上限")
            val expires = minOf(now.plusSeconds(600), batch.undoExpiresAt)
            val previewId = UUID.randomUUID().toString()
            val response = mapper.createObjectNode().apply {
                put("protocol", SYNC_PROTOCOL)
                put("request_id", input.requestId)
                put("account_id", input.accountId)
                put("game", input.game)
                put("sync_batch_id", batch.syncBatchId)
                put("hub_revision", current.archiveRevision)
                put("preview_id", previewId)
                put("plan_hash", planHash)
                put("expires_at", expires.toString())
                put("undo_expires_at", batch.undoExpiresAt.toString())
                put("before", batch.after)
                put("after", batch.before)
                set<JsonNode>("groups", mapper.valueToTree(groups))
                put("can_commit", true)
            }
            val json = mapper.writeValueAsString(response)
            syncSize(json.toByteArray().size + 256)
            sync.insert(
                RecruitmentSyncPreview(previewId, user, input.accountId, target, input.requestId, requestHash, slot, "", json, expires),
            )
            return response
        }
        val preview = sync.preview(checkNotNull(input.previewId)) ?: previewExpired()
        if (preview.userId != user || preview.accountId != account.accountId || preview.pairId != target ||
            !preview.expiresAt.isAfter(now)
        ) previewExpired()
        if (preview.requestId == input.requestId || input.planHash != planHash ||
            mapper.readTree(preview.responseJson).path("plan_hash").asText() != planHash
        ) syncConflict("sync_plan_mismatch", "撤销确认与原预览不符")
        if (!accounts.fenceRecruitmentWrite(user, account.accountId, account.game)) conflict()
        if (restored != null) {
            val (result, deductions) = restored
            val id = UUID.randomUUID().toString()
            val reversedIds = groups.mapTo(mutableSetOf()) { it.groupId }
            val reverse = batch.copy(
                id = id, syncBatchId = id, requestId = input.requestId, requestHash = requestHash, planHash = planHash,
                originalBatchId = batch.syncBatchId, committedAt = now, beforeRevision = current.archiveRevision,
                afterRevision = result.archiveRevision, beforeDigest = batch.afterDigest, afterDigest = digest(result),
                before = batch.after, after = batch.before,
                changes = batch.changes.filter { it.groupId in reversedIds }.map {
                    it.copy(previousProgress = it.progress, progress = it.previousProgress, createdPool = false, selection = "undo")
                },
                beforeJson = history.beforeJson(current, result, batch.afterDeductions.orEmpty().toSet()),
                afterDeductions = deductions.sorted(),
            )
            history.persist(user, account.accountId, current, result, deductions, now)
            if (!sync.recordUndo(batch, reverse)) conflict()
            events.publishChange(user, account.accountId, "recruitment_changed", mapOf("archive_revision" to result.archiveRevision))
            return response(reverse)
        }
        val archive = store.archive(user, account.accountId) ?: conflict()
        val changes = batch.changes.associateBy { it.poolId }
        // A new pool remains the parent of its tombstones. It had no pre-upload progress.
        val next = archive.copy(
            archiveRevision = archive.archiveRevision + 1, updatedAt = now,
            pools = archive.pools.map { pool ->
                changes[pool.poolId]?.let { pool.copy(progress = it.previousProgress) } ?: pool
            },
        )
        val ids = batch.changes.flatMap { it.eventIds }.toSet()
        val rows = store.exchangeEvents(user, account.accountId, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1)
        val deleted = rows.filter { it.eventId in ids }.map {
            if (it.deletedAt != null || it.importBatchId != batch.syncBatchId || it.batchId != null) conflict()
            it.copy(updatedAt = now, deletedAt = now, deletedRevision = next.archiveRevision)
        }.associateBy { it.eventId }
        if (deleted.size != ids.size || ids.isEmpty()) conflict()
        val result = current.copy(
            archiveRevision = next.archiveRevision, pools = next.pools.map { it.withCumulativeChoices() },
            events = current.events.map { deleted[it.eventId]?.exchange() ?: it },
        )
        validation.validate(result)
        syncSize(mapper.writeValueAsBytes(result).size)
        if (exchangeTotal(result) != batch.before) conflict()
        val undoId = UUID.randomUUID().toString()
        val reverse = batch.copy(
            id = undoId, syncBatchId = undoId, requestId = input.requestId, requestHash = requestHash, planHash = planHash,
            originalBatchId = batch.syncBatchId, committedAt = now, beforeRevision = current.archiveRevision,
            afterRevision = result.archiveRevision, beforeDigest = batch.afterDigest, afterDigest = digest(result),
            before = batch.after, after = batch.before,
            changes = batch.changes.map {
                it.copy(previousProgress = it.progress, progress = it.previousProgress, createdPool = false, selection = "undo")
            },
        )
        deleted.values.forEach(store::saveEvent)
        if (!store.saveArchive(next, true) || !sync.recordUndo(batch, reverse)) conflict()
        events.publishChange(user, account.accountId, "recruitment_changed", mapOf("archive_revision" to next.archiveRevision))
        return response(reverse)
    }

    private fun reverseGroups(batch: RecruitmentSyncBatch, document: RecruitmentExchangeDocument): List<SyncGroup> {
        val pools = document.pools.associateBy { it.poolId }
        val byPool = document.events.filter { it.deletedAt == null }.groupBy { it.poolId }
        return batch.changes.map { change ->
            val pool = pools[change.poolId] ?: conflict()
            if (pool.progress != change.progress || pool.catalogId() != change.catalogPoolId) conflict()
            val live = byPool[pool.poolId].orEmpty()
            val added = live.takeLast(change.eventIds.size)
            if (added.map { it.eventId } != change.eventIds || added.isEmpty()) conflict()
            val retained = live.dropLast(added.size)
            val catalog = change.catalogPoolId
            val rows = added.map { event ->
                if (event.importBatchId != batch.syncBatchId || event.batchId != null || event.agentSnapshot.rarity != 5) conflict()
                val value = SyncValue(
                    catalog, event.agentSnapshot.agentId, 5, event.pullSpan, event.upStatus,
                    event.acquiredDate?.toString(), event.note, deleted = false,
                )
                SyncRow(
                    "event", event.eventId, null, "hub_only", value.copy(deleted = true), null, value,
                    hubAgentName = event.agentSnapshot.name,
                )
            } + listOf(
                SyncRow(
                    "progress", catalog, null, "hub_changed",
                    SyncValue(catalog, count = change.previousProgress, lastGoldId = retained.lastOrNull { it.agentSnapshot.rarity == 5 }?.eventId),
                    null, SyncValue(catalog, count = change.progress, lastGoldId = added.last().eventId),
                ),
                SyncRow(
                    "order", catalog, null, "hub_changed", SyncValue(catalog, ids = retained.map { it.eventId }),
                    null, SyncValue(catalog, ids = live.map { it.eventId }),
                ),
            )
            SyncGroup(
                change.groupId, catalog, pool.snapshot.name, null, pool.poolId, "proposed", listOf("delete"), rows,
                emptyList(), null, (change.previousProgress ?: 0L) - (change.progress ?: 0L) - added.sumOf { it.pullSpan ?: 0L },
            )
        }
    }

    private fun response(batch: RecruitmentSyncBatch) = mapper.createObjectNode().apply {
        put("request_id", batch.requestId)
        put("status", "UNDONE")
        put("account_id", batch.accountId)
        put("game", batch.game)
        put("sync_batch_id", batch.originalBatchId)
        put("undo_batch_id", batch.syncBatchId)
        put("hub_revision", batch.afterRevision)
        set<JsonNode>("applied_ids", mapper.valueToTree(batch.changes.map { it.groupId }))
        put("before", batch.before)
        put("after", batch.after)
    }

    private fun digest(value: Any) = syncDigest(mapper.writeValueAsString(value))
    private fun requestConflict(): Nothing = syncConflict("sync_request_conflict", "请求标识已用于其他内容")
    private fun conflict(): Nothing = syncConflict("sync_undo_conflict", "档案或批次依赖已变化，不能撤销")
    private fun previewExpired(): Nothing = syncConflict("sync_preview_expired", "撤销预览已失效")
    private fun notFound(): Nothing = throw RecruitmentApiException(HttpStatus.NOT_FOUND, "sync_batch_not_found", "未找到可撤销的批次")
}

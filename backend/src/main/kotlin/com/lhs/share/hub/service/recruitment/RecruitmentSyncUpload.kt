package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.RecruitmentSyncPairRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.RecruitmentAgentSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncPoolChange
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.UUID

internal data class SyncUpload(
    val remote: RecruitmentExchangeDocument,
    val pools: List<RecruitmentPool>,
    val additions: List<RecruitmentEvent>,
    val changes: List<RecruitmentSyncPoolChange>,
    val bases: List<RecruitmentSyncBase>,
)

internal fun syncNow(): Instant = Instant.now().truncatedTo(ChronoUnit.MILLIS)

internal class RecruitmentSyncUpload(
    private val accounts: SubAccountRepository,
    private val store: RecruitmentRepository,
    private val sync: RecruitmentSyncPairRepository,
    private val catalog: RecruitmentCatalog,
    private val mapper: ObjectMapper,
    private val events: AccountEventService,
) {
    private val validation = RecruitmentExchangeValidation(mapper)
    private val history = RecruitmentSyncHistory(mapper, store)

    fun commitMerged(
        pair: RecruitmentSyncPair,
        input: SyncCommit,
        hash: String,
        plan: SyncPlan,
        merge: SyncMerge,
    ): RecruitmentSyncReceipt {
        if (!accounts.fenceRecruitmentWrite(pair.userId, pair.accountId, pair.game)) throw recruitmentConflict()
        val now = syncNow()
        val id = UUID.randomUUID().toString()
        val after = history.stamp(merge, id, now)
        if (exchangeTotal(after) != plan.after) throw recruitmentInvalid("上传总抽与计划不符")
        val oldPools = merge.before.pools.associateBy { it.poolId }
        val newPools = after.pools.associateBy { it.poolId }
        val changes = merge.groups.map { group ->
            val poolId = checkNotNull(group.hubPoolId)
            val previous = oldPools[poolId]
            val rows = group.rows.filter { it.local != null && group.selection() != "same" }
            val actions = group.actions.toMutableSet()
            if (rows.any { it.type == "event" && it.hub == null }) actions.add("append")
            if (rows.any { it.type == "progress" && it.local != it.hub }) actions.add("progress")
            if (rows.any { it.type == "order" }) actions.add("order")
            RecruitmentSyncPoolChange(
                group.groupId, poolId, checkNotNull(group.catalogPoolId), previous == null,
                previous?.progress, newPools.getValue(poolId).progress, rows.filter { it.type == "event" }.map { it.key },
                checkNotNull(group.selection()), rows.filter { it.type == "batch" }.map { it.key }, actions.toList(),
            )
        }
        val ids = changes.map { it.groupId }.toSet()
        val receipt = RecruitmentSyncReceipt(
            id, pair.userId, pair.accountId, pair.connectionId, pair.pairId, pair.bindingEpoch, input.requestId, hash,
            input.previewId, input.planHash, "upload", after.archiveRevision, pair.baseGeneration + 1,
            input.localRevision, input.localDigest, null, null, null, ids.toList(),
            plan.groups.filter { it.groupId !in ids }.groupingBy { it.status }.eachCount(), "COMMITTED",
        )
        val oldDeductions = history.deducted(pair.userId, pair.accountId)
        val batch = RecruitmentSyncBatch(
            id, id, pair.userId, pair.accountId, pair.game, pair.connectionId, input.requestId, hash, input.planHash,
            now, now.plus(7, ChronoUnit.DAYS), merge.before.archiveRevision, after.archiveRevision,
            syncDigest(mapper.writeValueAsString(merge.before)), syncDigest(mapper.writeValueAsString(after)),
            plan.before, plan.after, changes, beforeJson = history.beforeJson(merge.before, after, oldDeductions),
            afterDeductions = merge.deducted.sorted(), actionCounts = actionCounts(merge.before, after),
        )
        val markers = after.tombstones()
        val bases = merge.bases.map { it.copy(hubTombstone = markers[SyncKey(it.objectType, it.objectKey)]) }
        history.persist(pair.userId, pair.accountId, merge.before, after, merge.deducted, now)
        if (!sync.recordUpload(pair, receipt, batch, bases)) syncConflict("sync_revision_conflict", "配对基线已变化")
        if (after.archiveRevision != merge.before.archiveRevision) {
            events.publishChange(pair.userId, pair.accountId, "recruitment_changed", mapOf("archive_revision" to after.archiveRevision))
        }
        return receipt
    }

    /** Only a suffix of new, independent gold events and its exact final progress can be approved in B4. */
    fun prepare(
        pair: RecruitmentSyncPair,
        remote: RecruitmentExchangeDocument,
        plan: SyncPlan,
        directory: SyncDirectory,
        bases: List<RecruitmentSyncBase>,
    ): SyncUpload? {
        val groups = plan.groups.filter { it.selection() != null && it.selection() != "defer" }
        if (groups.isEmpty()) return null
        val current = store.archive(pair.userId, pair.accountId)
        val pools = current?.pools.orEmpty().associateByTo(linkedMapOf()) { it.poolId }
        val additions = mutableListOf<RecruitmentEvent>()
        val changes = mutableListOf<RecruitmentSyncPoolChange>()
        val delta = mutableListOf<RecruitmentSyncBase>()
        var nextOrder = maxOf(current?.nextEventOrder ?: 1, (remote.events.maxOfOrNull { it.sortOrder } ?: 0) + 1)
        for (group in groups) {
            if (group.selection() !in setOf("apply", "use_local") ||
                group.rows.any { it.type !in setOf("event", "order", "progress") || it.local == null }
            ) return null
            val catalogId = group.catalogPoolId ?: return null
            val definition = directory.pools[catalogId] ?: return null
            val poolId = group.hubPoolId ?: return null
            val previous = pools[poolId]
            if (definition.hidden || !definition.enabled || definition.game != pair.game ||
                previous != null && previous.snapshot.catalogPoolId != catalogId
            ) return null
            val rows = group.rows.filter { it.type == "event" }.associateBy { it.key }
            if (rows.isEmpty() || rows.values.any {
                    it.status != "local_only" || it.hub != null || it.base != null || it.localKey != it.key ||
                        it.local?.rarity != 5 || it.local.deleted != false || it.local.batchId != null ||
                        it.local.catalogPoolId != catalogId
                }
            ) return null
            val order = group.rows.singleOrNull { it.type == "order" } ?: return null
            val progress = group.rows.singleOrNull { it.type == "progress" } ?: return null
            if (order.base != null && order.base != order.hub || progress.base != null && progress.base != progress.hub) return null
            val oldOrder = order.hub?.ids.orEmpty()
            val newOrder = order.local?.ids ?: return null
            val suffix = newOrder.drop(oldOrder.size)
            if (newOrder.take(oldOrder.size) != oldOrder || suffix.size != rows.size || suffix.toSet() != rows.keys ||
                progress.local?.lastGoldId != suffix.lastOrNull()
            ) return null
            val tail = progress.local?.count
            val prior = previous?.progress
            if (prior != null && (tail == null || prior > 0 && (rows.getValue(suffix.first()).local?.pullSpan ?: 0) <= prior)) return null
            val snapshot = catalog.syncSnapshot(definition, previous?.wishAgentIds.orEmpty(), directory.agentNames)
            pools[poolId] = previous?.copy(progress = tail) ?: RecruitmentPool(poolId, snapshot, tail)
            val slots = snapshot.upAgents.associateBy { it.id }
            for (id in suffix) {
                val value = rows.getValue(id).local ?: return null
                val agentId = value.agentId ?: return null
                val slot = slots[agentId]
                if (slot?.active == false) return null
                val name = slot?.name ?: directory.agentNames[agentId] ?: return null
                if (slot == null && directory.rarities[agentId] != 5) return null
                val agent = RecruitmentAgentSnapshot(agentId, name, catalogRevision = snapshot.catalogRevision, rarity = 5)
                additions.add(
                    RecruitmentEvent(
                        "${pair.userId}:${pair.accountId}:$id", pair.userId, pair.accountId, id, poolId, snapshot, agent,
                        value.pullSpan, nextOrder++, value.upStatus ?: return null, value.acquiredDate?.let(java.time.LocalDate::parse),
                        value.note, "yuanassist", createdAt = Instant.EPOCH,
                    ),
                )
            }
            changes.add(
                RecruitmentSyncPoolChange(
                    group.groupId, poolId, catalogId, previous == null, prior, tail, suffix, checkNotNull(group.selection()),
                ),
            )
        }
        val candidate = remote.copy(
            pools = pools.values.toList(), events = remote.events + additions.map { it.exchange() },
            archiveRevision = remote.archiveRevision + 1,
        )
        validation.validate(candidate)
        syncSize(mapper.writeValueAsBytes(candidate).size)
        if (exchangeTotal(candidate) != plan.after) throw recruitmentInvalid("上传总抽与计划不符")
        val result = SyncFacts(candidate, directory)
        for (row in groups.flatMap { it.rows }) {
            val key = SyncKey(row.type, row.key)
            val applied = result.values[key] ?: return null
            if (applied != row.local || applied.catalogPoolId in result.blocked) return null
            delta.add(
                RecruitmentSyncBase(
                    syncId(pair.pairId, row.type, row.key), pair.pairId, row.type, row.key,
                    row.localKey ?: return null, mapper.writeValueAsString(applied),
                ),
            )
        }
        val all = (bases + delta).associateBy { SyncKey(it.objectType, it.objectKey) }
        if (all.size > 42001) throw recruitmentInvalid("共同基线超过对象上限")
        syncSize(all.values.sumOf { it.commonJson.toByteArray().size })
        return SyncUpload(remote, candidate.pools, additions, changes, delta)
    }

    fun commit(
        account: SubAccount,
        pair: RecruitmentSyncPair,
        input: SyncCommit,
        hash: String,
        plan: SyncPlan,
        upload: SyncUpload,
    ): RecruitmentSyncReceipt {
        val existing = store.archive(pair.userId, pair.accountId)
        val current = existing ?: RecruitmentArchive("${pair.userId}:${pair.accountId}", pair.userId, pair.accountId, account.game)
        if (current.archiveRevision != input.expectedHubRevision || current.gameSnapshot != pair.game ||
            !accounts.fenceRecruitmentWrite(pair.userId, pair.accountId, pair.game)
        ) throw recruitmentConflict()
        val now = syncNow()
        val batchId = UUID.randomUUID().toString()
        val added = upload.additions.map { it.copy(createdAt = now, updatedAt = now, importBatchId = batchId, importedAt = now) }
        val next = current.copy(
            archiveRevision = current.archiveRevision + 1, pools = upload.pools,
            nextEventOrder = added.last().sortOrder + 1, updatedAt = now,
        )
        val document = upload.remote.copy(
            archiveRevision = next.archiveRevision, pools = upload.pools.map { it.withCumulativeChoices() },
            events = upload.remote.events + added.map { it.exchange() },
        )
        validation.validate(document)
        syncSize(mapper.writeValueAsBytes(document).size)
        val ids = upload.changes.map { it.groupId }.toSet()
        val receipt = RecruitmentSyncReceipt(
            batchId, pair.userId, pair.accountId, pair.connectionId, pair.pairId, pair.bindingEpoch,
            input.requestId, hash, input.previewId, input.planHash, "upload", next.archiveRevision, pair.baseGeneration + 1,
            input.localRevision, input.localDigest, null, null, null, ids.toList(),
            plan.groups.filter { it.groupId !in ids }.groupingBy { it.status }.eachCount(), "COMMITTED",
        )
        val batch = RecruitmentSyncBatch(
            batchId, batchId, pair.userId, pair.accountId, pair.game, pair.connectionId, input.requestId, hash, input.planHash,
            now, now.plus(7, ChronoUnit.DAYS), current.archiveRevision, next.archiveRevision,
            syncDigest(mapper.writeValueAsString(upload.remote)), syncDigest(mapper.writeValueAsString(document)),
            plan.before, plan.after, upload.changes,
        )
        added.forEach(store::insertEvent)
        if (!store.saveArchive(next, existing != null)) throw recruitmentConflict()
        if (!sync.recordUpload(pair, receipt, batch, upload.bases)) syncConflict("sync_revision_conflict", "配对基线已变化")
        events.publishChange(pair.userId, pair.accountId, "recruitment_changed", mapOf("archive_revision" to next.archiveRevision))
        return receipt
    }
}

// Count changed business values once, independent of group selection and timestamp-only changes.
private fun actionCounts(before: RecruitmentExchangeDocument, after: RecruitmentExchangeDocument): Map<String, Int> {
    val directory = SyncDirectory(emptyMap(), emptyMap())
    val previous = SyncFacts(before, directory).values
    return SyncFacts(after, directory).values.mapNotNull { (key, value) ->
        val old = previous[key]
        if (old == value) return@mapNotNull null
        when (key.type) {
            "event" -> when {
                old == null -> "append"
                old.deleted != value.deleted -> if (value.deleted == true) "delete" else "restore"
                else -> "edit"
            }
            "progress" -> "progress".takeIf { old?.count != value.count }
            "order", "batch" -> key.type
            else -> null
        }
    }.groupingBy { it }.eachCount()
}

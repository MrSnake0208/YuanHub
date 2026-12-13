package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeBatch
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeEvent
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentBatch
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import java.time.Instant

/** Only changed objects are retained for undo. Added objects have no preimage and must become tombstones. */
internal data class SyncBefore(
    val events: List<RecruitmentExchangeEvent>,
    val batches: List<RecruitmentExchangeBatch>,
    val newEvents: List<String>,
    val newBatches: List<String>,
    val deducted: List<String>,
)

internal class RecruitmentSyncHistory(private val mapper: ObjectMapper, private val store: RecruitmentRepository) {
    private val validation = RecruitmentExchangeValidation(mapper)

    fun beforeJson(
        before: RecruitmentExchangeDocument,
        after: RecruitmentExchangeDocument,
        deducted: Set<String>,
    ): String {
        val previousEvents = before.events.associateBy { it.eventId }
        val previousBatches = before.batches.associateBy { it.batchId }
        val changedEvents = after.events.filter { it != previousEvents[it.eventId] }
        val changedBatches = after.batches.filter { it != previousBatches[it.batchId] }
        val state = SyncBefore(
            changedEvents.mapNotNull { previousEvents[it.eventId] }, changedBatches.mapNotNull { previousBatches[it.batchId] },
            changedEvents.filter { it.eventId !in previousEvents }.map { it.eventId },
            changedBatches.filter { it.batchId !in previousBatches }.map { it.batchId }, deducted.sorted(),
        )
        return mapper.writeValueAsString(state).also { syncSize(it.toByteArray().size, 6 * 1024 * 1024) }
    }

    /** Server timestamps and provenance are assigned after plan verification. */
    fun stamp(merge: SyncMerge, batchId: String, now: Instant): RecruitmentExchangeDocument {
        val events = merge.before.events.associateBy { it.eventId }
        val batches = merge.before.batches.associateBy { it.batchId }
        val after = merge.after
        return after.copy(
            pools = after.pools.map { it.withCumulativeChoices() },
            events = after.events.map { row ->
                val old = events[row.eventId]
                when {
                    old == row -> row
                    old == null -> row.copy(createdAt = now, updatedAt = now, importBatchId = batchId, importedAt = now)
                    else -> {
                        val stamp = maxOf(now, old.updatedAt)
                        row.copy(updatedAt = stamp, deletedAt = row.deletedAt?.let { old.deletedAt ?: stamp })
                    }
                }
            }.sortedBy { it.sortOrder },
            batches = after.batches.map { row ->
                val old = batches[row.batchId]
                if (old == null) row.copy(createdAt = now, importBatchId = batchId, importedAt = now)
                else row.copy(deletedAt = row.deletedAt?.let { old.deletedAt ?: maxOf(old.createdAt, now) })
            }.sortedWith(compareBy({ it.createdAt }, { it.batchId })),
        )
    }

    fun deducted(user: String, account: String): Set<String> =
        store.exchangeEvents(user, account, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1)
            .filter { it.batchCountDeducted }.mapTo(sortedSetOf()) { it.eventId }

    fun persist(
        user: String,
        account: String,
        before: RecruitmentExchangeDocument,
        after: RecruitmentExchangeDocument,
        deducted: Set<String>,
        now: Instant,
    ) {
        if (after.archiveRevision == before.archiveRevision) return
        validation.validate(after)
        syncSize(mapper.writeValueAsBytes(after).size)
        val existing = store.archive(user, account)
        val current = existing ?: RecruitmentArchive("$user:$account", user, account, before.game)
        if (current.gameSnapshot != before.game || before.archiveRevision != current.archiveRevision ||
            after.archiveRevision != current.archiveRevision + 1
        ) throw recruitmentConflict()
        val oldEvents = store.exchangeEvents(user, account, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1).associateBy { it.eventId }
        val oldBatches = store.exchangeBatches(user, account, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1).associateBy { it.batchId }
        for (value in after.batches) {
            val previous = oldBatches[value.batchId]
            if (previous?.exchange() == value) continue
            val row = RecruitmentBatch(
                previous?.id ?: "$user:$account:${value.batchId}", user, account, value.batchId, value.poolId,
                value.totalPullCount, value.createdAt, value.deletedAt, value.deletedRevision, value.importBatchId, value.importedAt,
            )
            if (previous == null) store.insertBatch(row) else store.saveBatch(row)
        }
        for (value in after.events) {
            val previous = oldEvents[value.eventId]
            if (previous != null && previous.exchange() == value && previous.batchCountDeducted == (value.eventId in deducted)) continue
            val row = RecruitmentEvent(
                previous?.id ?: "$user:$account:${value.eventId}", user, account, value.eventId, value.poolId, value.poolSnapshot,
                value.agentSnapshot, value.pullSpan, value.sortOrder, value.upStatus, value.acquiredDate, value.note, value.source,
                value.batchId, value.createdAt, value.updatedAt, value.deletedAt, value.deletedRevision, value.importBatchId,
                value.importedAt, value.eventId in deducted,
            )
            if (previous == null) store.insertEvent(row) else store.saveEvent(row)
        }
        val previousPools = current.pools.associateBy { it.poolId }
        val next = current.copy(
            archiveRevision = after.archiveRevision, updatedAt = now,
            pools = after.pools.map { previousPools[it.poolId]?.copy(progress = it.progress) ?: it },
            nextEventOrder = maxOf(current.nextEventOrder, (after.events.maxOfOrNull { it.sortOrder } ?: 0L) + 1),
        )
        if (!store.saveArchive(next, existing != null)) throw recruitmentConflict()
    }

    fun reverse(
        batch: RecruitmentSyncBatch,
        current: RecruitmentExchangeDocument,
        now: Instant,
    ): Pair<RecruitmentExchangeDocument, Set<String>> {
        if (batch.beforeRevision == batch.afterRevision || batch.afterDeductions != deducted(batch.userId, batch.accountId).toList()) {
            conflict()
        }
        val state = mapper.readValue(checkNotNull(batch.beforeJson), SyncBefore::class.java)
        val oldEvents = state.events.associateBy { it.eventId }
        val oldBatches = state.batches.associateBy { it.batchId }
        val newEvents = state.newEvents.toSet()
        val newBatches = state.newBatches.toSet()
        val progress = batch.changes.associateBy { it.poolId }
        val revision = current.archiveRevision + 1
        val reserved = current.events.filter { it.eventId !in newEvents }.mapTo(mutableSetOf()) {
            oldEvents[it.eventId]?.sortOrder ?: it.sortOrder
        }
        val free = current.events.map { it.sortOrder }.filter { it !in reserved }.sorted().iterator()
        val document = current.copy(
            archiveRevision = revision,
            pools = current.pools.map { pool ->
                progress[pool.poolId]?.let { pool.copy(progress = it.previousProgress) } ?: pool
            },
            events = current.events.map { row ->
                val previous = oldEvents[row.eventId]
                when {
                    row.eventId in newEvents -> {
                        if (row.importBatchId != batch.syncBatchId || !free.hasNext()) conflict()
                        row.copy(sortOrder = free.next(), updatedAt = now, deletedAt = now, deletedRevision = revision)
                    }
                    previous != null -> previous
                    else -> row
                }
            }.sortedBy { it.sortOrder },
            batches = current.batches.map { row ->
                if (row.batchId in newBatches) {
                    if (row.importBatchId != batch.syncBatchId) conflict()
                    row.copy(deletedAt = now, deletedRevision = revision)
                } else oldBatches[row.batchId] ?: row
            },
        )
        validation.validate(document)
        syncSize(mapper.writeValueAsBytes(document).size)
        if (exchangeTotal(document) != batch.before) conflict()
        return document to state.deducted.toSet()
    }

    fun reverseGroups(
        batch: RecruitmentSyncBatch,
        current: RecruitmentExchangeDocument,
        previous: RecruitmentExchangeDocument,
    ): List<SyncGroup> {
        val directory = SyncDirectory(emptyMap(), emptyMap())
        val hub = SyncFacts(current, directory)
        val before = SyncFacts(previous, directory)
        return batch.changes.map { change ->
            val keys = mutableListOf<SyncKey>()
            change.eventIds.forEach { keys.add(SyncKey("event", it)) }
            change.batchIds.forEach { keys.add(SyncKey("batch", it)) }
            if (change.actions.any { it in setOf("order", "append", "delete", "restore", "progress", "batch") }) {
                keys.add(SyncKey("order", change.catalogPoolId))
                keys.add(SyncKey("progress", change.catalogPoolId))
            }
            val rows = keys.mapNotNull { key ->
                val from = hub.values[key]
                val to = before.values[key]
                if (from == to) null else SyncRow(
                    key.type, key.id, null, "hub_changed", to, null, from,
                    hubAgentName = if (key.type == "event") hub.eventNames[key.id] else null,
                )
            }
            SyncGroup(
                change.groupId, change.catalogPoolId, hub.names[change.catalogPoolId], null, change.poolId, "proposed",
                if (rows.any { it.base?.deleted == true }) listOf("delete") else emptyList(),
                rows, emptyList(), null, rows.sumOf { (it.base?.pulls() ?: 0L) - (it.hub?.pulls() ?: 0L) },
                actions = change.actions,
            )
        }.filter { it.rows.isNotEmpty() }.ifEmpty { conflict() }
    }

    private fun conflict(): Nothing = syncConflict("sync_undo_conflict", "撤销依赖已变化或该批只确认了对应关系")
}

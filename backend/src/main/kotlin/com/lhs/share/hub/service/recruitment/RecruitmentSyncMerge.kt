package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeBatch
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeEvent
import com.lhs.share.hub.repository.entity.RecruitmentAgentSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentPoolSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import java.time.Instant

internal const val SYNC_ACTIONS = "edit,delete,restore,progress,batch,order,conflict"

internal data class SyncMerge(
    val before: RecruitmentExchangeDocument,
    val after: RecruitmentExchangeDocument,
    val groups: List<SyncGroup>,
    val bases: List<RecruitmentSyncBase>,
    val deducted: Set<String>,
)

internal fun RecruitmentExchangeDocument.tombstones(): Map<SyncKey, String> {
    // Bind a tombstone to the batch it was deleted from, including the other members and their deductions.
    // Changes to unrelated pools or the account revision do not invalidate it.
    val members = events.filter { it.batchId != null }.groupBy { it.batchId }
    val dependencies = batches.associate { batch ->
        val ordered = members[batch.batchId].orEmpty().sortedBy { it.sortOrder }
        val signature = ordered.joinToString("|") {
            "${it.eventId}/${it.pullSpan}/${it.deletedRevision}/${it.deletedAt}"
        }
        batch.batchId to syncDigest(
            "${batch.batchId}/${batch.poolId}/${batch.totalPullCount}/${batch.deletedRevision}/${batch.deletedAt}/$signature",
        )
    }
    return buildMap {
        for (event in events) if (event.deletedAt != null) {
            val signature = "${event.eventId}/${event.poolId}/${event.deletedRevision}/${event.deletedAt}/${dependencies[event.batchId]}"
            put(SyncKey("event", event.eventId), syncDigest(signature))
        }
        for (batch in batches) if (batch.deletedAt != null) {
            put(SyncKey("batch", batch.batchId), dependencies.getValue(batch.batchId))
        }
    }
}

/** Compute the destination once, using Hub keys for comparison and the destination's permanent IDs for storage. */
internal class RecruitmentSyncMerge(
    private val mapper: ObjectMapper,
    private val catalog: RecruitmentCatalog,
    actions: String,
) {
    val enabled = if (actions.trim() == "none") emptySet() else actions.split(",").map { it.trim() }.toSet()
    init {
        require(SYNC_ACTIONS.split(",").containsAll(enabled)) { "未知的招募同步动作配置" }
    }

    fun describe(plan: SyncPlan, upload: Boolean): SyncPlan = plan.copy(groups = plan.groups.map { group ->
        val rows = group.rows
        val selection = group.selection()
        val order = rows.singleOrNull { it.type == "order" }
        val tail = rows.singleOrNull { it.type == "progress" }
        val incoming = order?.source(upload)?.ids.orEmpty()
        val previous = order?.target(upload)?.ids.orEmpty()
        val removed = rows.filter { it.type == "event" && it.source(upload)?.deleted == true }.mapTo(mutableSetOf()) { it.key }
        val sourceSet = incoming.toSet()
        val destSet = previous.toSet()
        val targetLast = selection == "keep_target_last"
        val mergedOrder = when {
            order == null -> null
            selection in setOf("same", "defer") -> previous
            targetLast -> incoming + previous.filter { it !in sourceSet && it !in removed }
            else -> {
                // Private destination rows occupy their own slots. Only shared/new rows take the source ordering.
                val slots = previous.filter { it !in removed } + incoming.filter { it !in destSet }
                val ordered = incoming.iterator()
                slots.map { if (it in sourceSet) ordered.next() else it }
            }
        }
        val actions = linkedSetOf<String>()
        if (selection == "same") {
            actions.add("conflict")
        } else {
            for (row in rows) {
                val from = row.source(upload) ?: continue
                val to = row.target(upload)
                if (row.type == "batch" || from.batchId != null || to?.batchId != null) actions.add("batch")
                if (row.type == "event" && from.rarity == 4 && to == null) actions.add("edit")
                if (row.type in setOf("event", "batch") && to != null && from != to) {
                    if (from.deleted != to.deleted) actions.add(if (from.deleted == true) "delete" else "restore")
                    if (row.type == "event" && from.copy(deleted = to.deleted) != to) actions.add("edit")
                }
            }
            if (tail != null && tail.source(upload)?.count != tail.target(upload)?.count &&
                rows.none { it.type == "event" && it.source(upload)?.rarity == 5 && it.target(upload) == null }
            ) actions.add("progress")
            if (targetLast || incoming.filter { it in destSet } != previous.filter { it in sourceSet } ||
                incoming.dropWhile { it in destSet }.any { it in destSet }
            ) actions.add("order")
            if (group.status == "conflict") actions.add("conflict")
        }
        group.copy(
            actions = actions.toList(), resultOrder = mergedOrder,
            resultProgress = if (selection in setOf("same", "defer") || targetLast) tail?.target(upload)?.count else tail?.source(upload)?.count,
        )
    })

    fun build(
        snapshot: SyncSnapshot,
        hub: RecruitmentExchangeDocument,
        plan: SyncPlan,
        directory: SyncDirectory,
        bases: List<RecruitmentSyncBase>,
        hubDeductions: Set<String>,
        nextOrder: Long,
    ): SyncMerge? {
        val upload = snapshot.input.direction == "upload"
        val source = if (upload) snapshot.document else hub
        val target = if (upload) hub else snapshot.document
        val groups = plan.groups.filter { it.selection() != null && it.selection() != "defer" }
        if (groups.isEmpty() || groups.any { !enabled.containsAll(it.actions) }) return null
        val existing = bases.associateBy { SyncKey(it.objectType, it.objectKey) }
        val alias = bases.filter { it.objectType in setOf("event", "batch") }
        val localIds = alias.associate { SyncKey(it.objectType, it.objectKey) to it.localKey }.toMutableMap()
        val hubIds = alias.associate { SyncKey(it.objectType, it.localKey) to it.objectKey }.toMutableMap()
        fun local(key: SyncKey) = localIds[key] ?: key.id
        fun dest(key: SyncKey) = if (upload) key.id else local(key)
        fun origin(key: SyncKey) = if (upload) local(key) else key.id
        val pair = checkNotNull(snapshot.input.pairId)
        val approved = linkedMapOf<SyncKey, SyncRow>()
        val matched = linkedSetOf<SyncKey>()
        val tombstones = target.tombstones()
        val sourceEvents = source.events.associateBy { it.eventId }
        val sourceBatches = source.batches.associateBy { it.batchId }
        val sourcePools = source.pools.associateBy { it.poolId }
        val pools = target.pools.associateByTo(linkedMapOf()) { it.poolId }
        val events = target.events.associateByTo(linkedMapOf()) { it.eventId }
        val batches = target.batches.associateByTo(linkedMapOf()) { it.batchId }
        val targetBatches = batches.toMap()
        val deducted = if (upload) hubDeductions.toMutableSet() else {
            bases.filter { it.objectType == "event" && it.deducted == true }.mapTo(mutableSetOf()) { it.localKey }
        }
        var baseline = target.baseline
        var order = maxOf(nextOrder, (target.events.maxOfOrNull { it.sortOrder } ?: 0L) + 1)
        val revision = target.archiveRevision + 1
        val orderPlans = mutableMapOf<String, List<String>>()
        val poolSnapshots = mutableMapOf<String, RecruitmentPoolSnapshot>()
        for (group in groups) {
            if (group.selection() == "same") {
                val left = group.rows.singleOrNull { it.type == "event" && it.local != null } ?: return null
                val right = group.rows.singleOrNull { it.type == "event" && it.hub != null } ?: return null
                if (left.candidateId != right.key || right.candidateId != left.key || left.hub != null || right.local != null ||
                    left.local?.catalogPoolId != right.hub?.catalogPoolId || left.local?.batchId != null || right.hub?.batchId != null
                ) return null
                val key = SyncKey("event", right.key)
                val phone = SyncKey("event", left.localKey ?: return null)
                if (key in localIds || phone in hubIds || key in existing || phone in existing) return null
                localIds[key] = phone.id
                hubIds[phone] = key.id
                matched.add(key)
                continue
            }
            if ("possible_duplicate" in group.risks && group.selection() !in setOf("keep_both", "keep_target_last")) return null
            if ("unknown_progress" in group.risks && group.selection() != "keep_target_last" &&
                group.rows.none { it.type == "progress" && it.source(upload) != null }
            ) return null
            if (group.rows.singleOrNull()?.type == "baseline") {
                if (upload) return null
                val row = group.rows.single()
                baseline = row.hub?.count ?: return null
                approved[SyncKey("baseline", "baseline")] = row
                continue
            }
            val poolId = (if (upload) group.hubPoolId else group.localPoolId) ?: return null
            val catalogId = group.catalogPoolId ?: return null
            val definition = directory.pools[catalogId] ?: return null
            val fromPool = sourcePools[if (upload) group.localPoolId else group.hubPoolId] ?: return null
            if (fromPool.catalogId() != catalogId || definition.hidden || !definition.enabled) return null
            val original = pools[poolId]
            if (original != null && original.catalogId() != catalogId) return null
            val managed = poolSnapshots.getOrPut(poolId) {
                catalog.syncSnapshot(definition, original?.wishAgentIds.orEmpty(), directory.agentNames)
            }
            var pool = original ?: if (upload) RecruitmentPool(poolId, managed) else fromPool.copy(
                poolId = poolId, progress = null, wishAgentIds = emptyList(),
                cumulativeChoiceAgentId = null, cumulativeChoiceAgentIds = emptyList(),
            )
            val slots = managed.upAgents.associateBy { it.id }
            val added = group.rows.filter { it.type == "event" && it.source(upload)?.rarity == 5 && it.target(upload) == null }
            if (upload && added.isNotEmpty() && "both_gold" !in group.risks && (pool.progress ?: 0L) > 0) {
                val byId = added.associateBy { it.key }
                val first = group.resultOrder?.firstNotNullOfOrNull { byId[it] } ?: return null
                if (first.local?.batchId == null && (first.local?.pullSpan ?: 0L) <= checkNotNull(pool.progress)) return null
            }
            for (row in group.rows) {
                val value = row.source(upload) ?: continue
                val old = row.target(upload)
                val key = SyncKey(row.type, row.key)
                val id = dest(key)
                val base = existing[key]
                if (old?.deleted == true && value.deleted == false) {
                    val marker = tombstones[SyncKey(row.type, id)] ?: return null
                    val expected = if (upload) base?.hubTombstone else base?.localTombstone
                    if (row.base?.deleted == true && (old != row.base || expected != marker)) return null
                    if (upload && old.batchId != null && base?.deducted != null && base.deducted != (id in deducted)) return null
                    if (row.base?.deleted != true && group.selection() !in setOf("use_local", "use_hub")) return null
                    if (old.batchId != value.batchId) return null
                }
                approved[key] = row
                when (row.type) {
                    "progress" -> pool = pool.copy(progress = group.resultProgress)
                    "order" -> orderPlans[poolId] = group.resultOrder?.map { dest(SyncKey("event", it)) } ?: return null
                    "wish" -> if (upload) return null else pool = pool.copy(wishAgentIds = value.ids.orEmpty())
                    "choice" -> if (upload) return null else pool = pool.withCumulativeChoices(value.ids.orEmpty())
                    "batch" -> {
                        val from = sourceBatches[origin(key)] ?: return null
                        val previous = batches[id]
                        if ((old == null) != (previous == null) || previous != null && previous.poolId != poolId) return null
                        if (previous == null) {
                            if (from.deletedAt != null) return null
                            batches[id] = if (upload) RecruitmentExchangeBatch(id, poolId, from.totalPullCount, Instant.EPOCH)
                            else from.copy(batchId = id, poolId = poolId)
                        } else {
                            val deletedAt = from.deletedAt?.let { previous.deletedAt ?: maxOf(it, previous.createdAt) }
                            batches[id] = previous.copy(
                                totalPullCount = from.totalPullCount, deletedAt = deletedAt,
                                deletedRevision = deletedAt?.let { previous.deletedRevision ?: revision },
                            )
                        }
                    }
                    "event" -> {
                        val from = sourceEvents[origin(key)] ?: return null
                        val previous = events[id]
                        if ((old == null) != (previous == null) || previous != null && previous.poolId != poolId) return null
                        if (previous == null && (from.deletedAt != null || upload && pool.snapshot.catalogPoolId == null)) return null
                        val batch = value.batchId?.let { dest(SyncKey("batch", it)) }
                        val agentId = value.agentId ?: return null
                        val agent = if (!upload) from.agentSnapshot else {
                            val slot = slots[agentId]
                            if (slot?.active == false || slot == null && directory.rarities[agentId] != value.rarity) return null
                            RecruitmentAgentSnapshot(
                                agentId, slot?.name ?: directory.agentNames[agentId] ?: return null,
                                catalogRevision = managed.catalogRevision, rarity = value.rarity ?: return null,
                            )
                        }
                        val deletedAt = from.deletedAt?.let { previous?.deletedAt ?: maxOf(it, previous?.updatedAt ?: Instant.EPOCH) }
                        val event = previous ?: if (upload) {
                            RecruitmentExchangeEvent(
                                id, poolId, managed, agent, from.pullSpan, order++, from.upStatus,
                                source = "yuanassist", createdAt = Instant.EPOCH, updatedAt = Instant.EPOCH,
                            )
                        } else {
                            from.copy(eventId = id, poolId = poolId, sortOrder = order++)
                        }
                        events[id] = event.copy(
                            agentSnapshot = if (previous?.agentSnapshot?.agentId == agentId && previous.agentSnapshot.rarity == agent.rarity) {
                                previous.agentSnapshot
                            } else agent,
                            pullSpan = from.pullSpan, upStatus = from.upStatus, acquiredDate = from.acquiredDate, note = from.note,
                            batchId = batch, updatedAt = maxOf(event.updatedAt, deletedAt ?: Instant.EPOCH),
                            deletedAt = deletedAt, deletedRevision = deletedAt?.let { previous?.deletedRevision ?: revision },
                        )
                    }
                    else -> return null
                }
            }
            pools[poolId] = pool
        }
        if (!validateBatches(target, targetBatches, batches, events, deducted, upload, existing, hubIds)) return null
        val live = events.values.filter { it.deletedAt == null }.groupBy { it.poolId }
        for ((poolId, ids) in orderPlans) {
            val members = live[poolId].orEmpty()
            validateRecruitmentOrder(ids)
            requireRecruitmentMembers(ids, members.map { it.eventId })
            val slots = members.map { it.sortOrder }.sorted()
            ids.forEachIndexed { index, id -> events[id] = events.getValue(id).copy(sortOrder = slots[index]) }
        }
        val changed = approved.isNotEmpty()
        val after = target.copy(
            archiveRevision = if (changed || !upload) revision else target.archiveRevision, baseline = baseline,
            pools = pools.values.toList(), events = events.values.toList(), batches = batches.values.toList(),
        )
        RecruitmentExchangeValidation(mapper).validate(after)
        syncSize(mapper.writeValueAsBytes(after).size)
        if (exchangeTotal(after) != plan.after) throw recruitmentInvalid("合并总抽与选中组不符")
        val phone = if (upload) snapshot.document else after
        val web = if (upload) after else hub
        val localFacts = SyncFacts(phone, directory, hubIds)
        val webFacts = SyncFacts(web, directory)
        val localDeletes = phone.tombstones()
        val webDeletes = web.tombstones()
        val delta = mutableListOf<RecruitmentSyncBase>()
        for (key in approved.keys + matched) {
            val l = localFacts.values[key] ?: return null
            val h = webFacts.values[key] ?: return null
            if (l.catalogPoolId in localFacts.blocked || h.catalogPoolId in webFacts.blocked) return null
            if (l != h && key !in matched) {
                if (key.type == "order" || key.type == "progress" && groups.any {
                        it.catalogPoolId == key.id && it.selection() == "keep_target_last"
                    }
                ) continue
                return null
            }
            val actual = localFacts.actualKeys.getValue(key)
            delta.add(
                RecruitmentSyncBase(
                    syncId(pair, key.type, key.id), pair, key.type, key.id, actual,
                    mapper.writeValueAsString(l), aliasOnly = l != h,
                    localTombstone = localDeletes[SyncKey(key.type, actual)], hubTombstone = webDeletes[key],
                    deducted = if (key.type == "event" && l.deleted == true) dest(key) in deducted else null,
                ),
            )
        }
        if (delta.isEmpty()) return null
        val next = (bases + delta).associateBy { SyncKey(it.objectType, it.objectKey) }
        if (next.size > 42001) throw recruitmentInvalid("共同基线超过对象上限")
        syncSize(next.values.sumOf { it.commonJson.toByteArray().size })
        return SyncMerge(target, after, groups, delta, deducted)
    }

    // A batch deletion marks its then-live members together without reducing its own total.
    // A single member deletion deducts its old span exactly once, even when the sender already reduced the total.
    private fun validateBatches(
        target: RecruitmentExchangeDocument,
        oldBatches: Map<String, RecruitmentExchangeBatch>,
        batches: Map<String, RecruitmentExchangeBatch>,
        events: Map<String, RecruitmentExchangeEvent>,
        deducted: MutableSet<String>,
        upload: Boolean,
        bases: Map<SyncKey, RecruitmentSyncBase>,
        aliases: Map<SyncKey, String>,
    ): Boolean {
        val changes = mutableMapOf<String, Long>()
        for (old in target.events) {
            val next = events.getValue(old.eventId)
            val batchId = old.batchId ?: continue
            val before = oldBatches.getValue(batchId)
            val after = batches.getValue(batchId)
            if (before.deletedAt == null && after.deletedAt != null) {
                if (old.deletedAt == null && (next.deletedAt == null || next.batchId != batchId ||
                        next.deletedRevision != after.deletedRevision)
                ) return false
                if (old.deletedAt == null) deducted.remove(old.eventId)
                continue
            }
            if (before.deletedAt != null && after.deletedAt == null) {
                if (old.deletedRevision == before.deletedRevision) {
                    if (next.deletedAt != null || next.batchId != batchId || old.eventId in deducted) return false
                } else if (next.deletedAt == null) return false
                continue
            }
            if ((old.deletedAt == null) == (next.deletedAt == null)) continue
            if (before.deletedAt != null || next.batchId != batchId || old.pullSpan != next.pullSpan) return false
            val restoring = old.deletedAt != null
            val eventKey = SyncKey("event", old.eventId)
            val base = bases[if (upload) eventKey else SyncKey("event", aliases[eventKey] ?: old.eventId)]
            val addBack = if (upload) old.eventId in deducted else base?.deducted ?: true
            val delta = recruitmentBatchDelta(old.pullSpan, restoring, addBack)
            changes[batchId] = (changes[batchId] ?: 0L) + delta
            if (restoring) deducted.remove(old.eventId) else if (old.pullSpan != null) deducted.add(old.eventId)
        }
        for ((id, delta) in changes) {
            val expected = recruitmentCount(oldBatches.getValue(id).totalPullCount + delta, "批次剩余")
            if (batches.getValue(id).totalPullCount != expected) return false
        }
        return true
    }
}

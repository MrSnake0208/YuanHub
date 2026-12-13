package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.annotation.JsonInclude
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.repository.entity.RecruitmentCatalogPool
import com.lhs.share.hub.repository.entity.RecruitmentPool

internal fun RecruitmentPool.catalogId() = (mappedSnapshot ?: snapshot).catalogPoolId

internal data class SyncKey(val type: String, val id: String)

@JsonInclude(JsonInclude.Include.NON_NULL)
internal data class SyncValue(
    val catalogPoolId: String? = null,
    val agentId: String? = null,
    val rarity: Int? = null,
    val pullSpan: Long? = null,
    val upStatus: String? = null,
    val acquiredDate: String? = null,
    val note: String? = null,
    val batchId: String? = null,
    val deleted: Boolean? = null,
    val count: Long? = null,
    val ids: List<String>? = null,
    val lastGoldId: String? = null,
) {
    fun pulls(): Long = when {
        deleted == true || batchId != null -> 0
        else -> count ?: pullSpan ?: 0
    }
}

internal data class SyncDirectory(
    val pools: Map<String, RecruitmentCatalogPool>,
    val rarities: Map<String, Int>,
    val agentNames: Map<String, String> = emptyMap(),
)

internal class SyncFacts(
    doc: RecruitmentExchangeDocument,
    directory: SyncDirectory,
    private val aliases: Map<SyncKey, String> = emptyMap(),
) {
    val values = linkedMapOf<SyncKey, SyncValue>()
    val poolKeys = mutableMapOf<String, String>()
    val blocked = mutableMapOf<String, String>()
    val names = mutableMapOf<String, String>()
    val eventNames = mutableMapOf<String, String>()
    val actualKeys = mutableMapOf<SyncKey, String>()
    val countedPools = mutableSetOf<String>()

    private fun resolve(type: String, id: String) = aliases[SyncKey(type, id)] ?: id

    private fun add(type: String, id: String, value: SyncValue) {
        val key = SyncKey(type, resolve(type, id))
        if (values.put(key, value) != null) syncConflict("sync_alias_conflict", "跨端标识重复，需重新核对")
        actualKeys[key] = id
        if (type in setOf("event", "batch") && value.pulls() > 0) value.catalogPoolId?.let { countedPools.add(it) }
    }

    init {
        add("baseline", "baseline", SyncValue(count = doc.baseline))
        val events = doc.events.sortedBy { it.sortOrder }.groupBy { it.poolId }
        val pools = doc.pools.associateBy { it.poolId }
        val slots = directory.pools.mapValues { (_, pool) -> pool.upAgents.associateBy { it.id } }
        doc.pools.groupBy { it.catalogId() }.forEach { (catalogId, matching) ->
            matching.forEach { pool ->
                val id = catalogId ?: "?:" + pool.poolId
                val definition = directory.pools[id]
                val problem = when {
                    catalogId == null || definition == null || definition.game != doc.game -> "pool_unmapped"
                    matching.size > 1 -> "pool_ambiguous"
                    definition.hidden || !definition.enabled -> "pool_disabled"
                    pool.wishAgentIds.isNotEmpty() && !definition.allowCustomUp -> "wish_unavailable"
                    pool.cumulativeChoices().isNotEmpty() && !definition.allowCumulativeChoice -> "choice_unavailable"
                    (pool.wishAgentIds + pool.cumulativeChoices()).any { directory.rarities[it] != 5 } -> "agent_unmapped"
                    else -> null
                }
                if (problem != null) blocked[id] = problem
                names[id] = definition?.name ?: pool.snapshot.name
                poolKeys[id] = pool.poolId
                val live = events[pool.poolId].orEmpty().filter { it.deletedAt == null }
                val order = live.map { resolve("event", it.eventId) }
                val lastGold = live.lastOrNull { it.agentSnapshot.rarity == 5 }?.let { resolve("event", it.eventId) }
                if (matching.size == 1) {
                    add("progress", id, SyncValue(id, count = pool.progress, lastGoldId = lastGold))
                    add("order", id, SyncValue(id, ids = order))
                    add("wish", id, SyncValue(id, ids = pool.wishAgentIds))
                    add("choice", id, SyncValue(id, ids = pool.cumulativeChoices()))
                }
            }
        }
        doc.batches.forEach {
            val pool = pools.getValue(it.poolId)
            val id = pool.catalogId() ?: "?:" + pool.poolId
            add("batch", it.batchId, SyncValue(id, count = it.totalPullCount, deleted = it.deletedAt != null))
        }
        events.values.flatten().forEach { event ->
            val pool = pools.getValue(event.poolId)
            val id = pool.catalogId() ?: "?:" + pool.poolId
            val agent = event.agentSnapshot
            eventNames[resolve("event", event.eventId)] = agent.name
            val slot = slots[id]?.get(agent.agentId)
            val rarity = if (slot != null && slot.operatorId == null) 5 else directory.rarities[slot?.operatorId ?: agent.agentId]
            when {
                event.poolSnapshot.catalogPoolId != pool.snapshot.catalogPoolId -> blocked[id] = "event_pool_mismatch"
                slot?.active == false -> blocked[id] = "slot_retired"
                agent.temporary || rarity != agent.rarity -> blocked[id] = "agent_unmapped"
            }
            add(
                "event", event.eventId,
                SyncValue(
                    id, agent.agentId, agent.rarity, event.pullSpan, event.upStatus, event.acquiredDate?.toString(),
                    event.note, event.batchId?.let { resolve("batch", it) }, event.deletedAt != null,
                ),
            )
        }
    }
}

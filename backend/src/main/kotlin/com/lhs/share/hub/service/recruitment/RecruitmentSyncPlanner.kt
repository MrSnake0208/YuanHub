package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase

internal data class SyncRow(
    val type: String,
    val key: String,
    val localKey: String?,
    val status: String,
    val base: SyncValue?,
    val local: SyncValue?,
    val hub: SyncValue?,
    val candidateId: String? = null,
    val localAgentName: String? = null,
    val hubAgentName: String? = null,
) {
    fun source(upload: Boolean) = if (upload) local else hub
    fun target(upload: Boolean) = if (upload) hub else local
    fun delta(upload: Boolean): Long {
        val value = source(upload) ?: return 0
        return value.pulls() - (target(upload)?.pulls() ?: 0)
    }

    fun structural() = when (type) {
        "event" -> local == null || hub == null || local.deleted != hub.deleted || local.batchId != null ||
            hub.batchId != null || local.pullSpan != hub.pullSpan || local.rarity != hub.rarity
        else -> type in setOf("batch", "order", "progress")
    }
}

internal data class SyncOption(val optionId: String, val action: String, val direction: String?)
internal data class SyncGroup(
    val groupId: String,
    val catalogPoolId: String?,
    val poolName: String?,
    val localPoolId: String?,
    val hubPoolId: String?,
    val status: String,
    val risks: List<String>,
    val rows: List<SyncRow>,
    val options: List<SyncOption>,
    val selectedId: String?,
    val delta: Long?,
    val actions: List<String> = emptyList(),
    val resultOrder: List<String>? = null,
    val resultProgress: Long? = null,
)
internal data class SyncPlan(
    val before: Long,
    val after: Long,
    val localTotal: Long,
    val hubTotal: Long,
    val pendingCounts: Map<String, Int>,
    val groups: List<SyncGroup>,
    val normalizedDocument: RecruitmentExchangeDocument? = null,
    val legacyHints: List<LegacyHint> = emptyList(),
)

internal class RecruitmentSyncPlanner(private val mapper: ObjectMapper, private val extended: Boolean = true) {
    fun plan(
        snapshot: SyncSnapshot,
        remote: RecruitmentExchangeDocument,
        bases: List<RecruitmentSyncBase>,
        directory: SyncDirectory,
    ): SyncPlan {
        val input = snapshot.input
        val localTotal = exchangeTotal(snapshot.document)
        val hubTotal = exchangeTotal(remote)
        if (input.direction == "normalize") {
            val option = SyncOption(syncId(input.localDigest, "normalize"), "normalize", "normalize")
            if (input.selectionIds.any { it != option.optionId }) throw recruitmentInvalid("未知转换选项")
            val group = SyncGroup(
                syncId(input.localDigest, "conversion"), null, null, null, null, "normalize", emptyList(), emptyList(),
                listOf(option), input.selectionIds.singleOrNull(), 0,
            )
            return SyncPlan(
                localTotal, localTotal, localTotal, hubTotal, mapOf("normalize" to 1), listOf(group),
                snapshot.document, snapshot.legacyHints,
            )
        }
        val upload = input.direction == "upload"
        val aliases = bases.filter { it.objectType in setOf("event", "batch") }.associate {
            SyncKey(it.objectType, it.localKey) to it.objectKey
        }
        if (aliases.size != bases.count { it.objectType in setOf("event", "batch") }) {
            syncConflict("sync_alias_conflict", "一个本机标识不能对应多条网页记录")
        }
        val common = bases.filterNot { it.aliasOnly }.associate {
            SyncKey(it.objectType, it.objectKey) to mapper.readValue(it.commonJson, SyncValue::class.java)
        }
        val mappedKeys = bases.mapTo(mutableSetOf()) { SyncKey(it.objectType, it.objectKey) }
        val local = SyncFacts(snapshot.document, directory, aliases)
        val hub = SyncFacts(remote, directory)
        val blocked = (local.blocked + hub.blocked).toMutableMap()
        val candidates = duplicates(input.localArchiveId, local, hub, common)
        val rows = linkedMapOf<Pair<String?, String>, MutableList<SyncRow>>()
        val equalTails = mutableMapOf<String, SyncRow>()
        for (key in (local.values.keys + hub.values.keys + common.keys).sortedWith(compareBy({ it.type }, { it.id }))) {
            val l = local.values[key]
            val h = hub.values[key]
            val b = common[key]
            val poolIds = listOfNotNull(l?.catalogPoolId, h?.catalogPoolId, b?.catalogPoolId).distinct()
            if (poolIds.size > 1) poolIds.forEach { blocked[it] = "identity_pool_mismatch" }
            val pool = poolIds.firstOrNull()
            val candidate = candidates[key]
            val status = when {
                candidate != null -> "possible_duplicate"
                l == h && l != null -> "equal"
                (key in mappedKeys || key in aliases) && (l == null || h == null) -> "missing"
                l == null && h?.deleted == true || h == null && l?.deleted == true -> "unshared_tombstone"
                l == null -> "hub_only"
                h == null -> "local_only"
                b == h -> "local_changed"
                b == l -> "hub_changed"
                l.deleted != h.deleted -> "delete_conflict"
                else -> "conflict"
            }
            val row = SyncRow(
                key.type, key.id, local.actualKeys[key], status, b, l, h, candidate,
                if (key.type == "event") local.eventNames[key.id] else null,
                if (key.type == "event") hub.eventNames[key.id] else null,
            )
            if (status == "equal") {
                if (key.type == "progress" && pool != null) equalTails[pool] = row
                continue
            }
            // An empty setting on a pool absent from the other side carries no editable fact.
            if (b == null && blocked[pool] == null && (l == null || h == null) &&
                (key.type in setOf("order", "wish", "choice") && (l ?: h)?.ids.isNullOrEmpty() ||
                    key.type == "progress" && (l ?: h)?.count == null && (l ?: h)?.lastGoldId == null)
            ) continue
            val dependency = if (row.structural() && status != "unshared_tombstone") "history" else "${key.type}:${key.id}"
            rows.getOrPut(pool to dependency) { mutableListOf() }.add(row)
        }
        val selected = input.selectionIds.toMutableSet()
        val groups = rows.map { (key, members) ->
            val (pool, dependency) = key
            if (dependency == "history" && members.any { it.type == "event" && (it.local?.rarity == 5 || it.hub?.rarity == 5) }) {
                equalTails[pool]?.let { members.add(it) }
            }
            group(input, pool, dependency, local, hub, members, blocked[pool], selected)
        }
        if (selected.isNotEmpty()) throw recruitmentInvalid("选项不属于本计划或方向不匹配")
        val before = if (upload) hubTotal else localTotal
        val after = before + groups.sumOf { group ->
            val selectedAction = group.options.firstOrNull { it.optionId == group.selectedId }?.action
            if (selectedAction == null || selectedAction in setOf("defer", "same")) 0L else group.delta ?: 0L
        }
        if (after < 0) throw recruitmentInvalid("计划总抽数不正确")
        return SyncPlan(before, after, localTotal, hubTotal, groups.groupingBy { it.status }.eachCount(), groups)
    }

    private fun group(
        input: SyncInput,
        pool: String?,
        dependency: String,
        local: SyncFacts,
        hub: SyncFacts,
        rows: List<SyncRow>,
        blocked: String?,
        selected: MutableSet<String>,
    ): SyncGroup {
        val upload = input.direction == "upload"
        val id = syncId(input.pairId!!, pool.orEmpty(), dependency)
        val risks = linkedSetOf<String>()
        blocked?.let { risks.add(it) }
        val localChanges = rows.any { it.status in setOf("local_only", "local_changed") }
        val hubChanges = rows.any { it.status in setOf("hub_only", "hub_changed") }
        val duplicate = rows.any { it.status == "possible_duplicate" }
        val bothGold = rows.any { it.type == "event" && it.hub == null && it.local?.rarity == 5 && it.local.deleted == false } &&
            rows.any { it.type == "event" && it.local == null && it.hub?.rarity == 5 && it.hub.deleted == false }
        if (bothGold) risks.add("both_gold")
        rows.filter { it.status in setOf("missing", "delete_conflict", "possible_duplicate", "unshared_tombstone") }
            .forEach { risks.add(it.status) }
        if (rows.any { it.type == "progress" && it.source(upload)?.count == null && it.target(upload)?.count != null }) {
            risks.add("unknown_progress")
        }
        if (rows.any { it.type == "event" && it.source(upload)?.rarity == 5 && it.source(upload)?.pullSpan == null }) {
            risks.add("unknown_span")
        }
        if (rows.any { it.source(upload)?.deleted == true && it.target(upload)?.deleted == false }) risks.add("delete")
        if (rows.any { it.source(upload)?.deleted == false && it.target(upload)?.deleted == true }) risks.add("restore")
        val target = if (upload) hub else local
        val overlap = rows.any { it.type in setOf("event", "batch") && it.delta(upload) > 0 } &&
            (target.values[SyncKey("baseline", "baseline")]?.count != 0L || pool in target.countedPools ||
                rows.any { it.type == "batch" } && rows.any { it.type == "event" && it.source(upload)?.batchId == null })
        if (overlap) risks.add("count_overlap")
        val reverseDeletion = extended && rows.any {
            it.source(upload)?.deleted == false && it.target(upload)?.deleted == true &&
                it.status == (if (upload) "hub_changed" else "local_changed")
        }
        val conflict = localChanges && hubChanges || bothGold || reverseDeletion || rows.any { it.status in setOf("conflict", "delete_conflict") }
        val status = when {
            blocked != null || "missing" in risks -> "blocked"
            rows.all { it.status == "unshared_tombstone" } -> "retained"
            duplicate || conflict -> "conflict"
            if (upload) localChanges else hubChanges -> "proposed"
            else -> "pending"
        }
        fun option(action: String, direction: String?) = SyncOption(syncId(id, action), action, direction)
        val options = buildList {
            if (status == "proposed") add(option("apply", input.direction))
            if (status == "conflict") {
                add(option("use_local", "upload"))
                add(option("use_hub", "download"))
                if (duplicate || extended && bothGold) {
                    if (rows.none { it.type == "batch" } && rows.count { it.type == "event" } == 2 && rows.count { it.candidateId != null } == 2 &&
                        rows.filter { it.type == "event" }.all { it.local?.batchId == null && it.hub?.batchId == null }
                    ) {
                        add(option("same", input.direction))
                    }
                    add(option("keep_both", input.direction))
                    if (extended && bothGold) add(option("keep_target_last", input.direction))
                }
            }
            add(option("defer", null))
        }
        val choices = options.filter { it.optionId in selected }
        if (choices.size > 1 || choices.any { it.direction != null && it.direction != input.direction }) {
            throw recruitmentInvalid("每组只能选择一个当前方向的选项")
        }
        val choice = choices.singleOrNull()?.optionId
        val selectedAction = choices.singleOrNull()?.action
        if (choice != null) selected.remove(choice)
        val localPool = local.poolKeys[pool]
        val hubPool = hub.poolKeys[pool]
        fun allocate(side: String) = pool?.let { syncId(input.pairId, side, it) }
        return SyncGroup(
            id, pool?.takeUnless { it.startsWith("?:") }, local.names[pool] ?: hub.names[pool],
            localPool ?: if (!upload && blocked == null) allocate("local") else null,
            hubPool ?: if (upload && blocked == null) allocate("hub") else null,
            status, risks.toList(), rows, options, choice,
            when {
                status !in setOf("proposed", "conflict") -> null
                selectedAction == "same" -> 0L
                selectedAction == "keep_target_last" -> rows.filter { it.type != "progress" }.sumOf { it.delta(upload) }
                else -> rows.sumOf { it.delta(upload) }
            },
        )
    }

    // Candidate evidence only. Never collapse different event IDs, even for identical values.
    private fun duplicates(
        archive: String,
        local: SyncFacts,
        hub: SyncFacts,
        base: Map<SyncKey, SyncValue>,
    ): Map<SyncKey, String> {
        val result = mutableMapOf<SyncKey, String>()
        val byFact = mutableMapOf<Triple<String?, String?, Long?>, String>()
        for ((key, v) in hub.values) {
            if (key.type == "event" && v.deleted == false && key !in local.values && key !in base) {
                byFact.putIfAbsent(Triple(v.catalogPoolId, v.agentId, v.pullSpan), key.id)
            }
        }
        val indices = mutableMapOf<Triple<String?, String?, Long?>, Int>()
        for ((key, v) in local.values) {
            if (key.type != "event" || v.deleted != false || key in base || key in hub.values) continue
            val fact = Triple(v.catalogPoolId, v.agentId, v.pullSpan)
            val n = indices.merge(fact, 1, Int::plus)
            val oldPool = syncId(archive, v.catalogPoolId.orEmpty())
            val old = syncId(oldPool, v.agentId.orEmpty(), v.pullSpan.toString(), n.toString())
            val historical = SyncKey("event", old)
            val other = if (historical !in base && historical !in local.values && hub.values[historical]?.deleted == false &&
                hub.values[historical]?.catalogPoolId == v.catalogPoolId
            ) {
                old
            } else byFact[fact] ?: continue
            result[key] = other
            result[SyncKey("event", other)] = key.id
        }
        return result
    }
}

package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ArrayNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase

internal data class SyncCandidate(val document: String, val bases: List<RecruitmentSyncBase>, val groupIds: List<String>) {
    val digest = syncDigest(document)
}

internal fun SyncGroup.selection() = options.singleOrNull { it.optionId == selectedId }?.action

/** A candidate is rebuilt from the frozen phone JSON both at preview and at commit. No database access. */
internal class RecruitmentSyncCandidate(private val mapper: ObjectMapper) {
    private val validation = RecruitmentExchangeValidation(mapper)

    fun merged(snapshot: SyncSnapshot, merge: SyncMerge): SyncCandidate {
        val original = mapper.readTree(snapshot.raw) as ObjectNode
        val result = original.deepCopy().put("archive_revision", merge.after.archiveRevision)
        if (merge.before.baseline != merge.after.baseline) result.put("baseline", merge.after.baseline)
        val before = mapper.valueToTree<ObjectNode>(merge.before)
        val after = mapper.valueToTree<ObjectNode>(merge.after)
        // Overlay only the fields whose typed values changed. Preserve omitted optional fields and raw snapshots.
        for (array in listOf("pools", "events", "batches")) {
            val old = before.withArray(array)
            val output = result.withArray(array)
            after.withArray(array).forEachIndexed { index, value ->
                if (index >= old.size()) {
                    output.add(value)
                } else if (old[index] != value) {
                    val node = output[index] as ObjectNode
                    value.fieldNames().forEachRemaining { field ->
                        if (old[index].get(field) != value.get(field)) node.set<JsonNode>(field, value.get(field))
                    }
                }
            }
        }
        val json = mapper.writeValueAsString(result)
        syncSize(json.toByteArray().size)
        val decoded = mapper.readTree(json) as ObjectNode
        if (validation.read(decoded) != merge.after) throw recruitmentInvalid("候选档与确认的变更不符")
        verifyUnselected(original, decoded, merge.groups)
        return SyncCandidate(json, merge.bases, merge.groups.map { it.groupId })
    }

    fun build(
        snapshot: SyncSnapshot,
        remote: RecruitmentExchangeDocument,
        plan: SyncPlan,
        directory: SyncDirectory,
        bases: List<RecruitmentSyncBase>,
    ): SyncCandidate? {
        if (snapshot.input.direction == "upload") return null
        val groups = plan.groups.filter { it.selection() != null && it.selection() != "defer" }
        if (groups.isEmpty()) return null
        val groupIds = groups.map { it.groupId }
        plan.normalizedDocument?.let {
            val json = mapper.writeValueAsString(it)
            if (validation.read(mapper.readTree(json)) != it) throw recruitmentInvalid("转换结果无法完整保存")
            return SyncCandidate(json, emptyList(), groupIds)
        }
        // B3 fallback when extended actions are switched off.
        if (groups.any { group ->
                group.selection() !in setOf("apply", "use_hub", "keep_both") ||
                    group.risks.any { it in setOf("delete", "restore", "delete_conflict", "unknown_progress") } ||
                    ("possible_duplicate" in group.risks && group.selection() != "keep_both")
            }
        ) return null
        val local = snapshot.document
        if (local.archiveRevision >= Long.MAX_VALUE - 1) throw recruitmentInvalid("本机招募版本超限")
        val original = mapper.readTree(snapshot.raw) as ObjectNode
        val result = original.deepCopy().put("archive_revision", local.archiveRevision + 1)
        val pools = result.withArray("pools")
        val events = result.withArray("events")
        val batches = result.withArray("batches")
        val localPools = pools.index("pool_id").toMutableMap()
        val localEvents = events.index("event_id")
        val localBatches = batches.index("batch_id")
        val hubPools = remote.pools.associateBy { it.poolId }
        val hubBatches = remote.batches.associateBy { it.batchId }
        val alias = bases.filter { it.objectType == "event" || it.objectType == "batch" }
        val localIds = alias.associate { SyncKey(it.objectType, it.objectKey) to it.localKey }
        val remoteIds = alias.associate { SyncKey(it.objectType, it.localKey) to it.objectKey }
        val approved = linkedMapOf<SyncKey, SyncRow>()
        val targetPools = mutableMapOf<String, String>()
        for (group in groups) {
            val poolId = group.localPoolId
            if (poolId != null) {
                val catalog = group.catalogPoolId ?: return null
                val hubPool = hubPools[group.hubPoolId] ?: return null
                if (hubPool.catalogId() != catalog) return null
                targetPools[catalog] = poolId
                if (poolId !in localPools) {
                    val newPool = hubPool.copy(
                        poolId = poolId, progress = null, wishAgentIds = emptyList(),
                        cumulativeChoiceAgentId = null, cumulativeChoiceAgentIds = emptyList(),
                    )
                    val node = mapper.valueToTree<ObjectNode>(newPool)
                    pools.add(node)
                    localPools[poolId] = node
                }
            }
            for (row in group.rows) {
                val value = row.hub ?: continue // A phone-only object is never removed by absence.
                val key = SyncKey(row.type, row.key)
                approved[key] = row
                if (row.type == "baseline") {
                    result.put("baseline", value.count ?: return null)
                    continue
                }
                if (poolId == null) return null
                val pool = localPools[poolId] ?: return null
                when (row.type) {
                    "progress" -> pool.put("progress", value.count)
                    "wish" -> pool.set<JsonNode>("wish_agent_ids", mapper.valueToTree(value.ids))
                    "choice" -> {
                        pool.put("cumulative_choice_agent_id", value.ids?.firstOrNull())
                        pool.set<JsonNode>("cumulative_choice_agent_ids", mapper.valueToTree(value.ids))
                    }
                    "batch" -> {
                        val batch = hubBatches[row.key] ?: return null
                        val id = localIds[key] ?: row.key
                        val old = localBatches[id]
                        if (old == null) {
                            if (batch.deletedAt != null) return null
                            batches.add(mapper.valueToTree<JsonNode>(batch.copy(batchId = id, poolId = poolId)))
                        } else {
                            if (row.localKey != id || old.path("pool_id").asText() != poolId) return null
                            old.put("total_pull_count", batch.totalPullCount)
                        }
                    }
                    "event", "order" -> Unit
                    else -> return null
                }
            }
        }
        var order = local.events.maxOfOrNull { it.sortOrder } ?: 0L
        for (event in remote.events.sortedBy { it.sortOrder }) {
            val key = SyncKey("event", event.eventId)
            val row = approved[key] ?: continue
            val id = localIds[key] ?: event.eventId
            val pool = targetPools[row.hub?.catalogPoolId] ?: return null
            val batch = event.batchId?.let { localIds[SyncKey("batch", it)] ?: it }
            val old = localEvents[id]
            if (old == null) {
                if (event.deletedAt != null) return null
                val next = event.copy(eventId = id, poolId = pool, batchId = batch, sortOrder = ++order)
                events.add(mapper.valueToTree<JsonNode>(next))
            } else {
                if (row.localKey != id || old.path("pool_id").asText() != pool || event.deletedAt != null) return null
                old.put("pull_span", event.pullSpan).put("up_status", event.upStatus).put("note", event.note)
                    .put("acquired_date", event.acquiredDate?.toString()).put("batch_id", batch)
                old.set<JsonNode>("agent_snapshot", mapper.valueToTree(event.agentSnapshot))
            }
        }
        val json = mapper.writeValueAsString(result)
        syncSize(json.toByteArray().size)
        val decoded = mapper.readTree(json) as ObjectNode
        val checked = validation.read(decoded)
        if (exchangeTotal(checked) != plan.after) throw recruitmentInvalid("候选总抽与确认计划不符")
        val facts = SyncFacts(checked, directory, remoteIds)
        val delta = mutableListOf<RecruitmentSyncBase>()
        val pair = checkNotNull(snapshot.input.pairId)
        for ((key, row) in approved) {
            val actual = facts.values[key] ?: return null
            if (actual.catalogPoolId in facts.blocked) return null
            if (actual != row.hub) {
                // The merged order may include private phone rows. Never acknowledge it as a common order.
                if (key.type != "order") return null
                val shared = row.hub?.ids.orEmpty().toSet()
                if (actual.ids.orEmpty().filter { it in shared } != row.hub?.ids) return null
                continue
            }
            delta.add(
                RecruitmentSyncBase(
                    syncId(pair, key.type, key.id), pair, key.type, key.id, facts.actualKeys.getValue(key),
                    mapper.writeValueAsString(actual),
                ),
            )
        }
        if (delta.isEmpty()) return null
        verifyUnselected(original, decoded, groups)
        val next = bases.associateBy { SyncKey(it.objectType, it.objectKey) }.toMutableMap()
        delta.forEach { next[SyncKey(it.objectType, it.objectKey)] = it }
        if (next.size > 42001) throw recruitmentInvalid("共同基线超过对象上限")
        syncSize(next.values.sumOf { it.commonJson.toByteArray().size })
        return SyncCandidate(json, delta, groupIds)
    }

    private fun ArrayNode.index(field: String) = associate { it.path(field).asText() to (it as ObjectNode) }

    /** Compare serialized output independently of the builder's mutable nodes, including optional and null fields. */
    private fun verifyUnselected(before: ObjectNode, after: ObjectNode, groups: List<SyncGroup>) {
        fun unchanged(condition: Boolean) {
            if (!condition) throw recruitmentInvalid("候选档改动超出玩家选择")
        }
        val approved = groups.flatMap { it.rows }.filter { it.hub != null }
        val ordered = groups.filter { it.resultOrder != null && it.selection() != "same" }.mapNotNull { it.localPoolId }.toSet()
        val poolFields = mutableMapOf<String, MutableSet<String>>()
        for (group in groups) {
            val pool = group.localPoolId ?: continue
            val fields = poolFields.getOrPut(pool) { mutableSetOf() }
            for (row in group.rows) {
                if (row.hub == null) continue
                when (row.type) {
                    "progress" -> fields.add("progress")
                    "wish" -> fields.add("wish_agent_ids")
                    "choice" -> fields.addAll(listOf("cumulative_choice_agent_id", "cumulative_choice_agent_ids"))
                }
            }
        }
        val changed = mutableSetOf("archive_revision", "events", "batches", "pools")
        if (approved.any { it.type == "baseline" }) changed.add("baseline")
        unchanged(before.deepCopy().without<ObjectNode>(changed) == after.deepCopy().without<ObjectNode>(changed))
        for ((type, array) in listOf("pool" to "pools", "event" to "events", "batch" to "batches")) {
            val idField = "${type}_id"
            val original = before.withArray(array)
            val output = after.withArray(array)
            val permitted = approved.filter { it.type == type }.mapTo(mutableSetOf()) { it.localKey ?: it.key }
            unchanged(output.size() >= original.size())
            output.forEachIndexed { index, node ->
                val id = node.path(idField).asText()
                if (index >= original.size()) {
                    if (type == "pool") {
                        val fields = poolFields[id] ?: throw recruitmentInvalid("候选档包含未选卡池")
                        unchanged("progress" in fields || node.path("progress").isNull)
                        unchanged("wish_agent_ids" in fields || node.path("wish_agent_ids").isEmpty)
                        unchanged("cumulative_choice_agent_ids" in fields || node.path("cumulative_choice_agent_ids").isEmpty)
                    } else {
                        unchanged(id in permitted)
                    }
                } else {
                    val old = original[index] as ObjectNode
                    unchanged(id == old.path(idField).asText())
                    if (type == "pool") {
                        val fields = poolFields[id].orEmpty()
                        unchanged(old.deepCopy().without<ObjectNode>(fields) == (node as ObjectNode).deepCopy().without<ObjectNode>(fields))
                    } else {
                        val editable = mutableSetOf<String>()
                        if (type == "event" && old.path("pool_id").asText() in ordered) editable.add("sort_order")
                        if (id in permitted) {
                            editable.addAll(listOf("deleted_at", "deleted_revision"))
                            if (type == "event") {
                                editable.addAll(listOf("pull_span", "up_status", "note", "acquired_date", "batch_id", "agent_snapshot", "updated_at"))
                            } else editable.add("total_pull_count")
                        }
                        unchanged(old.deepCopy().without<ObjectNode>(editable) == (node as ObjectNode).deepCopy().without<ObjectNode>(editable))
                    }
                }
            }
        }
    }
}

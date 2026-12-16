package com.lhs.share.hub.service.star

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.IntNode
import com.fasterxml.jackson.databind.node.NullNode
import com.lhs.share.hub.controller.star.request.StarInventoryEntryRequest
import com.lhs.share.hub.controller.star.request.StarSlotRestoreRequest
import com.lhs.share.hub.controller.star.request.StarStatePatchRequest
import com.lhs.share.hub.controller.star.request.StarStateRebuildRequest
import com.lhs.share.hub.controller.star.request.StarStateRestoreRequest
import com.lhs.share.hub.controller.star.request.StarWorkspaceBagRequest
import com.lhs.share.hub.controller.star.request.StarWorkspaceExperienceRequest
import com.lhs.share.hub.controller.star.response.StarLoadoutCurrentResponse
import com.lhs.share.hub.controller.star.response.StarRecoveryPointResponse
import com.lhs.share.hub.controller.star.response.StarRecoverySummary
import com.lhs.share.hub.controller.star.response.StarStateCommandResponse
import com.lhs.share.hub.controller.star.response.StarStateCurrentResponse
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepository
import com.lhs.share.hub.repository.StarPlanInheritancePendingRepository
import com.lhs.share.hub.repository.StarRecoveryPointRepository
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.entity.StarLoadoutCurrent
import com.lhs.share.hub.repository.entity.StarLoadoutSlots
import com.lhs.share.hub.repository.entity.StarOperatorLoadout
import com.lhs.share.hub.repository.entity.StarRecoveryPoint
import com.lhs.share.hub.repository.entity.StarStateBag
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.repository.entity.StarStateExperience
import com.lhs.share.hub.repository.entity.StarStatePlanTarget
import com.lhs.share.hub.repository.entity.StarStateSnapshot
import com.lhs.share.hub.repository.entity.StarWearAssignment
import com.lhs.share.hub.repository.entity.snapshot
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.util.UUID

@Service
class StarStateService(
    private val states: StarStateCurrentRepository,
    private val recoveryPoints: StarRecoveryPointRepository,
    private val pendingInheritance: StarPlanInheritancePendingRepository,
    private val loadouts: StarLoadoutCurrentRepository,
    private val operators: OperatorCurrentRepository,
    private val accounts: SubAccountService,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
    private val catalogs: OperatorCatalogRepository,
    private val accountEvents: AccountEventService? = null,
) {
    fun current(userId: String, accountId: String): StarStateCurrentResponse {
        accounts.requireAccount(userId, accountId)
        return states.findByUserIdAndAccountId(userId, accountId)
            ?.let(StarStateCurrentResponse::of) ?: StarStateCurrentResponse.empty(accountId)
    }

    fun patch(
        userId: String,
        accountId: String,
        request: StarStatePatchRequest,
        expectedLoadoutRevision: Long? = request.expectedLoadoutRevision,
        recoveryReason: String? = null,
    ): StarStateCommandResponse = patch(
        userId,
        accountId,
        request.expectedGeneration,
        request.expectedRevision,
        expectedLoadoutRevision,
        recoveryReason,
        request.restoreSlots,
    ) { current ->
        val incomingIds = request.inventory?.map { it.instanceId }?.toSet().orEmpty()
        val removedIds = current?.inventory.orEmpty().map { it.instanceId }.toSet() - incomingIds
        normalize(
            request.inventory,
            request.planTargets?.filterKeys { it !in removedIds },
            request.experience,
            request.bag,
            current?.inventory.orEmpty(),
        )
    }

    fun patchInventory(
        userId: String,
        accountId: String,
        expectedGeneration: Long,
        expectedRevision: Long,
        operations: List<StarInventoryOperation>,
    ): StarStateCurrentResponse = patch(userId, accountId, expectedGeneration, expectedRevision) { current ->
        val snapshot = current?.snapshot() ?: emptySnapshot()
        val inventory = snapshot.inventory.associateByTo(mutableMapOf(), StarStateEntry::instanceId)
        val targets = snapshot.planTargets.associateByTo(mutableMapOf(), StarStatePlanTarget::instanceId)
        for (op in operations) {
            when (op) {
                is StarInventoryOperation.Add -> {
                    val entry = normalizeEntry(op.entry, null)
                    if (inventory.putIfAbsent(entry.instanceId, entry) != null) throw invalid("instance_id must be unique")
                    if (inventory.size > 1000) throw invalid("inventory exceeds 1000 entries")
                }
                is StarInventoryOperation.Update -> {
                    val id = op.instanceId
                    val old = inventory[id] ?: throw invalid("instance_id not found in current inventory: $id")
                    val entry = normalizeEntry(
                        StarInventoryEntryRequest(
                            id,
                            op.kind ?: old.kind,
                            op.name ?: old.name,
                            op.quality ?: old.quality,
                            op.level ?: old.level,
                            op.breakthroughStage ?: old.breakthroughStage?.let(::IntNode) ?: NullNode.instance,
                        ),
                        old,
                    )
                    requireUnchangedKind(old, entry)
                    inventory[id] = entry
                    targets[id]?.let { target ->
                        // The web editor clamps the target to the quality cap and removes completed targets.
                        val active = StarBreakthroughRules.activeTargets(listOf(entry), listOf(target)).singleOrNull()
                        if (active == null) targets.remove(id) else targets[id] = active
                    }
                }
                is StarInventoryOperation.Remove -> {
                    if (inventory.remove(op.instanceId) == null) {
                        throw invalid("instance_id not found in current inventory: ${op.instanceId}")
                    }
                    targets.remove(op.instanceId)
                }
            }
        }
        snapshot.copy(inventory = inventory.values.sortedBy { it.instanceId }, planTargets = targets.values.sortedBy { it.instanceId })
    }.state

    private fun patch(
        userId: String,
        accountId: String,
        generation: Long?,
        revision: Long?,
        expectedLoadoutRevision: Long? = null,
        recoveryReason: String? = null,
        restoreSlots: List<StarSlotRestoreRequest> = emptyList(),
        prepare: (StarStateCurrent?) -> StarStateSnapshot,
    ): StarStateCommandResponse {
        val account = accounts.requireAccount(userId, accountId)
        val expectedGeneration = nonNegative(generation, "expected_generation")
        val expectedRevision = nonNegative(revision, "expected_revision")
        return starCasConflictBoundary({ throw currentConflict(userId, accountId, expectedGeneration) }) {
            requireNotNull(
                transactions.execute {
                    val current = states.findByUserIdAndAccountId(userId, accountId)
                    checkVersion(current, expectedGeneration, expectedRevision)
                    val currentLoadout = loadouts.findByUserIdAndAccountId(userId, accountId)
                    if (expectedLoadoutRevision != null && expectedLoadoutRevision != (currentLoadout?.revision ?: 0L)) {
                        throw InventoryApiException(HttpStatus.CONFLICT, "star_loadout_conflict", "佩戴关系已变化，请重新核对")
                    }
                    val next = prepare(current).let { if (current == null) it.copy(shareGameSince = account.gameChangedAt) else it }
                    val oldInventory = current?.inventory.orEmpty().associateBy(StarStateEntry::instanceId)
                    if (restoreSlots.any { it.instanceId in oldInventory }) throw loadoutConflict()
                    next.inventory.forEach { entry -> oldInventory[entry.instanceId]?.let { requireUnchangedKind(it, entry) } }
                    val nextInventory = next.inventory.associateBy(StarStateEntry::instanceId)
                    val worn = wearAssignments(currentLoadout?.loadouts.orEmpty(), oldInventory)
                    val undo = currentLoadout?.takeIf { it.generation == expectedGeneration }?.removedForUndo.orEmpty().toSet()
                    val renamed = changedWearNames(currentLoadout?.loadouts.orEmpty(), oldInventory, nextInventory)
                    val restored = restoreSlots.mapNotNull { slot ->
                        nextInventory[slot.instanceId]?.let { StarWearAssignment(slot.operatorId, slot.slot, it.instanceId, it.name) }
                    }
                    requireWearEligibility(account.game, renamed + restored.filterNot(undo::contains))
                    // The client may restore an old violation only if this exact assignment was removed on the server.
                    val removed = worn.filter { it.instanceId !in nextInventory && StarWearRestrictions.isRestricted(it.starName) }
                    val undoAfter = removed.ifEmpty { undo.filterNot { it.instanceId in nextInventory } }
                    val now = Instant.now()
                    val point = if (recoveryReason != null && current != null && current.snapshot() != next) {
                        checkpoint(userId, accountId, current, recoveryReason, null, now)
                    } else {
                        null
                    }
                    val saved = if (current?.snapshot() == next || current == null && next == emptySnapshot()) {
                        current
                    } else {
                        save(userId, accountId, expectedGeneration, expectedRevision, expectedGeneration, next, now)
                    }
                    val pruned = reconcileLoadout(userId, accountId, currentLoadout, next.inventory, now, restoreSlots, undoAfter)
                    StarStateCommandResponse(
                        stateResponse(saved, accountId),
                        loadoutResponse(pruned, accountId),
                        point?.let(StarRecoveryPointResponse::of),
                    )
                },
            )
        }
    }

    private fun requireUnchangedKind(old: StarStateEntry, entry: StarStateEntry) {
        if (old.kind != entry.kind) throw invalid("Changing a star's kind in place is not allowed; delete and create a new instance")
    }

    fun rebuild(userId: String, accountId: String, request: StarStateRebuildRequest): StarStateCommandResponse {
        val account = accounts.requireAccount(userId, accountId)
        val expectedGeneration = nonNegative(request.expectedGeneration, "expected_generation")
        val expectedRevision = nonNegative(request.expectedRevision, "expected_revision")
        val reason = request.reason ?: throw invalid("reason is required")
        if (reason !in setOf("pre_ocr_rebuild", "import_data_safety", "restore_local")) throw invalid("Unknown rebuild reason")
        val next = normalize(request.inventory, request.planTargets, request.experience, request.bag)
        if (reason == "pre_ocr_rebuild" && !request.planTargets.isNullOrEmpty()) throw invalid("OCR rebuild must clear plan targets")
        return starCasConflictBoundary({ throw currentConflict(userId, accountId, expectedGeneration) }) {
            requireNotNull(
                transactions.execute {
                    val current = states.findByUserIdAndAccountId(userId, accountId)
                    checkVersion(current, expectedGeneration, expectedRevision)
                    requireResolvedInheritance(userId, accountId)
                    val oldLoadout = loadouts.findByUserIdAndAccountId(userId, accountId)
                    if (reason == "pre_ocr_rebuild") {
                        val oldIds = current?.inventory.orEmpty().map { it.instanceId }.toSet()
                        if (next.inventory.any { it.instanceId in oldIds }) throw invalid("OCR rebuild requires new instance IDs")
                    }
                    val now = Instant.now()
                    val point = current?.let {
                        checkpoint(
                            userId,
                            accountId,
                            it,
                            if (reason ==
                                "restore_local"
                            ) {
                                "restore_safety"
                            } else {
                                reason
                            },
                            request.recoveryPointId,
                            now,
                        )
                    }
                    val existingLoadouts = oldLoadout?.loadouts.orEmpty()
                    val kept = if (reason == "restore_local") {
                        val game = accounts.requireAccount(userId, accountId).game
                        filterLoadouts(
                            existingLoadouts,
                            next.inventory,
                            operatorIds(userId, accountId, game),
                        ).also { kept ->
                            val oldInventory = current?.inventory.orEmpty().associateBy(StarStateEntry::instanceId)
                            val nextInventory = next.inventory.associateBy(StarStateEntry::instanceId)
                            requireWearEligibility(game, changedWearNames(kept.loadouts, oldInventory, nextInventory))
                        }
                    } else {
                        null
                    }
                    val submitted = request.inventory.orEmpty()
                    val wornStages = mutableMapOf<String, Int>()
                    val sameGame = current?.belongsToGame(account) == true
                    val inherited = if (reason == "pre_ocr_rebuild" && current != null && sameGame && oldLoadout?.generation == current.generation) {
                        val byId = next.inventory.associateBy { it.instanceId }
                        inheritOcrLoadouts(
                            existingLoadouts,
                            current.inventory,
                            // Storage is sorted by ID; allocate in submitted order instead.
                            submitted.map { byId.getValue(it.instanceId) },
                            operatorIds(userId, accountId, accounts.requireAccount(userId, accountId).game),
                        ) { old, newId -> StarBreakthroughRules.recordedStage(old)?.let { wornStages[newId] = it } }
                    } else {
                        emptyList()
                    }
                    val snapshot = if (reason != "restore_local" && current != null && sameGame) {
                        next.copy(inventory = inheritRebuildBreakthroughs(current.inventory, next.inventory, submitted, wornStages))
                    } else {
                        next
                    }
                    // 只为当前档案本次全新识别的库存建立归属，历史恢复不能自行取得公开资格。
                    val bound = if (reason == "pre_ocr_rebuild") snapshot.copy(shareGameSince = account.gameChangedAt) else snapshot
                    val saved = save(userId, accountId, expectedGeneration, expectedRevision, expectedGeneration + 1, bound, now)
                    val updatedLoadout = replaceLoadout(userId, accountId, expectedGeneration + 1, kept?.loadouts ?: inherited, now)
                    val summary = kept?.let {
                        StarRecoverySummary(
                            restoredOperators = it.loadouts.count { loadout -> loadout.slots.values().any { slot -> slot.second != null } },
                            restoredSlots = it.loadouts.sumOf { loadout -> loadout.slots.values().count { slot -> slot.second != null } },
                            skippedOperators = it.missingOperators.size,
                            skippedSlots = it.skippedOperatorSlots,
                            skippedOperatorIds = it.missingOperators,
                            skippedInvalidSlots = it.skippedInvalidSlots,
                            historicalLoadoutAvailable = false,
                        )
                    }
                    StarStateCommandResponse(
                        StarStateCurrentResponse.of(saved),
                        StarLoadoutCurrentResponse.of(updatedLoadout),
                        point?.let(StarRecoveryPointResponse::of),
                        summary,
                    )
                },
            )
        }
    }

    fun recoveryPoints(userId: String, accountId: String): List<StarRecoveryPointResponse> {
        accounts.requireAccount(userId, accountId)
        return recoveryPoints.findTop3ByUserIdAndAccountIdOrderByCreatedAtDescIdDesc(userId, accountId).map(StarRecoveryPointResponse::of)
    }

    fun restore(userId: String, accountId: String, pointId: String, request: StarStateRestoreRequest): StarStateCommandResponse {
        val account = accounts.requireAccount(userId, accountId)
        val expectedGeneration = nonNegative(request.expectedGeneration, "expected_generation")
        val expectedRevision = nonNegative(request.expectedRevision, "expected_revision")
        return starCasConflictBoundary({ throw currentConflict(userId, accountId, expectedGeneration) }) {
            requireNotNull(
                transactions.execute {
                    val current = states.findByUserIdAndAccountId(userId, accountId)
                    checkVersion(current, expectedGeneration, expectedRevision)
                    requireResolvedInheritance(userId, accountId)
                    val target = recoveryPoints.findByUserIdAndAccountIdAndRecoveryPointId(userId, accountId, pointId)
                        ?: throw InventoryApiException(HttpStatus.NOT_FOUND, "star_recovery_point_not_found", "Recovery point not found")
                    val now = Instant.now()
                    val safety = current?.let { checkpoint(userId, accountId, it, "restore_safety", null, now) }
                    val normalized = normalizeStored(target.state)
                    val saved = save(userId, accountId, expectedGeneration, expectedRevision, expectedGeneration + 1, normalized, now)
                    val currentLoadouts = loadouts.findByUserIdAndAccountId(userId, accountId)?.loadouts.orEmpty()
                    val source = target.loadouts ?: currentLoadouts
                    val restored = filterLoadouts(source, normalized.inventory, operatorIds(userId, accountId, account.game))
                    val newLoadout = replaceLoadout(userId, accountId, expectedGeneration + 1, restored.loadouts, now)
                    val summary = StarRecoverySummary(
                        restoredOperators = restored.loadouts.count { it.slots.values().any { slot -> slot.second != null } },
                        restoredSlots = restored.loadouts.sumOf { it.slots.values().count { slot -> slot.second != null } },
                        skippedOperators = restored.missingOperators.size,
                        skippedSlots = restored.skippedOperatorSlots,
                        skippedOperatorIds = restored.missingOperators,
                        skippedInvalidSlots = restored.skippedInvalidSlots,
                        historicalLoadoutAvailable = target.loadouts != null,
                    )
                    StarStateCommandResponse(
                        StarStateCurrentResponse.of(saved),
                        StarLoadoutCurrentResponse.of(newLoadout),
                        safety?.let(StarRecoveryPointResponse::of),
                        summary,
                    )
                },
            )
        }
    }

    // Read in the same transaction as the generation CAS write. A competing scan
    // creates its pending slot atomically with that state write, so it cannot slip past this guard.
    private fun requireResolvedInheritance(userId: String, accountId: String) {
        if (pendingInheritance.findByUserIdAndAccountId(userId, accountId)?.let { it.resolution == null } == true) {
            throw InventoryApiException(HttpStatus.CONFLICT, "star_plan_inheritance_pending", "旧养成计划仍待继承，请先继承或明确放弃，再替换或恢复背包")
        }
    }

    internal fun operatorIds(userId: String, accountId: String, game: String): Set<String> {
        val records = operators.findByUserIdAndAccountIdOrderByUpdatedAtDesc(userId, accountId)
        val generic = records.filter { it.game in setOf("*", "universal") }.flatMap { it.entries.keys }
        val specific = records.filter { it.game == game }.flatMap { it.entries.keys }
        return (generic + specific).toSet()
    }

    internal fun requireWearEligibility(game: String, assignments: List<StarWearAssignment>) {
        val restricted = assignments.filter { StarWearRestrictions.isRestricted(it.starName) }
        if (restricted.isEmpty()) return
        val profiles = catalogs.findAllByOperatorIdIn(restricted.map { it.operatorId }.toSet())
            .filter { game in it.games }.associateBy { it.operatorId }
        for ((operatorId, slot, _, starName) in restricted) {
            val profile = profiles[operatorId]
            val reason = StarWearRestrictions.rejection(starName, profile) ?: continue
            val slotLabel = (if (slot.startsWith("main")) "主星" else "辅星") + slot.lastOrNull()
            throw InventoryApiException(
                HttpStatus.UNPROCESSABLE_ENTITY,
                "star_loadout_operator_restriction",
                "${profile?.name ?: operatorId}的$slotLabel「$starName」：$reason",
                entryId = operatorId,
                details = mapOf("slot" to slot, "star_name" to starName, "reason" to reason),
            )
        }
    }

    private fun wearAssignments(loadouts: List<StarOperatorLoadout>, inventory: Map<String, StarStateEntry>): List<StarWearAssignment> =
        loadouts.flatMap { loadout ->
            loadout.slots.values().mapNotNull { (slot, id) ->
                val star = id?.let(inventory::get) ?: return@mapNotNull null
                StarWearAssignment(loadout.operatorId, slot, star.instanceId, star.name)
            }
        }

    private fun changedWearNames(
        loadouts: List<StarOperatorLoadout>,
        previous: Map<String, StarStateEntry>,
        inventory: Map<String, StarStateEntry>,
    ): List<StarWearAssignment> = wearAssignments(loadouts, inventory).filter {
        previous[it.instanceId]?.name != it.starName
    }

    private fun reconcileLoadout(
        userId: String,
        accountId: String,
        current: StarLoadoutCurrent?,
        inventory: List<StarStateEntry>,
        now: Instant,
        restoreSlots: List<StarSlotRestoreRequest> = emptyList(),
        removedForUndo: List<StarWearAssignment>? = null,
    ): StarLoadoutCurrent? {
        if (current == null) {
            if (restoreSlots.isNotEmpty()) throw loadoutConflict()
            return null
        }
        val clean = filterLoadouts(
            current.loadouts,
            inventory,
            operatorIds(userId, accountId, accounts.requireAccount(userId, accountId).game),
            restoreSlots,
        ).loadouts
        if (clean == current.loadouts && (removedForUndo == null || removedForUndo == current.removedForUndo)) return current
        return loadouts.replaceForGeneration(
            userId,
            accountId,
            current.revision,
            states.findByUserIdAndAccountId(userId, accountId)?.generation ?: 0,
            clean,
            now,
            removedForUndo,
        )
            ?: throw loadoutConflict()
    }

    /** Called inside the operator mutation transaction after its Current entries change. */
    fun pruneForOperatorCurrentChange(userId: String, accountId: String) {
        val state = states.findByUserIdAndAccountId(userId, accountId)
        if (state != null && !states.fenceLoadoutWrite(userId, accountId, state.generation, state.revision)) throw stateConflict()
        val current = loadouts.findByUserIdAndAccountId(userId, accountId)
        reconcileLoadout(userId, accountId, current, state?.inventory.orEmpty(), Instant.now())
    }

    internal fun inheritOcrLoadouts(
        source: List<StarOperatorLoadout>,
        oldInventory: List<StarStateEntry>,
        newInventory: List<StarStateEntry>,
        presentOperators: Set<String>,
        onMatch: (StarStateEntry, String) -> Unit = { _, _ -> },
    ): List<StarOperatorLoadout> {
        val valid = filterLoadouts(source.sortedBy { it.operatorId }, oldInventory, presentOperators).loadouts
        val oldById = oldInventory.associateBy { it.instanceId }
        val available = newInventory.groupBy(::rebuildKey).mapValues { (_, entries) -> ArrayDeque(entries.map { it.instanceId }) }
        return valid.mapNotNull { loadout ->
            fun match(id: String?): String? {
                val old = id?.let { oldById[it] } ?: return null
                return available[rebuildKey(old)]?.removeFirstOrNull()?.also { onMatch(old, it) }
            }
            val slots = loadout.slots
            loadout.copy(
                slots = StarLoadoutSlots(
                    match(slots.main1),
                    match(slots.main2),
                    match(slots.main3),
                    match(slots.support1),
                    match(slots.support2),
                    match(slots.support3),
                ),
            ).takeIf { it.slots.values().any { (_, id) -> id != null } }
        }
    }

    private data class RebuildKey(val kind: String, val name: String, val quality: String, val level: Int)
    private fun rebuildKey(entry: StarStateEntry) = RebuildKey(entry.kind, entry.name.trim(), entry.quality, entry.level)

    internal fun inheritRebuildBreakthroughs(
        previous: List<StarStateEntry>,
        normalized: List<StarStateEntry>,
        submitted: List<StarInventoryEntryRequest>,
        wornStages: Map<String, Int> = emptyMap(),
    ): List<StarStateEntry> {
        val previousGroups = previous.groupBy(::rebuildKey)
        val byId = normalized.associateBy { it.instanceId }
        val undeclared = submitted.filter { it.breakthroughStage == null }.map { it.instanceId }.toSet()
        val inherited = mutableMapOf<String, Int>()
        // New IDs have no individual identity across scans; only carry guaranteed counts.
        for ((group, scanned) in submitted.map { byId.getValue(it.instanceId) }.groupBy(::rebuildKey)) {
            val stages = StarBreakthroughRules.allowed(group.level, group.quality)
            if (stages.first == stages.last) continue
            val old = previousGroups[group] ?: continue
            val candidates = scanned.filter { it.instanceId in undeclared }
            if (candidates.isEmpty()) continue
            val removed = (old.size - scanned.size).coerceAtLeast(0)
            val remaining = stages.associateWith { stage ->
                val accounted = scanned.count {
                    it.instanceId !in undeclared && (it.breakthroughStage == stage || it.breakthroughStage == null)
                }
                (old.count { it.breakthroughStage == stage } - removed - accounted).coerceAtLeast(0)
            }.toMutableMap()
            fun assign(entry: StarStateEntry, stage: Int) {
                inherited[entry.instanceId] = stage
                remaining[stage] = remaining.getValue(stage) - 1
            }
            for (entry in candidates) {
                val stage = wornStages[entry.instanceId] ?: continue
                if (remaining.getOrDefault(stage, 0) > 0) assign(entry, stage)
            }
            for (entry in candidates.sortedBy { it.instanceId in wornStages }) {
                if (entry.instanceId in inherited) continue
                val stage = stages.firstOrNull { remaining.getValue(it) > 0 } ?: break
                assign(entry, stage)
            }
        }
        return normalized.map { entry -> inherited[entry.instanceId]?.let { entry.copy(breakthroughStage = it) } ?: entry }
    }

    private fun filterLoadouts(
        source: List<StarOperatorLoadout>,
        inventory: List<StarStateEntry>,
        presentOperators: Set<String>,
        restoreSlots: List<StarSlotRestoreRequest> = emptyList(),
    ): FilteredLoadouts {
        val byId = inventory.associateBy { it.instanceId }
        val restores = restoreSlots.associateBy { it.operatorId to it.slot }
        var restored = 0
        val occupied = HashSet<String>()
        val missingOperators = mutableListOf<String>()
        var skippedOperatorSlots = 0
        var skippedInvalidSlots = 0
        val clean = source.mapNotNull { loadout ->
            if (loadout.operatorId !in presentOperators) {
                missingOperators += loadout.operatorId
                skippedOperatorSlots += loadout.slots.values().count { it.second != null }
                null
            } else {
                fun valid(slot: String, id: String?): String? {
                    val target = if (restores.isEmpty()) null else restores[loadout.operatorId to slot]
                    if (target != null && id != null) throw loadoutConflict()
                    val instanceId = id ?: target?.instanceId ?: return null
                    val entry = byId[instanceId]
                    val kind = if (slot.startsWith("main")) "main" else "support"
                    if (entry?.kind == kind && occupied.add(instanceId)) {
                        if (target != null) restored++
                        return instanceId
                    }
                    if (target != null) throw invalid("invalid restored slot")
                    skippedInvalidSlots++
                    return null
                }
                val slots = loadout.slots
                loadout.copy(
                    slots = StarLoadoutSlots(
                        valid("main1", slots.main1),
                        valid("main2", slots.main2),
                        valid("main3", slots.main3),
                        valid("support1", slots.support1),
                        valid("support2", slots.support2),
                        valid("support3", slots.support3),
                    ),
                )
            }
        }
        if (restored != restoreSlots.size) throw loadoutConflict()
        return FilteredLoadouts(clean, missingOperators, skippedOperatorSlots, skippedInvalidSlots)
    }

    private fun checkpoint(
        userId: String,
        accountId: String,
        state: StarStateCurrent,
        reason: String,
        requestedId: String?,
        now: Instant,
    ): StarRecoveryPoint {
        val pointId = requestedId ?: UUID.randomUUID().toString()
        if (!INSTANCE_ID.matches(pointId)) throw invalid("recovery_point_id is invalid")
        val accountGame = accounts.requireAccount(userId, accountId).game
        val previous = recoveryPoints.findTop3ByUserIdAndAccountIdOrderByCreatedAtDescIdDesc(userId, accountId)
        val createdAt = previous.firstOrNull()?.createdAt?.let { if (now.isAfter(it)) now else it.plusMillis(1) } ?: now
        val currentLoadouts = loadouts.findByUserIdAndAccountId(userId, accountId)?.loadouts.orEmpty()
        val safeLoadouts = filterLoadouts(currentLoadouts, state.inventory, operatorIds(userId, accountId, accountGame)).loadouts
        val point = recoveryPoints.insert(
            StarRecoveryPoint(
                id = "$userId:$accountId:$pointId", userId = userId, accountId = accountId,
                recoveryPointId = pointId, reason = reason, createdAt = createdAt,
                sourceGeneration = state.generation, state = state.snapshot(), loadouts = safeLoadouts,
            ),
        )
        pruneRecoveryPoints(userId, accountId)
        return point
    }

    internal fun pruneRecoveryPoints(userId: String, accountId: String) {
        recoveryPoints.findByUserIdAndAccountIdOrderByCreatedAtDescIdDesc(userId, accountId)
            .filterNot { it.inheritanceProtected }
            .drop(3).forEach(recoveryPoints::delete)
    }

    /** A real write fences no-op confirmations/discards against ordinary edits/rebuilds. Called inside the resolution transaction. */
    internal fun fencePlanResolution(userId: String, accountId: String, generation: Long, revision: Long) {
        checkVersion(states.findByUserIdAndAccountId(userId, accountId), generation, revision)
        if (!states.fenceLoadoutWrite(userId, accountId, generation, revision)) throw stateConflict()
    }

    private fun replaceLoadout(
        userId: String,
        accountId: String,
        generation: Long,
        values: List<StarOperatorLoadout>,
        now: Instant,
    ): com.lhs.share.hub.repository.entity.StarLoadoutCurrent {
        val revision = loadouts.findByUserIdAndAccountId(userId, accountId)?.revision ?: 0
        return loadouts.replaceForGeneration(userId, accountId, revision, generation, values, now, emptyList()) ?: throw loadoutConflict()
    }

    private fun save(
        userId: String,
        accountId: String,
        expectedGeneration: Long,
        expectedRevision: Long,
        newGeneration: Long,
        next: StarStateSnapshot,
        now: Instant,
    ): StarStateCurrent = starCasConflictBoundary({ throw stateConflict() }) {
        val saved =
            states.replace(userId, accountId, expectedGeneration, expectedRevision, newGeneration, next, now) ?: throw stateConflict()
        accountEvents?.publishChange(userId, accountId, "star_state_changed")
        saved
    }

    private fun checkVersion(current: StarStateCurrent?, generation: Long, revision: Long) {
        if ((current?.generation ?: 0) != generation) throw generationChanged()
        if ((current?.revision ?: 0) != revision) throw stateConflict()
    }

    private fun normalizeStored(snapshot: StarStateSnapshot): StarStateSnapshot = snapshot.copy(
        planTargets = StarBreakthroughRules.activeTargets(snapshot.inventory, snapshot.planTargets),
    )

    private fun normalize(
        inventory: List<StarInventoryEntryRequest>?,
        targets: Map<String, Int>?,
        experience: StarWorkspaceExperienceRequest?,
        bag: StarWorkspaceBagRequest?,
        previousInventory: List<StarStateEntry> = emptyList(),
    ): StarStateSnapshot {
        val entries = inventory ?: throw invalid("inventory is required")
        if (entries.size > 1000) throw invalid("inventory exceeds 1000 entries")
        val seen = HashSet<String>()
        val previousById = previousInventory.associateBy { it.instanceId }
        val normalizedEntries = entries.map { entry ->
            if (!seen.add(entry.instanceId)) throw invalid("instance_id must be unique and valid")
            normalizeEntry(entry, previousById[entry.instanceId])
        }.sortedBy { it.instanceId }
        val plan = targets ?: throw invalid("plan_targets is required")
        if (plan.size > 1000) throw invalid("plan_targets exceeds 1000 entries")
        val byId = normalizedEntries.associateBy { it.instanceId }
        val normalizedPlan = plan.entries.sortedBy { it.key }.mapNotNull { (id, target) ->
            val star = byId[id] ?: throw invalid("plan_targets must reference current inventory")
            if (target !in star.level..StarBreakthroughRules.maximumLevel(star.quality)) {
                throw invalid("plan target must be between the current level and the quality limit")
            }
            StarStatePlanTarget(id, target).takeIf { target > star.level }
        }
        val exp = experience ?: throw invalid("experience is required")
        if (listOf(exp.orange, exp.purple, exp.white).any { it != null && it < 0 }) throw invalid("experience must be nonnegative")
        val requestedBag = bag ?: throw invalid("bag is required")
        if (requestedBag.currentCount != null && requestedBag.currentCount < 0 ||
            requestedBag.capacity != null && requestedBag.capacity < 1 ||
            requestedBag.currentCount != null && requestedBag.capacity != null && requestedBag.currentCount > requestedBag.capacity
        ) {
            throw invalid("bag counts are invalid")
        }
        return StarStateSnapshot(
            normalizedEntries,
            normalizedPlan,
            StarStateExperience(exp.orange, exp.purple, exp.white),
            StarStateBag(requestedBag.currentCount, requestedBag.capacity),
        )
    }

    private fun normalizeEntry(entry: StarInventoryEntryRequest, previous: StarStateEntry?): StarStateEntry {
        if (!INSTANCE_ID.matches(entry.instanceId)) throw invalid("instance_id must be unique and valid")
        if (entry.kind !in setOf("main", "support")) throw invalid("star kind is invalid")
        val name = entry.name.trim()
        if (name.isEmpty() || name.length > 256) throw invalid("star name is invalid")
        if (entry.quality !in setOf("orange", "purple", "blue", "green", "white")) throw invalid("star quality is invalid")
        val level = entry.level ?: throw invalid("star level is required")
        if (level !in 1..60) throw invalid("star level is invalid")
        val unchanged = previous != null && previous.kind == entry.kind && previous.name == name &&
            previous.quality == entry.quality && previous.level == level
        val raw = entry.breakthroughStage
        // Keep historical facts during unrelated legacy PATCHes, including values needing review.
        val legacyOverCap = level > StarBreakthroughRules.maximumLevel(entry.quality)
        return if (unchanged && (raw == null || legacyOverCap && raw.isNull)) {
            previous!!
        } else {
            val allowed = try {
                StarBreakthroughRules.allowed(level, entry.quality)
            } catch (_: IllegalArgumentException) {
                throw invalid("star level exceeds its quality limit")
            }
            val stage = when {
                raw == null -> StarBreakthroughRules.inferred(level, entry.quality)
                raw.isNull -> null
                raw.isIntegralNumber && raw.canConvertToInt() && raw.intValue() in allowed -> raw.intValue()
                else -> throw invalid("breakthrough_stage must match star level and quality")
            }
            StarStateEntry(entry.instanceId, entry.kind, name, entry.quality, level, stage)
        }
    }

    private fun nonNegative(value: Long?, field: String): Long = value?.takeIf { it >= 0 } ?: throw invalid("$field must be nonnegative")
    private fun emptySnapshot() = StarStateSnapshot(emptyList(), emptyList(), StarStateExperience(), StarStateBag())
    private fun stateResponse(state: StarStateCurrent?, accountId: String) =
        state?.let(StarStateCurrentResponse::of) ?: StarStateCurrentResponse.empty(accountId)
    private fun loadoutResponse(state: com.lhs.share.hub.repository.entity.StarLoadoutCurrent?, accountId: String) =
        state?.let(StarLoadoutCurrentResponse::of) ?: StarLoadoutCurrentResponse.empty(accountId)
    private fun invalid(message: String) = InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "star_state_invalid_snapshot", message)
    private fun stateConflict() =
        InventoryApiException(HttpStatus.CONFLICT, "star_state_revision_conflict", "Star state changed; reload before saving")
    private fun currentConflict(userId: String, accountId: String, expectedGeneration: Long): InventoryApiException =
        if ((states.findByUserIdAndAccountId(userId, accountId)?.generation ?: 0) !=
            expectedGeneration
        ) {
            generationChanged()
        } else {
            stateConflict()
        }
    private fun generationChanged() =
        InventoryApiException(HttpStatus.CONFLICT, "star_generation_changed", "Star generation changed; reload before saving")
    private fun loadoutConflict() =
        InventoryApiException(HttpStatus.CONFLICT, "star_loadout_revision_conflict", "Star loadout changed during star state mutation")

    private data class FilteredLoadouts(
        val loadouts: List<StarOperatorLoadout>,
        val missingOperators: List<String>,
        val skippedOperatorSlots: Int,
        val skippedInvalidSlots: Int,
    )

    companion object {
        private val INSTANCE_ID = Regex("^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")
    }
}

sealed interface StarInventoryOperation {
    data class Add(val entry: StarInventoryEntryRequest) : StarInventoryOperation

    data class Update(
        val instanceId: String,
        val kind: String?,
        val name: String?,
        val quality: String?,
        val level: Int?,
        val breakthroughStage: JsonNode?,
    ) : StarInventoryOperation

    data class Remove(val instanceId: String) : StarInventoryOperation
}

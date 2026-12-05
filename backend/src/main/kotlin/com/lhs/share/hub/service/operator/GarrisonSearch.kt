package com.lhs.share.hub.service.operator

import com.lhs.share.hub.controller.operator.response.GarrisonOption
import com.lhs.share.hub.controller.operator.response.GarrisonPoolEntry
import com.lhs.share.hub.controller.operator.response.GarrisonStone
import com.lhs.share.hub.controller.operator.response.GarrisonTargetResult
import com.lhs.share.hub.controller.operator.response.OperatorPanelResponse
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.PanelAttributes
import com.lhs.share.hub.repository.entity.PanelRuleBundle
import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.service.star.StarBreakthroughRules
import com.lhs.share.hub.service.star.StarWearRestrictions

internal data class GarrisonTarget(val id: String, val stat: String, val threshold: Int) {
    fun unavailable(reason: String) = GarrisonTargetResult(id, stat, threshold, "unavailable", reason = reason)

    fun value(panel: OperatorPanelResponse) = if (stat == "attack") panel.attack else panel.hp
}

internal class GarrisonSearch(
    bundle: PanelRuleBundle,
    private val inventory: Map<String, StarStateEntry>,
    private val loadouts: Map<String, Map<String, String?>>,
    private val limit: Int,
    private var targetsRemaining: Int,
) {
    private val mainNames = bundle.stars.filter { it.kind == "main" && it.quality == 5 }.map { it.name }.toSet()
    private val byInstance = buildMap<String, GarrisonStone> {
        for (entry in inventory.values) {
            if (entry.kind != "main" || entry.quality != "orange" || entry.name !in mainNames) continue
            val stage = StarBreakthroughRules.recordedStage(entry) ?: continue
            put(entry.instanceId, GarrisonStone(entry.name, entry.level, stage))
        }
    }
    private val representative = byInstance.entries.associate { it.value to it.key }
    val stonePool = byInstance.values.groupingBy { it }.eachCount().map { (stone, count) -> GarrisonPoolEntry(stone, count) }
        .sortedBy { it.stone.key }
    private var remaining = 60_000

    fun options(
        target: GarrisonTarget,
        catalog: OperatorCatalogEntity?,
        panel: (Map<String, String?>) -> OperatorPanelResponse,
    ): GarrisonTargetResult {
        val reservedForLater = remaining - remaining / targetsRemaining
        targetsRemaining--
        if (catalog == null) return target.unavailable("operator_unavailable")
        val original = loadouts[target.id].orEmpty()
        if (original.values.filterNotNull().any { it !in inventory }) return target.unavailable("instance_unavailable")
        val support = original.filterKeys { it !in MAIN }
        if (support.values.filterNotNull().any { inventory.getValue(it).breakthroughStage == null }) {
            return target.unavailable("support_breakthrough_unknown")
        }
        remaining--
        val base = panel(support)
        if (base.status != "calculated") {
            val reason = if ("loadout" in base.missingFields) "loadout_unconfirmed" else "cultivation_incomplete"
            return target.unavailable(base.reason ?: reason)
        }
        val originalIds = MAIN.mapNotNull { original[it] }
        val originalKeys = originalIds.mapNotNull(byInstance::get)
        val currentIssue = when {
            originalIds.any { inventory.getValue(it).quality != "orange" } -> "current_main_quality_unsupported"
            originalIds.any { inventory.getValue(it).breakthroughStage == null } -> "current_main_breakthrough_unknown"
            originalKeys.size != originalIds.size -> "current_main_unavailable"
            else -> null
        }
        val current = if (originalIds.isEmpty()) {
            base
        } else {
            remaining--
            panel(original)
        }
        val currentValue = target.value(current)
        val currentPass = currentValue != null && currentValue >= target.threshold
        val options = mutableListOf<GarrisonOption>()
        if (currentValue != null && currentPass) {
            val stones = if (currentIssue == null) originalKeys else emptyList()
            options += GarrisonOption(currentValue, current.attack!!, current.hp!!, stones, 0)
        }

        var exhausted = false
        fun evaluate(stones: List<GarrisonStone>): OperatorPanelResponse? {
            if (remaining == reservedForLater) {
                exhausted = true
                return null
            }
            remaining--
            val mains = stones.mapIndexed { index, stone -> MAIN[index] to representative.getValue(stone) }.toMap()
            return panel(support + mains)
        }
        fun collect(stones: List<GarrisonStone>, result: OperatorPanelResponse) {
            val value = target.value(result) ?: return
            if (value < target.threshold) return
            val kept = stones.count { it in originalKeys }
            val changes = maxOf(originalIds.size, stones.size) - kept
            if (changes == 0 && currentPass) return
            options += GarrisonOption(value, result.attack!!, result.hp!!, stones, changes)
        }

        // A single-stone panel ranks flat and percentage bonuses in the target's own units.
        val tiers = List(3) { mutableListOf<GarrisonStone>() }
        for ((name, group) in stonePool.groupBy { it.stone.name }) {
            if (StarWearRestrictions.rejection(name, catalog) != null) continue
            val singles = mutableListOf<Pair<GarrisonStone, OperatorPanelResponse>>()
            for (entry in group) {
                val result = evaluate(listOf(entry.stone)) ?: break
                if (target.value(result) != null) singles += entry.stone to result
            }
            val strongest = singles.sortedWith(
                compareByDescending<Pair<GarrisonStone, OperatorPanelResponse>> { target.value(it.second) }
                    .thenByDescending { it.first in originalKeys }.thenBy { it.first.key },
            ).take(3)
            strongest.forEachIndexed { index, (stone, result) ->
                tiers[index].add(stone)
                collect(listOf(stone), result)
            }
            if (exhausted) break
        }
        val ranked = tiers.flatten().sortedByDescending { it in originalKeys }
        for (stones in combinations(ranked)) {
            val result = evaluate(stones) ?: break
            collect(stones, result)
        }

        val status = when {
            currentPass -> "current_pass"
            options.isNotEmpty() -> "options"
            else -> "not_found"
        }
        val reason = when {
            exhausted -> "search_budget_exhausted"
            currentIssue != null -> currentIssue
            status == "not_found" -> "no_matching_option"
            else -> null
        }
        return GarrisonTargetResult(target.id, target.stat, target.threshold, status, currentValue, reason, diverseOptions(options))
    }

    private fun combinations(stones: List<GarrisonStone>): Sequence<List<GarrisonStone>> = sequence {
        for (size in 2..3) {
            for (i in stones.indices) {
                val a = stones[i]
                for (j in 0 until i) {
                    val b = stones[j]
                    if (a.name == b.name) continue
                    if (size == 2) {
                        yield(listOf(a, b))
                    } else {
                        for (k in 0 until j) {
                            val c = stones[k]
                            if (a.name != c.name && b.name != c.name) yield(listOf(a, b, c))
                        }
                    }
                }
            }
        }
    }

    private fun diverseOptions(options: List<GarrisonOption>): List<GarrisonOption> {
        val ranked = options.sortedWith(ORDER)
        if (ranked.size <= limit) return ranked
        val selected = ranked.take((limit + 1) / 2).toMutableList()
        val alternatives = ranked.drop(selected.size).toMutableList()
        while (selected.size < limit) {
            val used = selected.flatMap { it.stones }.groupingBy { it }.eachCount()
            val next = alternatives.minBy { option -> option.stones.maxOfOrNull { used[it] ?: 0 } ?: 0 }
            selected += next
            alternatives.remove(next)
        }
        return selected.sortedWith(ORDER)
    }

    companion object {
        private val MAIN = listOf("main1", "main2", "main3")
        private val ORDER = compareBy<GarrisonOption> { it.changeCount }.thenBy { it.value }

        fun supportAffectsPanel(bundle: PanelRuleBundle): Boolean {
            val support = bundle.stars.filter { it.kind == "support" }
            val series = support.map { it.series }.toSet()
            val zero = PanelAttributes()
            return support.any { rule -> rule.levels.values.any { it != zero } || rule.breakthrough.values.any { it != zero } } ||
                bundle.ruleSet.kizunas.any { bond -> bond.series.any { it in series } }
        }
    }
}

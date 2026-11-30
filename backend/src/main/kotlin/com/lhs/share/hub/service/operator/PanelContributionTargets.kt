package com.lhs.share.hub.service.operator

import com.lhs.share.hub.repository.entity.PanelContributionEntry

internal object PanelContributionTargets {
    private val full = buildList {
        addAll((1..100).map { "level-$it" })
        addAll((10..90 step 10).map { "break-$it" })
        addAll((2..17).map { "xiuwei-$it" })
        addAll((1..4).flatMap { star -> (0..5).map { node -> "huaji-$star-$node" } })
        addAll((2..5).map { "star-$it" })
        add("star-awake")
    }

    private val high = (13..19).map { "current-high-$it" }
    private val max = listOf(1, 7, 13, 19).map { "current-max-$it" }

    val games = setOf("代号鸢", "如鸢")
    fun resolve(entry: PanelContributionEntry): List<String>? {
        val allowed = full + high + max
        val targets = when (entry.preset) {
            "full" -> full
            "high" -> high
            "max" -> max
            "custom" -> entry.targetIds
            else -> return null
        }
        return targets.takeIf { it.isNotEmpty() && it.size <= allowed.size && it.toSet().size == it.size && allowed.containsAll(it) }
    }

    fun coveredBy(targetId: String): List<String> {
        val n = targetId.substringAfter('-').toIntOrNull()
        return when {
            targetId.startsWith("break-") -> listOf("level-$n", targetId)
            targetId.startsWith("level-") && n != null && n > 1 -> listOf("level-${n - 1}", targetId)
            else -> listOf(targetId)
        }
    }
}

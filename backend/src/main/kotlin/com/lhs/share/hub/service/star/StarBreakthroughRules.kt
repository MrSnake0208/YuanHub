package com.lhs.share.hub.service.star

import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.repository.entity.StarStatePlanTarget

/** Completed breakthroughs, independent of the calculator's private row numbering. */
object StarBreakthroughRules {
    fun maximumLevel(quality: String): Int = when (quality) {
        "white" -> 30
        "green" -> 40
        "blue" -> 50
        "purple", "orange" -> 60
        else -> throw IllegalArgumentException("Unknown star quality")
    }

    fun allowed(level: Int, quality: String): IntRange {
        val maximum = maximumLevel(quality)
        require(level in 1..maximum) { "Star level exceeds its quality limit" }
        return (level - 1) / 10..minOf(level / 10, maximum / 10 - 1)
    }

    fun inferred(level: Int, quality: String): Int? = allowed(level, quality).let { stages ->
        stages.first.takeIf { it == stages.last }
    }

    fun recordedStage(star: StarStateEntry): Int? {
        val stage = star.breakthroughStage ?: return null
        if (star.level !in 1..maximumLevel(star.quality)) return null
        return stage.takeIf { it in allowed(star.level, star.quality) }
    }

    fun activeTargets(inventory: List<StarStateEntry>, targets: List<StarStatePlanTarget>): List<StarStatePlanTarget> {
        val stars = inventory.associateBy { it.instanceId }
        return targets.mapNotNull { target ->
            val star = stars[target.instanceId] ?: return@mapNotNull null
            val level = minOf(target.targetLevel, maximumLevel(star.quality))
            target.copy(targetLevel = level).takeIf { level > star.level }
        }
    }

    fun completed(level: Int, quality: String, alreadyBroken: Boolean): Int = allowed(level, quality).let {
        require(!alreadyBroken || it.first != it.last) { "Star cannot break through at this level" }
        if (alreadyBroken) it.last else it.first
    }
}

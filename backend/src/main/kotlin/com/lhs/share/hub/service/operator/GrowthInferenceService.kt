package com.lhs.share.hub.service.operator

import com.lhs.share.hub.repository.GrowthCurve
import com.lhs.share.hub.repository.GrowthModel
import com.lhs.share.hub.repository.GrowthModelRepository
import com.lhs.share.hub.repository.entity.OperatorPanelRule
import com.lhs.share.hub.repository.entity.PanelAttributes
import com.lhs.share.hub.repository.entity.PanelPotential
import com.lhs.share.hub.repository.entity.PanelRuleBundle
import com.lhs.share.hub.repository.entity.PanelRuleSet
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service

data class GrowthSample(val level: Int, val stage: Int, val hp: Int, val attack: Int)
data class GrowthQuery(val version: String, val rarity: Int, val job: String, val samples: List<GrowthSample>)
data class GrowthPreview(
    val query: GrowthQuery,
    val level: Int,
    val stage: Int,
    val elite: Int,
    val star: Int,
    val awakened: Boolean,
    val alternate: Boolean,
    val sparse: Boolean,
    val reference: String?,
)
data class GrowthExport(
    val query: GrowthQuery,
    val version: String,
    val operatorId: String,
    val sourceId: String,
    val alternate: Boolean,
    val sparse: Boolean,
)

@Service
class GrowthInferenceService(
    private val repository: GrowthModelRepository,
    private val catalog: OperatorCatalogService,
) {
    fun context(canExport: Boolean): Map<String, Any> {
        val (version, model) = repository.active()
        return mapOf(
            "version" to version,
            "can_export" to canExport,
            "jobs" to model.tiers.values.flatMap { it.base.keys }.distinct(),
            "references" to model.refs.map {
                mapOf("name" to it.name, "rarity" to it.rarity, "job" to it.job, "sparse" to it.sparse, "alternate" to it.alternate)
            },
        )
    }

    private fun GrowthCurve.value(level: Int, stage: Int): Pair<Int, Int> {
        val l = this.level[level - 1]
        val b = br[stage]
        return (l[0] + b[0]) to (l[1] + b[1])
    }

    private fun GrowthModel.match(query: GrowthQuery): List<GrowthCurve> {
        val tier = tiers[query.rarity] ?: invalid()
        val base = tier.base[query.job] ?: invalid()
        val samples = query.samples
        if (samples.size > 110 || samples.distinctBy { it.level to it.stage }.size != samples.size) invalid()
        for (s in samples) {
            if (!OperatorLevelBreakthroughRules.valid(s.level, s.stage) ||
                s.hp !in 1..1_000_000 || s.attack !in 1..1_000_000
            ) invalid()
        }
        return tier.curves.filter { curve ->
            samples.all { s ->
                val (hp, attack) = curve.value(s.level, s.stage)
                hp + base[0] == s.hp && attack + base[1] == s.attack
            }
        }
    }

    fun resolve(query: GrowthQuery): Map<String, Any?> {
        val model = repository.active(query.version).second
        val matches = model.match(query)
        return mapOf(
            "base" to model.tiers.getValue(query.rarity).base.getValue(query.job),
            "count" to matches.size,
            "next" to recommend(matches, query.samples),
        )
    }

    private fun recommend(curves: List<GrowthCurve>, samples: List<GrowthSample>): Map<String, Any>? {
        if (curves.size < 2) return null
        val ordered = samples.filter { it.level > 1 }.sortedWith(compareBy({ it.level }, { it.stage }))
        val next = curves.first().plan.getOrNull(ordered.size)
        val prefix = ordered.map { it.level }
        if (next != null && ordered.all { it.stage == (it.level - 1) / 10 } &&
            curves.all { it.plan.take(ordered.size + 1) == prefix + next }
        ) return mapOf("level" to next, "after" to false)

        val last = ordered.lastOrNull()
        var best: Map<String, Any>? = null
        var smallest = curves.size
        for (level in (last?.level ?: 2)..OperatorGrowthRules.MAX_LEVEL) {
            val before = (level - 1) / 10
            for (stage in before..minOf(level / 10, 9)) {
                if (last != null && level == last.level && stage <= last.stage) continue
                val worst = curves.groupingBy { it.value(level, stage) }.eachCount().values.max()
                if (worst < smallest) {
                    best = mapOf("level" to level, "after" to (stage != before))
                    if (worst == 1) return best
                    smallest = worst
                }
            }
        }
        return best
    }

    fun preview(input: GrowthPreview): Map<String, OperatorPanelValues?> {
        val q = input.query
        val model = repository.active(q.version).second
        val target = model.match(q).singleOrNull()
        val reference = input.reference?.let { name -> model.refs.singleOrNull { it.name == name } ?: invalid() }
        if (!OperatorLevelBreakthroughRules.valid(input.level, input.stage) ||
            input.elite !in 1..OperatorGrowthRules.maxEliteForLevel(input.level) ||
            input.star !in 1..25 || (input.awakened && input.star != 25)
        ) invalid()
        fun panel(rule: OperatorPanelRule): OperatorPanelValues? {
            if (input.star !in rule.star || (input.awakened && rule.awake == null)) return null
            val bundle = PanelRuleBundle(PanelRuleSet("preview", emptySet(), 1, 0, emptyList()), listOf(rule), emptyList())
            val params = PanelCultivation(input.level, input.stage, input.elite, input.star, input.awakened, 0, 0)
            return OperatorPanelCalculator.calculate(bundle, "preview", params, emptyList())
        }
        return mapOf(
            "prediction" to target?.let { panel(model.rule(it, q.rarity, q.job, input.alternate, input.sparse)) },
            "comparison" to reference?.let {
                val curve = model.tiers.getValue(it.rarity).curves[it.index]
                panel(model.rule(curve, it.rarity, it.job, it.alternate, it.sparse))
            },
        )
    }

    fun export(input: GrowthExport): OperatorPanelRule {
        val q = input.query
        if (!input.version.matches(Regex("[a-zA-Z0-9_-]{1,64}")) || !input.sourceId.matches(Regex("[0-9]{1,12}")) ||
            !input.operatorId.matches(Regex("[a-zA-Z0-9_]{1,128}"))
        ) invalid()
        val model = repository.active(q.version).second
        val curve = model.match(q).singleOrNull() ?: invalid()
        val entry = catalog.getOperator(input.operatorId) ?: invalid()
        if (entry.rarity != q.rarity || q.job !in entry.subProf || input.sparse != (entry.spOf != null)) invalid()
        return model.rule(curve, q.rarity, q.job, input.alternate, input.sparse).copy(
            id = "${input.version}:operator:${input.sourceId}",
            version = input.version,
            sourceId = input.sourceId,
            operatorId = input.operatorId,
        )
    }

    private fun GrowthModel.rule(
        curve: GrowthCurve,
        rarity: Int,
        job: String,
        alternate: Boolean,
        sparse: Boolean,
    ): OperatorPanelRule {
        fun attrs(row: List<Int>) = PanelAttributes(hp = row[0].toLong(), attack = row[1].toLong())
        fun percent(row: List<Int>) = PanelAttributes(hpPercent = row[0].toLong(), attackPercent = row[1].toLong())
        val stars = curve.star.mapIndexed { i, row ->
            val attack = if (alternate) curve.alternate[i] else row[1]
            (i + 1) to PanelAttributes(row[0].toLong(), row[2].toLong(), attack.toLong(), row[2].toLong())
        }.toMap().filterKeys { !sparse || (it - 1) % 6 == 0 }
        return OperatorPanelRule(
            id = "preview", version = "preview", sourceId = "0", operatorId = "preview",
            rarity = rarity, maxStar = curve.star.size, base = attrs(tiers.getValue(rarity).base.getValue(job)),
            experience = curve.level.mapIndexed { i, row -> i + 1 to attrs(row) }.toMap(),
            breakthrough = curve.br.mapIndexed { i, row -> i to attrs(row) }.toMap(),
            star = stars,
            potential = curve.potential.mapIndexed { i, row -> i + 1 to PanelPotential(i + 1, attrs(row)) }.toMap(),
            potentialExtra = extras.mapValues { percent(it.value) },
            awake = if (rarity == 3) null else percent(awake),
        )
    }

    private fun invalid(): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "growth_invalid", "请核对密探、养成状态和实测记录")
}

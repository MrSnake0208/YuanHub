package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.operator.response.GarrisonOptionsResponse
import com.lhs.share.hub.controller.operator.response.OperatorPanelResponse
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepository
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.OperatorEntry
import com.lhs.share.hub.repository.entity.OperatorHuaji
import com.lhs.share.hub.repository.entity.PanelRuleBundle
import com.lhs.share.hub.repository.entity.StarLoadoutSlots
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.star.StarWearRestrictions
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service

@Service
class OperatorPanelService(
    private val accounts: SubAccountService,
    private val catalogs: OperatorCatalogRepository,
    private val currents: OperatorCurrentRepository,
    private val stars: StarStateCurrentRepository,
    private val loadouts: StarLoadoutCurrentRepository,
    private val rules: PanelRuleService,
) {
    fun current(userId: String, request: JsonNode): Map<String, OperatorPanelResponse> {
        fields(request, setOf("account_id", "operator_ids"))
        val ids = request.path("operator_ids")
        if (!ids.isArray || ids.size() !in 1..100 || ids.any { !it.isTextual || it.asText().length !in 1..128 }) invalid("operator_ids")
        val selected = ids.map { it.asText() }
        if (selected.distinct().size != selected.size) invalid("operator_ids")
        return saved(userId, text(request, "account_id"), selected.toSet())
    }

    /** 公开计算只使用本次已经过滤的档案快照，禁止重新合并其它游戏和未核实的通用记录。 */
    internal fun forShare(
        game: String,
        catalog: Map<String, OperatorCatalogEntity>,
        entries: Map<String, OperatorEntry>,
        stars: StarStateCurrent?,
        equipped: com.lhs.share.hub.repository.entity.StarLoadoutCurrent?,
    ): Map<String, OperatorPanelResponse> {
        val context = Context(
            rules.snapshot(game), catalog, entries, stars,
            equipped?.loadouts.orEmpty().associate { it.operatorId to it.slots.asMap() },
            equipped == null || equipped.generation == (stars?.generation ?: 0),
            equipped?.generation ?: 0L, equipped?.revision ?: 0L,
        )
        return entries.keys.associateWith { id -> savedPanel(context, id, context.loadouts[id].orEmpty()) }
    }

    fun saved(userId: String, accountId: String, operatorIds: Set<String>): Map<String, OperatorPanelResponse> {
        val context = context(accounts.requireAccount(userId, accountId), operatorIds)
        return operatorIds.associateWith { id -> savedPanel(context, id, context.loadouts[id].orEmpty()) }
    }

    private fun savedPanel(context: Context, id: String, slots: Map<String, String?>): OperatorPanelResponse {
        val catalog = context.catalog[id] ?: return unavailable(context, "operator_unavailable")
        val entry = context.entries[id] ?: return unavailable(context, "operator_unavailable")
        return calculate(
            context, id, entry.level, entry.levelBreakthroughStage, entry.elite, OperatorHuajiRules.read(entry, catalog),
            entry.combatStats?.oddities?.get("hp")?.current ?: 0.0,
            entry.combatStats?.oddities?.get("attack")?.current ?: 0.0,
            slots, strict = false, legacyStones = entry.starStones.isNotEmpty() && id !in context.loadouts,
        )
    }

    fun garrisonOptions(userId: String, request: JsonNode): GarrisonOptionsResponse {
        fields(request, setOf("account_id", "targets", "max_options_per_target"))
        val nodes = request.path("targets")
        if (!nodes.isArray || nodes.size() !in 1..40) invalid("targets")
        val targets = nodes.map { node ->
            fields(node, setOf("operator_id", "stat", "threshold"))
            val stat = text(node, "stat")
            if (stat != "attack" && stat != "hp") invalid("stat")
            val threshold = integer(node, "threshold")?.takeIf { it > 0 } ?: invalid("threshold")
            GarrisonTarget(text(node, "operator_id"), stat, threshold)
        }
        val limit = if (request.has("max_options_per_target")) {
            integer(request, "max_options_per_target")?.takeIf { it in 1..16 } ?: invalid("max_options_per_target")
        } else {
            8
        }
        val context = context(accounts.requireAccount(userId, text(request, "account_id")), targets.map { it.id }.toSet())
        val bundle = context.rules
        val state = context.stars
        val reason = when {
            state == null -> "star_state_unavailable"
            !context.loadoutGenerationValid -> "generation_mismatch"
            bundle == null -> "rules_unavailable"
            else -> null
        }
        val distinctTargets = targets.distinct()
        val search = if (reason == null) {
            GarrisonSearch(checkNotNull(bundle), context.inventory, context.loadouts, limit, distinctTargets.size)
        } else {
            null
        }
        val results = distinctTargets.associateWith { target ->
            if (search == null) {
                target.unavailable(checkNotNull(reason))
            } else {
                search.options(target, context.catalog[target.id]) { slots -> savedPanel(context, target.id, slots) }
            }
        }
        return GarrisonOptionsResponse(
            bundle?.ruleSet?.id,
            state?.generation ?: 0L,
            state?.revision ?: 0L,
            context.loadoutGeneration,
            context.loadoutRevision,
            bundle != null && GarrisonSearch.supportAffectsPanel(bundle),
            search?.stonePool.orEmpty(),
            targets.map(results::getValue),
        )
    }

    fun preview(userId: String, request: JsonNode): OperatorPanelResponse {
        fields(
            request,
            setOf("account_id", "operator_id", "level", "level_breakthrough_stage", "elite", "huaji", "oddities", "loadout", "scene"),
        )
        val dungeonBase = when (request.get("scene")?.asText()) {
            null, "normal" -> false
            "dungeon" -> true
            else -> invalid("scene")
        }
        val account = accounts.requireAccount(userId, text(request, "account_id"))
        val id = text(request, "operator_id")
        val context = context(account, setOf(id))
        val catalog = context.catalog[id] ?: return unavailable(context, "operator_unavailable")
        val huajiNode = request.path("huaji")
        fields(huajiNode, setOf("owned", "stage", "awakened"))
        if (!huajiNode.path("owned").isBoolean) invalid("huaji.owned")
        val awakened = huajiNode.get("awakened")?.let {
            when {
                it.isNull -> null
                it.isBoolean -> it.booleanValue()
                else -> invalid("huaji.awakened")
            }
        }
        val huaji = OperatorHuaji(huajiNode.path("owned").booleanValue(), integer(huajiNode, "stage"), awakened)
        OperatorHuajiRules.validate(huaji, catalog)
        if (awakened == true && !OperatorHuajiRules.awakeningSupported(catalog)) invalid("huaji.awakened")
        val oddities = request.path("oddities")
        fields(oddities, setOf("attack", "hp"))
        val slots = if (request.has("loadout")) {
            val node = request.path("loadout")
            fields(node, SLOT_KEYS)
            node.properties().associate { (slot, value) ->
                slot to
                    if (value.isNull) {
                        null
                    } else {
                        value.takeIf { it.isTextual && it.asText().length in 1..128 }?.asText()
                            ?: invalid("loadout.$slot")
                    }
            }
        } else {
            context.loadouts[id].orEmpty()
        }
        return calculate(
            context, id, integer(request, "level"), integer(request, "level_breakthrough_stage"), integer(request, "elite"), huaji,
            integer(oddities, "hp")?.toDouble(), integer(oddities, "attack")?.toDouble(), slots, strict = true,
            legacyStones = !request.has("loadout") && id !in context.loadouts && context.entries[id]?.starStones?.isNotEmpty() == true,
            dungeonBase = dungeonBase,
        )
    }

    private fun context(account: SubAccount, operatorIds: Set<String>): Context {
        val userId = account.userId
        val accountId = account.accountId
        val records = currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc(userId, accountId)
        val entries = records.firstOrNull { it.game == "*" }?.entries.orEmpty() +
            records.firstOrNull { it.game == "universal" }?.entries.orEmpty() +
            records.firstOrNull { it.game == account.game }?.entries.orEmpty()
        val state = stars.findByUserIdAndAccountId(userId, accountId)
        val equipped = loadouts.findByUserIdAndAccountId(userId, accountId)
        return Context(
            rules.snapshot(account.game),
            catalogs.findAllByOperatorIdIn(operatorIds).filter { account.game in it.games }.associateBy { it.operatorId },
            entries,
            state,
            equipped?.loadouts.orEmpty().associate { it.operatorId to it.slots.asMap() },
            equipped == null || equipped.generation == (state?.generation ?: 0),
            equipped?.generation ?: 0L,
            equipped?.revision ?: 0L,
        )
    }

    private fun calculate(
        context: Context,
        id: String,
        level: Int?,
        breakthrough: Int?,
        potential: Int?,
        huaji: OperatorHuaji,
        oddityHp: Double?,
        oddityAttack: Double?,
        slots: Map<String, String?>,
        strict: Boolean,
        legacyStones: Boolean,
        dungeonBase: Boolean = false,
    ): OperatorPanelResponse {
        val bundle = context.rules ?: return unavailable(context, "rules_unavailable")
        if (!huaji.owned) return unavailable(context, "not_owned")
        val rule = bundle.operators.singleOrNull { it.operatorId == id } ?: return unavailable(context, "operator_unsupported")
        val catalog = context.catalog.getValue(id)
        if (rule.rarity != catalog.rarity ||
            rule.maxStar != OperatorHuajiRules.maximum(catalog)
        ) {
            return unavailable(context, "catalog_mismatch")
        }
        val stage = huaji.stage ?: if (huaji.awakened == true) 25 else null
        val missing = buildList {
            if (level == null || !strict && level == 0) add("level")
            if (potential == null) add("elite")
            if (stage == null) add("huaji.stage")
            if (oddityHp == null) add("oddities.hp")
            if (oddityAttack == null) add("oddities.attack")
            if (legacyStones || !context.loadoutGenerationValid) add("loadout")
        }
        if (missing.isNotEmpty()) return OperatorPanelResponse("incomplete", missingFields = missing, ruleVersion = bundle.ruleSet.id)
        val assigned = slots.filterValues { it != null }
        fun fieldPath(field: String) = when (field) {
            "breakthrough_stage" -> "level_breakthrough_stage"
            "star" -> "huaji.stage"
            "awakened" -> "huaji.awakened"
            else -> STONE_FIELD.replace(field) { match ->
                "loadout.${assigned.keys.elementAt(match.groupValues[1].toInt())}"
            }
        }
        try {
            if (oddityHp!! % 1.0 != 0.0 || oddityAttack!! % 1.0 != 0.0) throw PanelInputException("oddities", "invalid")
            if (assigned.values.distinct().size != assigned.size) throw PanelInputException("loadout", "duplicate_instance")
            val equipped = assigned.mapValues { (slot, instance) ->
                val star = context.inventory[instance] ?: throw PanelInputException("loadout.$slot", "instance_unavailable")
                val kind = if (slot.startsWith("main")) "main" else "support"
                if (star.kind != kind) throw PanelInputException("loadout.$slot", "invalid_slot")
                if (StarWearRestrictions.rejection(star.name, catalog) != null) {
                    throw PanelInputException("loadout.$slot", "operator_restriction")
                }
                star
            }
            equipped.entries.firstOrNull { it.value.quality != "orange" }?.let { (slot, _) ->
                throw PanelInputException("loadout.$slot", "quality_unsupported")
            }
            val stones = equipped.map { (slot, star) ->
                val stone = context.orangeRules[star.name]?.takeIf { it.kind == star.kind }
                    ?: throw PanelInputException("loadout.$slot", "unsupported")
                PanelStone(stone.sourceId, star.level, star.breakthroughStage)
            }
            val cultivation = PanelCultivation(
                level!!,
                breakthrough,
                potential!!,
                stage!!,
                huaji.awakened,
                oddityHp.toInt(),
                oddityAttack!!.toInt(),
            )
            val values = if (dungeonBase) {
                OperatorPanelCalculator.calculateDungeonBase(bundle, id, cultivation, stones)
            } else {
                OperatorPanelCalculator.calculate(bundle, id, cultivation, stones)
            }
            return OperatorPanelResponse(
                "calculated",
                values.attack,
                values.hp,
                ruleVersion = bundle.ruleSet.id,
                assumedFields = values.assumedFields.map(::fieldPath),
            )
        } catch (error: PanelInputException) {
            val field = fieldPath(error.field)
            if (strict && error.reason !in setOf("missing", "unsupported", "quality_unsupported")) invalid(field)
            return OperatorPanelResponse(
                "incomplete",
                missingFields = listOf(field),
                reason = error.reason,
                ruleVersion = bundle.ruleSet.id,
            )
        }
    }

    private fun fields(node: JsonNode, allowed: Set<String>) {
        if (!node.isObject || node.fieldNames().asSequence().any { it !in allowed }) invalid("request")
    }

    private fun text(node: JsonNode, key: String): String = node.path(key)
        .takeIf { it.isTextual && it.asText().isNotBlank() && it.asText().length <= 128 }?.asText() ?: invalid(key)

    private fun integer(node: JsonNode, key: String): Int? = node.get(key)?.let {
        if (it.isNull) null else it.takeIf { value -> value.isIntegralNumber && value.canConvertToInt() }?.intValue() ?: invalid(key)
    }

    private fun unavailable(context: Context, reason: String) =
        OperatorPanelResponse("unsupported", reason = reason, ruleVersion = context.rules?.ruleSet?.id)
    private fun invalid(field: String): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "panel_invalid_input", "Invalid panel input", fieldPath = field)

    private data class Context(
        val rules: PanelRuleBundle?,
        val catalog: Map<String, OperatorCatalogEntity>,
        val entries: Map<String, OperatorEntry>,
        val stars: StarStateCurrent?,
        val loadouts: Map<String, Map<String, String?>>,
        val loadoutGenerationValid: Boolean,
        val loadoutGeneration: Long,
        val loadoutRevision: Long,
    ) {
        val inventory by lazy { stars?.inventory.orEmpty().associateBy { it.instanceId } }
        val orangeRules by lazy { rules?.stars.orEmpty().filter { it.quality == 5 }.associateBy { it.name } }
    }

    companion object {
        private val SLOT_KEYS = StarLoadoutSlots().asMap().keys
        private val STONE_FIELD = Regex("stones\\[(\\d+)]")
    }
}

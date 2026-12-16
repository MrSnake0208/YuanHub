package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.operator.response.OperatorDisplayPanelResponse
import com.lhs.share.hub.controller.operator.response.OperatorOddityRules
import com.lhs.share.hub.controller.operator.response.OperatorPanelResponse
import com.lhs.share.hub.controller.operator.response.OperatorShareCombatStats
import com.lhs.share.hub.controller.operator.response.OperatorShareDisc
import com.lhs.share.hub.controller.operator.response.OperatorShareDiscLoadout
import com.lhs.share.hub.controller.operator.response.OperatorShareEntryDto
import com.lhs.share.hub.controller.operator.response.OperatorShareOddityValue
import com.lhs.share.hub.controller.operator.response.OperatorShareStarStone
import com.lhs.share.hub.controller.operator.response.OperatorShareTag
import com.lhs.share.hub.controller.operator.response.OperatorShareViewResponse
import com.lhs.share.hub.repository.OperatorAnnotationRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.OperatorOrganizationRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepository
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.OperatorEntry
import com.lhs.share.hub.repository.entity.StarLoadoutCurrent
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.normalized
import com.lhs.share.hub.repository.shareCodeDigest
import com.lhs.share.hub.service.sharing.notShared
import com.lhs.share.hub.service.star.belongsToGame
import com.lhs.share.hub.service.star.catalogStone
import com.lhs.share.hub.service.star.validShareStone
import org.springframework.stereotype.Service
import java.math.BigDecimal
import java.time.Instant

data class TagPreview(val revision: Long, val digest: String, val tags: List<OperatorShareTag>)

/** 从只读图鉴和实际公开的成员构造投影。预览和响应共用同一套筛选规则。 */
@Service
class OperatorShareProjection(
    private val currents: OperatorCurrentRepository,
    private val catalogs: OperatorCatalogService,
    private val annotations: OperatorAnnotationRepository,
    private val organizations: OperatorOrganizationRepository,
    private val panels: OperatorPanelService,
    private val loadouts: StarLoadoutCurrentRepository,
    private val states: StarStateCurrentRepository,
    private val mapper: ObjectMapper,
) {
    private data class Box(
        val catalog: Map<String, OperatorCatalogEntity>,
        val entries: Map<String, OperatorEntry>,
        val updated: Instant?,
    )

    private fun box(account: SubAccount): Box {
        val rows = currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc(account.userId, account.accountId)
        if (rows.any { it.userId != account.userId || it.accountId != account.accountId }) notShared()
        val games = if (account.gameChangedAt == null) listOf("*", "universal", account.game) else listOf(account.game)
        val sources = games.mapNotNull { game -> rows.singleOrNull { it.game == game } }
        val catalog = catalogs.catalogReadOnly().filter { account.game in it.games && it.rarity in 3..5 }
            .groupBy { it.operatorId }.filterValues { it.size == 1 }.mapValues { it.value.single() }
        val entries = sources.flatMap { it.entries.toList() }.toMap().mapNotNull { (id, raw) ->
            val item = catalog[id] ?: return@mapNotNull null
            if (raw.level !in 0..100 || raw.elite !in 0..17 || raw.starLevel !in 0..(if (item.spOf == null) 31 else 5)) {
                return@mapNotNull null
            }
            val huaji = OperatorHuajiRules.read(raw, item)
            if (!huaji.owned) return@mapNotNull null
            val stats = raw.combatStats
            val limits = OperatorOddityRules.schema(item.rarity, null)
            val oddities = stats?.oddities.orEmpty().filter { (key, value) ->
                val max = when (key) {
                    "attack" -> limits.attack.max
                    "hp" -> limits.hp.max
                    "special" -> limits.special.max
                    else -> return@filter false
                }
                val n = value.current
                n.isFinite() && n >= 0 && n <= max && BigDecimal.valueOf(n).stripTrailingZeros().scale() <= if (key == "special") 1 else 0
            }
            id to raw.normalized().copy(
                huaji = huaji.copy(
                    stage = huaji.stage?.takeIf { it in 0..OperatorHuajiRules.maximum(item) },
                    awakened = huaji.awakened?.takeIf { OperatorHuajiRules.awakeningSupported(item) },
                ),
                combatStats = stats?.copy(oddities = oddities),
            )
        }.toMap()
        return Box(catalog, entries, sources.lastOrNull()?.updatedAt)
    }

    fun view(account: SubAccount, enhanced: Boolean, available: List<String>): OperatorShareViewResponse {
        val (catalog, entries, updated) = box(account)
        val growth = annotations.findAllByUserIdAndAccountIdOrderByOperatorIdAsc(account.userId, account.accountId)
            .filter { it.userId == account.userId && it.accountId == account.accountId &&
                (account.gameChangedAt == null || it.createdAt.isAfter(account.gameChangedAt)) }
            .associate { it.operatorId to it.growthState }
        val equipped = if (entries.isEmpty()) null else loadouts.findByUserIdAndAccountId(account.userId, account.accountId)
        if (equipped != null && (equipped.userId != account.userId || equipped.accountId != account.accountId)) notShared()
        val stars = if (equipped == null) null else states.findByUserIdAndAccountId(account.userId, account.accountId)
            ?.takeIf { it.belongsToGame(account) && it.generation == equipped.generation }
        val stones = equippedStones(equipped, stars)
        val calculated = if (enhanced && entries.isNotEmpty() && (equipped == null || stars != null) &&
            stars?.inventory.orEmpty().all { it.validShareStone() && catalogStone(it.kind, it.name) != null } &&
            stars?.inventory.orEmpty().distinctBy { it.instanceId }.size == stars?.inventory.orEmpty().size
        ) {
            panels.forShare(account.game, catalog, entries, stars, equipped)
        } else emptyMap()
        return OperatorShareViewResponse(
            game = account.game,
            catalogVersion = catalog.values.maxOfOrNull { it.catalogVersion }.orEmpty(),
            updatedAt = updated,
            entries = entries.mapValues { (id, entry) ->
                entry.publicEntry(
                    catalog.getValue(id), growth[id], stones[id],
                    display(entry, calculated[id], account.operatorPanelAutoFill),
                )
            },
            availableViews = available,
        )
    }

    private fun display(entry: OperatorEntry, panel: OperatorPanelResponse?, autoFill: Boolean): OperatorDisplayPanelResponse {
        val complete = panel?.status == "calculated" && panel.attack != null && panel.attack >= 0 && panel.hp != null && panel.hp >= 0
        fun select(manual: Long?, observed: Long?, calculated: Long?, mode: String?): Long? {
            val saved = manual?.takeIf { it >= 0 } ?: observed?.takeIf { it >= 0 }
            return if (complete && (mode == "auto" || (mode != "manual" && autoFill && saved == null))) calculated else saved
        }
        val stats = entry.combatStats
        return OperatorDisplayPanelResponse(
            select(stats?.manualAttack, stats?.observedAttack, panel?.attack, stats?.displayMode?.attack),
            select(stats?.manualHp, stats?.observedHp, panel?.hp, stats?.displayMode?.hp),
        )
    }

    private fun equippedStones(equipped: StarLoadoutCurrent?, stars: StarStateCurrent?): Map<String, List<OperatorShareStarStone>> {
        if (equipped == null) return emptyMap()
        val inventory = stars?.inventory.orEmpty().groupBy { it.instanceId }
        val occurrences = equipped.loadouts.flatMap { it.slots.values() }.mapNotNull { it.second }.groupingBy { it }.eachCount()
        return equipped.loadouts.groupBy { it.operatorId }.mapValues { (_, records) ->
            val item = records.singleOrNull() ?: return@mapValues emptyList()
            item.slots.values().mapNotNull { (slot, id) ->
                if (id.isNullOrBlank() || occurrences[id] != 1) return@mapNotNull null
                val stone = inventory[id]?.singleOrNull() ?: return@mapNotNull null
                val kind = if (slot.startsWith("main")) "main" else "support"
                if (stone.kind != kind || !stone.validShareStone()) return@mapNotNull null
                OperatorShareStarStone(catalogStone(kind, stone.name), slot.replace("support", "assist"), stone.level)
            }
        }
    }

    private fun OperatorEntry.publicEntry(
        catalog: OperatorCatalogEntity,
        growth: String?,
        equipped: List<OperatorShareStarStone>?,
        display: OperatorDisplayPanelResponse,
    ) = OperatorShareEntryDto(
        level = level, elite = elite, starLevel = starLevel, huaji = huaji,
        levelBreakthroughStage = OperatorLevelBreakthroughRules.read(level, levelBreakthroughStage),
        growthState = growth?.takeIf { it == "graduated" || it == "skip" } ?: "active",
        discLoadouts = discLoadouts.take(2).mapIndexed { index, loadout ->
            val discs = loadout.discs.mapNotNull { saved ->
                catalog.discs.singleOrNull { it.otName == saved.otName || saved.otName in it.aliases.orEmpty() }
            }.distinctBy { it.otName }.take(3).map { OperatorShareDisc(it.otName, it.abbreviation, it.color, it.desp) }
            OperatorShareDiscLoadout(
                (index + 1).toString(), "配置 ${index + 1}", discs,
                loadout.status.takeIf { it == "perfect" || it == "reroll" } ?: "unmarked",
            )
        },
        starStones = equipped ?: starStones.filter { STONE_SLOT.matches(it.type) && it.level in 0..60 }
            .groupBy { it.type }.values.mapNotNull { group ->
                val item = group.singleOrNull() ?: return@mapNotNull null
                val kind = if (item.type.startsWith("main")) "main" else "support"
                OperatorShareStarStone(catalogStone(kind, item.name), item.type, item.level)
            },
        combatStats = combatStats?.let { stats -> OperatorShareCombatStats(stats.oddities.mapValues { OperatorShareOddityValue(it.value.current) }) },
        displayPanel = display,
    )

    fun tags(account: SubAccount, visibleIds: Set<String>? = null): TagPreview? {
        val stored = organizations.findByUserIdAndAccountId(account.userId, account.accountId) ?: return null
        if (stored.userId != account.userId || stored.accountId != account.accountId || stored.revision <= 0 ||
            account.gameChangedAt?.let { !stored.updatedAt.isAfter(it) } == true
        ) return null
        val tags = try {
            mapper.readTree(stored.payloadJson)?.path("tags") ?: return null
        } catch (_: JsonProcessingException) {
            return null
        }
        if (!tags.isArray || tags.size() !in 1..20) return null
        val owned = visibleIds ?: box(account).entries.keys
        val names = tags.map { it.path("name").asText() }.groupingBy { it }.eachCount()
        val ids = tags.map { it.path("id").asText() }.groupingBy { it }.eachCount()
        val safe = tags.mapNotNull { item ->
            val name = item.path("name").textValue() ?: return@mapNotNull null
            val id = item.path("id").textValue() ?: return@mapNotNull null
            if (names[name] != 1 || ids[id] != 1 || !TAG_ID.matches(id) || name.length !in 1..40 ||
                name != name.trim() || UNSAFE_NAME.containsMatchIn(name)) return@mapNotNull null
            val members = item.path("operator_ids")
            if (!members.isArray) return@mapNotNull null
            val visible = members.mapNotNull { it.textValue()?.takeIf(owned::contains) }.distinct().sorted()
            if (visible.isEmpty()) null else OperatorShareTag("", name, visible)
        }.sortedWith { a, b -> java.util.Arrays.compare(a.name.codePoints().toArray(), b.name.codePoints().toArray()) }
            .mapIndexed { index, tag -> tag.copy(id = (index + 1).toString()) }
        if (safe.isEmpty()) return null
        return TagPreview(stored.revision, shareCodeDigest(mapper.writeValueAsString(safe.map { listOf(it.name, it.operatorIds) })), safe)
    }

    private companion object {
        val STONE_SLOT = Regex("(main|assist)[123]")
        val TAG_ID = Regex("[A-Za-z0-9_-]{1,80}")
        val UNSAFE_NAME = Regex("""(?i)[\p{Cc}\p{Cf}]|bearer\s|https?://|[0-9a-f]{32}|[0-9a-f]{8}-[0-9a-f-]{27}|(?:token|secret|password)\s*[:=]|[\w.+-]+@[\w.-]+""")
    }
}

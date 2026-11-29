package com.lhs.share.hub.service.battle

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.repository.BattlePresetRepository
import com.lhs.share.hub.repository.entity.BattlePreset
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.UUID

@Service
class BattlePresetService(
    private val repository: BattlePresetRepository,
    private val accounts: SubAccountService,
    private val mapper: ObjectMapper,
) {
    fun list(userId: String, accountId: String): ObjectNode {
        accounts.requireAccount(userId, accountId)
        val result = mapper.createObjectNode().put("limit", LIMIT)
        val presets = result.putArray("presets")
        repository.list(userId, accountId).forEach { presets.add(detail(it)) }
        return result
    }

    fun create(userId: String, accountId: String, body: JsonNode): ObjectNode {
        val game = accounts.requireAccount(userId, accountId).game
        val preset = validate(userId, accountId, UUID.randomUUID().toString(), 1, game, body)
        val saved = try {
            repository.insert(preset, LIMIT)
        } catch (_: DuplicateKeyException) {
            throw nameConflict()
        } ?: throw InventoryApiException(
            HttpStatus.CONFLICT,
            "battle_preset_limit",
            "每个账号最多保存 $LIMIT 个练度方案，请先删除不需要的方案",
        )
        return detail(saved)
    }

    fun update(userId: String, accountId: String, id: String, body: JsonNode): ObjectNode {
        accounts.requireAccount(userId, accountId)
        val revision = body.path("revision")
        if (!revision.isIntegralNumber || !revision.canConvertToLong() || revision.asLong() < 1) throw invalid("版本号")
        val previous = repository.find(userId, accountId, id) ?: throw notFound()
        val preset = validate(userId, accountId, id, revision.asLong(), previous.game, body)
        val saved = try {
            repository.update(preset)
        } catch (_: DuplicateKeyException) {
            throw nameConflict()
        }
        if (saved != null) return detail(saved)
        if (repository.find(userId, accountId, id) == null) throw notFound()
        throw InventoryApiException(
            HttpStatus.CONFLICT,
            "battle_preset_revision_conflict",
            "方案已在其他设备更新，请查看最新版本后重试",
        )
    }

    fun delete(userId: String, accountId: String, id: String) {
        accounts.requireAccount(userId, accountId)
        if (!repository.delete(userId, accountId, id)) throw notFound()
    }

    private fun validate(userId: String, accountId: String, id: String, revision: Long, game: String, body: JsonNode): BattlePreset {
        if (!body.isObject) throw invalid("正文")
        if (mapper.writeValueAsBytes(body).size > BattleDraftService.MAX_BYTES) throw invalid("方案不能超过 1 MB")
        if (body.path("game").textValue() != game) throw invalid("游戏不匹配")
        val name = text(body.path("name"), 120, "方案名称").trim()
        if (name.isEmpty()) throw invalid("请填写方案名称")
        val members = body.path("members")
        if (!members.isArray || members.size() !in 1..10) throw invalid("每个方案须有 1–10 位密探")
        val checked = mapper.createArrayNode()
        members.forEach { checked.add(member(it)) }
        val now = Instant.now().truncatedTo(ChronoUnit.MILLIS)
        return BattlePreset(id, userId, accountId, 0, name, game, checked.toString(), revision, now)
    }

    private fun member(node: JsonNode): ObjectNode {
        if (!node.isObject) throw invalid("密探配置")
        val name = text(node.path("name"), 40, "密探名称")
        if (name.isBlank()) throw invalid("密探名称不能为空")
        val result = mapper.createObjectNode().put("id", text(node.path("id"), 128, "密探 ID")).put("name", name)
        for (field in listOf("hp", "attack", "level", "elite", "huaji")) result.put(field, text(node.path(field), 30, "练度"))
        for (field in listOf("discs", "requiredDiscs", "forbiddenDiscs", "stars")) result.put(field, text(node.path(field), 300, "配装"))
        val discs = result.path("discs").asText().lineSequence().map(String::trim).filter(String::isNotEmpty).toList()
        if (discs.size > 3 || discs.distinct().size != discs.size) throw invalid("携带命盘最多三项且不能重复")
        val index = node.path("discIndex")
        if (!index.isIntegralNumber || !index.canConvertToInt() || index.asInt() !in 0..1) throw invalid("命盘组合序号")
        result.put("discIndex", index.asInt())
        val loadouts = node.path("discLoadouts")
        if (!loadouts.isArray || loadouts.size() > 2) throw invalid("命盘组合")
        val combinations = result.putArray("discLoadouts")
        for (loadout in loadouts) {
            val checked = combinations.addObject().put("name", text(loadout.path("name"), 300, "命盘组合名称"))
            val names = loadout.path("discNames")
            if (!names.isArray || names.size() > 3) throw invalid("命盘组合词条")
            val terms = checked.putArray("discNames")
            names.forEach { terms.add(text(it, 90, "命盘词条")) }
        }
        return result
    }

    private fun text(value: JsonNode, max: Int, label: String): String =
        value.textValue()?.takeIf { it.length <= max } ?: throw invalid(label)

    private fun detail(preset: BattlePreset): ObjectNode = mapper.createObjectNode()
        .put("id", preset.id).put("name", preset.name).put("game", preset.game)
        .put("revision", preset.revision).put("updated_at", preset.updatedAt.toString())
        .set<ObjectNode>("members", mapper.readTree(preset.membersJson))

    private fun invalid(label: String) =
        InventoryApiException(HttpStatus.BAD_REQUEST, "battle_preset_invalid", "方案格式无效：$label")

    private fun nameConflict() =
        InventoryApiException(HttpStatus.CONFLICT, "battle_preset_name_conflict", "已存在同名练度方案")

    private fun notFound() =
        InventoryApiException(HttpStatus.NOT_FOUND, "battle_preset_not_found", "练度方案不存在或已被删除")

    companion object {
        const val LIMIT = 50
    }
}

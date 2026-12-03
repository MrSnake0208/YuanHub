package com.lhs.share.hub.service.battlepanel

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.http.HttpStatus

/** 草稿允许未填数值；计算时仍通过完整的入战输入校验。 */
internal fun validateBattlePanelDraft(node: JsonNode) {
    fun requireDraft(valid: Boolean) {
        if (!valid) throw InventoryApiException(HttpStatus.BAD_REQUEST, "battle_draft_invalid", "入战面板草稿格式无效")
    }
    fun scalar(value: JsonNode) = value.isNull || value.isNumber || (value.isTextual && value.asText().length <= 32)
    requireDraft(
        node.path("format").asText() == "yuanhub-battle-panel-draft" && node.path("version").isIntegralNumber &&
            node.path("version").asInt() == 1,
    )
    requireDraft(node.path("game").asText() == "代号鸢")
    requireDraft(node.path("rules_version").isTextual && node.path("rules_version").asText().length <= 100)
    val workspace = node.path("workspace")
    val slots = workspace.path("slots")
    val members = workspace.path("drafts")
    val imported = workspace.path("imported")
    requireDraft(workspace.isObject && slots.isArray && slots.size() <= 5 && members.isObject && members.size() <= 130)
    requireDraft(
        slots.all { it.isIntegralNumber && it.canConvertToInt() && it.asInt() > 0 } &&
            slots.map { it.asInt() }.distinct().size == slots.size(),
    )
    requireDraft(slots.all { members.has(it.asText()) })
    requireDraft(imported.isObject && imported.size() <= 130 && imported.fieldNames().asSequence().all { members.has(it) })
    requireDraft(workspace.path("active").isIntegralNumber && workspace.path("active").asInt() in 0..minOf(4, slots.size()))
    requireDraft(workspace.path("starColor").asText() in setOf("all", "blue", "purple", "orange"))
    requireDraft(scalar(workspace.path("enemies")) && scalar(workspace.path("hanLayers")))
    members.fields().forEach { (id, member) ->
        requireDraft(
            id.toIntOrNull()?.let { it > 0 && it.toString() == id } == true && member.isObject && member.path("id").isIntegralNumber &&
                member.path("id").asText() == id,
        )
        requireDraft(listOf("level", "breakthrough", "potential", "star", "energy_cap", "entry_energy").all { scalar(member.path(it)) })
        requireDraft(member.path("awakened").isBoolean || member.path("awakened").isNull)
        val discs = member.path("discs")
        val stones = member.path("stones")
        requireDraft(
            discs.isArray && discs.size() <= 3 && discs.all { it.isIntegralNumber } && discs.toList().distinct().size == discs.size(),
        )
        requireDraft(
            stones.isArray && stones.size() <= 6 &&
                stones.all { stone -> stone.isObject && listOf("id", "level", "breakthrough").all { scalar(stone.path(it)) } },
        )
        requireDraft(member.path("oddities").isObject && member.path("oddities").size() <= 4 && member.path("oddities").all(::scalar))
        val base = member.path("base_override")
        requireDraft(base.isNull || (base.isObject && base.size() <= 4 && base.all(::scalar)))
    }
    imported.forEach { item ->
        requireDraft(item.isObject && item.path("training").isBoolean)
        requireDraft(item.path("discIndex").isNull || (item.path("discIndex").isIntegralNumber && item.path("discIndex").asInt() in 0..1))
        for (key in listOf("missing", "notes")) {
            val list = item.path(key)
            requireDraft(list.isArray && list.size() <= 20 && list.all { it.isTextual && it.asText().length <= 500 })
        }
    }
}

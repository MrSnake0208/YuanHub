package com.lhs.share.hub.service.nav

import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.nav.response.NavPreferencesResponse
import com.lhs.share.hub.repository.NavPreferencesRepository
import com.lhs.share.hub.repository.entity.NavPreferences
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.web.server.ResponseStatusException
import java.time.Clock

@Service
class NavPreferencesService(
    private val repository: NavPreferencesRepository,
    mapper: ObjectMapper,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val reader = mapper.readerFor(JsonNode::class.java)
        .with(DeserializationFeature.FAIL_ON_READING_DUP_TREE_KEY, DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
    private val modes = setOf("desktop", "mobile")
    private val fields = setOf("schema_version", "expected_version", "hidden_items")
    private val items = setOf(
        "operator", "recruitment", "inventory", "star", "cart", "stronghold", "taishan", "battle_images", "battle_panel",
        "calendar", "achievement", "bonds",
    )

    fun get(userId: String, mode: String): NavPreferencesResponse {
        validateMode(mode)
        return repository.find(userId, mode)?.toResponse() ?: NavPreferencesResponse(mode)
    }

    fun save(userId: String, mode: String, bytes: ByteArray): NavPreferencesResponse {
        validateMode(mode)
        val body = try {
            reader.readValue<JsonNode>(bytes)
        } catch (_: JsonProcessingException) {
            invalid("导航设置必须为合法且无重复字段的JSON")
        }
        if (body == null || !body.isObject || body.fieldNames().asSequence().toSet() != fields) invalid("请求字段不正确")
        val schema = body.path("schema_version")
        if (!schema.isIntegralNumber || !schema.canConvertToInt() || schema.intValue() != 1) invalid("不支持的导航配置版本")
        val version = body.path("expected_version")
        if (!version.isIntegralNumber || !version.canConvertToLong() || version.longValue() !in 0L until 9007199254740991L) {
            invalid("expected_version必须为有效的非负整数")
        }
        val hidden = body.path("hidden_items")
        if (!hidden.isArray || hidden.size() > items.size || hidden.any { !it.isTextual || it.textValue() !in items }) {
            invalid("隐藏入口不正确")
        }
        val ids = hidden.map { it.textValue() }
        if (ids.distinct().size != ids.size) invalid("隐藏入口不能重复")
        val record = repository.replace(userId, mode, version.longValue(), ids.sorted(), clock.instant())
            ?: throw ResponseStatusException(HttpStatus.CONFLICT, "这套导航设置已更新，请读取最新设置后重试")
        return record.toResponse()
    }

    private fun validateMode(mode: String) {
        if (mode !in modes) invalid("布局类型必须为desktop或mobile")
    }

    private fun NavPreferences.toResponse() = NavPreferencesResponse(layoutMode, hiddenItems, schemaVersion, version, updatedAt)

    private fun invalid(message: String): Nothing = throw ResponseStatusException(HttpStatus.UNPROCESSABLE_ENTITY, message)
}

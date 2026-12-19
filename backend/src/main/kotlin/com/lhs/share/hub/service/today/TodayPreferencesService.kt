package com.lhs.share.hub.service.today

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.today.response.TodayPreferencesResponse
import com.lhs.share.hub.repository.TodayPreferencesRepository
import com.lhs.share.hub.repository.entity.TodayPreferences
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.web.server.ResponseStatusException
import java.time.Clock

@Service
class TodayPreferencesService(
    private val repository: TodayPreferencesRepository,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val modes = setOf("desktop", "mobile")
    private val modules = setOf("daily_rewards", "highlights", "key_resources", "checklist", "activities", "redeem_codes", "training", "private_items")
    private val optionalModules = setOf("recent_harvest")
    private val sortableModules = (modules - setOf("daily_rewards", "highlights")) + optionalModules

    fun get(userId: String, mode: String): TodayPreferencesResponse {
        validateMode(mode)
        val record = repository.find(userId, mode) ?: return TodayPreferencesResponse(mode)
        return response(record)
    }

    fun save(userId: String, mode: String, body: JsonNode): TodayPreferencesResponse {
        validateMode(mode)
        val fields = setOf("schema_version", "expected_version", "hidden_modules")
        val suppliedFields = body.fieldNames().asSequence().toSet()
        val allowedFields = fields + setOf("shown_modules", "module_columns")
        if (!body.isObject || !suppliedFields.containsAll(fields) || !allowedFields.containsAll(suppliedFields)) {
            invalid("请求字段不正确")
        }
        val schema = body.path("schema_version")
        if (!schema.isIntegralNumber || schema.intValue() != 1 || !schema.canConvertToInt()) invalid("不支持的首页配置版本")
        val version = body.path("expected_version")
        if (!version.isIntegralNumber || !version.canConvertToLong() || version.longValue() !in 0L until 9007199254740991L) {
            invalid("expected_version必须为有效的非负整数")
        }
        val hidden = body.path("hidden_modules")
        if (!hidden.isArray || hidden.size() > modules.size || hidden.any { !it.isTextual || it.textValue() !in modules }) {
            invalid("隐藏模块不正确")
        }
        val ids = hidden.map { it.textValue() }
        if (ids.distinct().size != ids.size) invalid("隐藏模块不能重复")
        val shown = body.get("shown_modules")?.let { values ->
            if (!values.isArray || values.size() > optionalModules.size ||
                values.any { !it.isTextual || it.textValue() !in optionalModules }
            ) {
                invalid("显示模块不正确")
            }
            val shownIds = values.map { it.textValue() }
            if (shownIds.distinct().size != shownIds.size) invalid("显示模块不能重复")
            shownIds.sorted()
        }
        val columnCount = if (mode == "desktop") 2 else 1
        val columns = body.get("module_columns")?.let { values ->
            if (!values.isArray || (values.size() != 0 && values.size() != columnCount) || values.any { !it.isArray }) {
                invalid("模块排序列数或格式不正确")
            }
            val seen = mutableSetOf<String>()
            values.map { column ->
                column.map { value ->
                    if (!value.isTextual || value.textValue() !in sortableModules) invalid("排序模块不正确")
                    val id = value.textValue()
                    if (!seen.add(id)) invalid("排序模块不能重复")
                    id
                }
            }
        }
        val record = repository.replace(userId, mode, version.longValue(), ids.sorted(), clock.instant(), shown, columns)
            ?: throw ResponseStatusException(HttpStatus.CONFLICT, "该端设置已在另一设备更新，请读取最新设置后核对并重试")
        return response(record)
    }

    private fun response(record: TodayPreferences) = TodayPreferencesResponse(
        layoutMode = record.layoutMode,
        hiddenModules = record.hiddenModules,
        schemaVersion = record.schemaVersion,
        version = record.version,
        updatedAt = record.updatedAt,
        shownModules = record.shownModules,
        moduleColumns = record.moduleColumns,
    )

    private fun validateMode(mode: String) {
        if (mode !in modes) invalid("布局类型必须为desktop或mobile")
    }

    private fun invalid(message: String): Nothing = throw ResponseStatusException(HttpStatus.UNPROCESSABLE_ENTITY, message)
}

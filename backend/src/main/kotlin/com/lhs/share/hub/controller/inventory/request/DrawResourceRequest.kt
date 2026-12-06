package com.lhs.share.hub.controller.inventory.request

import com.fasterxml.jackson.annotation.JsonInclude
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.annotation.JsonSerialize
import com.fasterxml.jackson.databind.ser.std.ToStringSerializer
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.http.HttpStatus
import java.time.Instant
import java.time.OffsetDateTime
import java.time.format.DateTimeParseException
import java.time.temporal.ChronoUnit

data class DrawResourceRequest(
    val accountId: String,
    val game: String,
    val operationId: String,
    val expectedInventoryRevision: Long,
    val action: String,
    @get:JsonInclude(JsonInclude.Include.NON_NULL)
    val ticketId: String?,
    @get:JsonInclude(JsonInclude.Include.NON_NULL)
    val quantity: Long?,
    val channel: String,
    // An omitted time must serialize exactly like the original eight-field retry identity.
    @get:JsonInclude(JsonInclude.Include.NON_NULL)
    @get:JsonSerialize(using = ToStringSerializer::class)
    val occurredAt: Instant? = null,
    // Null is the canonical item identity, including retries written before entity_type existed.
    @get:JsonInclude(JsonInclude.Include.NON_NULL)
    val entityType: String? = null,
    @get:JsonInclude(JsonInclude.Include.NON_NULL)
    val entries: List<DrawResourceEntry>? = null,
) {
    companion object {
        const val MAX_AGENT_ENTRIES = 100
        private val timestamp = Regex("""\d{4}-\d{2}-\d{2}[Tt]\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:[Zz]|[+-]\d{2}:\d{2})""")

        fun parse(body: JsonNode): DrawResourceRequest {
            if (!body.isObject) invalid()
            fun text(key: String, from: JsonNode = body): String {
                val node = from[key]
                if (node == null || !node.isTextual || node.textValue().isBlank() || node.textValue().length > 128) invalid()
                return node.textValue()
            }
            fun number(key: String, from: JsonNode = body): Long {
                val node = from[key]
                if (node == null || !node.isIntegralNumber || !node.canConvertToLong()) invalid()
                return node.longValue()
            }
            val action = text("action")
            val entityType = when (val type = body["entity_type"]?.let { text("entity_type") }) {
                null, "item" -> null
                "agent" -> type
                else -> invalid("资源类型必须为 item 或 agent")
            }
            val common = setOf(
                "account_id",
                "game",
                "operation_id",
                "expected_inventory_revision",
                "action",
                "channel",
                "occurred_at",
                "entity_type",
            )
            val fields = if (entityType == "agent") common + "entries" else common + setOf("ticket_id", "quantity")
            if (body.fieldNames().asSequence().any { it !in fields }) invalid()
            val entries = if (entityType == "agent") {
                val list = body["entries"]
                if (list == null || !list.isArray || list.size() !in 1..MAX_AGENT_ENTRIES) invalid("请选择 1–100 位密探")
                val ids = mutableSetOf<String>()
                list.map { entry ->
                    if (!entry.isObject || entry.fieldNames().asSequence().toSet() != setOf("id", "quantity")) invalid()
                    val id = text("id", entry)
                    if (!ids.add(id)) invalid("密探 $id 重复")
                    DrawResourceEntry(id, number("quantity", entry))
                }
            } else {
                null
            }
            val occurredAt = body["occurred_at"]?.let {
                if (action != "use" && action != "exchange") invalid("仅使用和兑换支持补录时间")
                val value = it.textValue().orEmpty()
                if (!timestamp.matches(value)) invalid("发生时间须为带时区的 RFC 3339 日期时间")
                val instant = try {
                    OffsetDateTime.parse(value).toInstant()
                } catch (_: DateTimeParseException) {
                    invalid("发生日期或时间无效")
                }
                if (instant.isAfter(Instant.now())) invalid("发生时间不能晚于现在")
                instant.truncatedTo(ChronoUnit.MILLIS)
            }
            return DrawResourceRequest(
                text("account_id"),
                text("game"),
                text("operation_id"),
                number("expected_inventory_revision"),
                action,
                if (entries == null) text("ticket_id") else null,
                if (entries == null) number("quantity") else null,
                text("channel"),
                occurredAt,
                entityType,
                entries,
            )
        }

        private fun invalid(message: String = "请完整填写有效的资源操作，数量和版本必须为整数"): Nothing = throw InventoryApiException(
            HttpStatus.UNPROCESSABLE_ENTITY,
            "draw_resource_invalid_request",
            message,
        )
    }
}

data class DrawResourceEntry(val id: String, val quantity: Long)

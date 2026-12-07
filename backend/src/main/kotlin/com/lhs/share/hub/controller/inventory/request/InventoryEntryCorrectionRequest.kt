package com.lhs.share.hub.controller.inventory.request

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.http.HttpStatus

data class InventoryEntryCorrectionRequest(val count: JsonNode?, val expectedCount: JsonNode?) {
    fun countValue() = integer(count, "count")
    fun expectedValue() = integer(expectedCount, "expected_count")

    private fun integer(node: JsonNode?, field: String): Long {
        if (node == null || !node.isIntegralNumber || !node.canConvertToLong()) {
            throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", "$field 必须为整数")
        }
        return node.longValue()
    }
}

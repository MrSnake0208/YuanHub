package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import io.mockk.mockk
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import java.security.MessageDigest

class RecruitmentDigestTest {
    private val mapper = jacksonObjectMapper().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val sample = mapper.readTree(
        """
        {
          "密探🎯": "中文😀\n\"引号\"\\反斜线\t\u0001",
          "z": [{"b": {}, "a": [3, 1, null, false, [], {"乙": -2.5, "a": true}]}],
          "a": {"z": [], "a": {}}
        }
        """.trimIndent(),
    )

    @Test
    fun `sync digest matches UTF-8 of the original JSON string across writer buffers`() {
        val document = "招募😀\n\"\\".repeat(4097)
        val values = listOf(sample, document, listOf(mapOf("raw" to document), sample), mapper.createObjectNode(), mapper.createArrayNode())
        values.forEach { value ->
            assertEquals(syncDigest(mapper.writeValueAsString(value)), syncDigest(mapper, value))
        }
    }

    @Test
    fun `command hash matches recursively sorted JSON bytes and preserves array order`() {
        val service = RecruitmentService(mockk(), mockk(), mockk(), mockk(), mockk(), mapper, mockk())
        fun canonical(value: JsonNode): JsonNode = when {
            value.isObject -> mapper.createObjectNode().also { target ->
                value.fieldNames().asSequence().sorted().forEach { target.set<JsonNode>(it, canonical(value.path(it))) }
            }
            value.isArray -> mapper.createArrayNode().also { target -> value.forEach { target.add(canonical(it)) } }
            else -> value
        }
        listOf(sample, sample.path("z"), sample.path("密探🎯"), mapper.createObjectNode(), mapper.createArrayNode()).forEach { node ->
            val bytes = mapper.writeValueAsBytes(canonical(node))
            val expected = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
            assertEquals(expected, service.hash(node))
        }
    }
}

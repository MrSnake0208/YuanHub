package com.lhs.share.hub.controller.account.request

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.service.sharing.notShared
import com.lhs.share.hub.service.sharing.shareInvalid
import jakarta.servlet.http.HttpServletRequest
import java.io.IOException
import java.util.Collections

private val shareJson = ObjectMapper()
    .enable(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)
    .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)

fun HttpServletRequest.shareVersion(): String? = Collections.list(getHeaders("If-Match")).singleOrNull()

/** 不经过 Jackson 的字符串/布尔值隐式转换，也不把原始输入转入校验错误。 */
fun HttpServletRequest.shareFields(vararg fields: String, publicView: Boolean = false): JsonNode {
    fun invalid(): Nothing = if (publicView) notShared() else shareInvalid()
    val input = try {
        val data = inputStream.readNBytes(2049)
        if (data.size > 2048) invalid()
        shareJson.readTree(data)
    } catch (_: IOException) {
        invalid()
    }
    if (input == null || !input.isObject || input.fieldNames().asSequence().toSet() != fields.toSet()) invalid()
    return input
}

fun HttpServletRequest.publicShareCode(): String {
    if (queryString != null) notShared()
    return shareFields("code", publicView = true)["code"].textValue() ?: notShared()
}

package com.lhs.share.hub.service

import com.fasterxml.jackson.databind.ObjectMapper
import org.springframework.beans.factory.annotation.Value
import org.springframework.core.io.ClassPathResource
import org.springframework.stereotype.Component
import java.net.URI

private const val DEFAULT_HOST = "patchwiki.biligame.com"

@Component
class CatalogImageLinks(
    private val mapper: ObjectMapper,
    @Value("\${share.catalog.image-hosts:$DEFAULT_HOST}") hosts: String = DEFAULT_HOST,
) {
    val allowedHosts = hosts.split(',').map { it.trim().lowercase() }.filter { it.isNotEmpty() }.toSet()
    private val defaults by lazy {
        ClassPathResource("catalog-image-links.json").inputStream.use { mapper.readTree(it) }
    }

    fun initial(group: String, id: String): String? = visible(defaults.path(group).get(id)?.asText())

    fun <T> initialCrop(group: String, id: String, type: Class<T>): T =
        mapper.treeToValue(defaults.path("${group}Crop").path(id), type)

    // null 允许首次补齐，空串表示管理员已清除，后续初始化不再补回。
    fun visible(value: String?): String? = value?.takeIf { it.isNotBlank() && allowed(it) }

    fun allowed(value: String): Boolean {
        val uri = runCatching { URI(value) }.getOrNull() ?: return false
        val host = uri.host?.lowercase() ?: return false
        return uri.scheme.equals("https", ignoreCase = true) && uri.rawUserInfo == null && host in allowedHosts
    }
}

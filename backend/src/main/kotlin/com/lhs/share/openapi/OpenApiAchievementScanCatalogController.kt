package com.lhs.share.openapi

import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.SerializationFeature
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.hub.service.achievement.AchievementCatalogService
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.context.request.WebRequest
import java.security.MessageDigest
import java.util.HexFormat

@RestController
class OpenApiAchievementScanCatalogController(
    private val catalogs: AchievementCatalogService,
    private val mapper: ObjectMapper,
) {
    @AccessLimit(times = 60, second = 60, byIp = true)
    @GetMapping("/open-api/achievements/scan-catalog", produces = [MediaType.APPLICATION_JSON_VALUE])
    fun catalog(@RequestParam(required = false) game: String?, request: WebRequest): ResponseEntity<ByteArray> {
        val published = catalogs.catalog(game.orEmpty())
        // Keep the public projection independent of additions to the full, key-protected catalog.
        val categories = published.categories.associate { it.categoryId to it.name }
        val document = mapOf(
            "game" to published.game,
            "catalog_version" to published.catalogVersion,
            "categories" to categories.map { (id, name) -> mapOf("category_id" to id, "name" to name) },
            "entries" to published.entries.filter { it.categoryId in categories }.map {
                mapOf(
                    "achievement_id" to it.achievementId,
                    "category_id" to it.categoryId,
                    "name" to it.name,
                    "condition" to it.condition,
                    "target" to it.target,
                )
            },
        )
        val bytes = mapper.writer().without(SerializationFeature.INDENT_OUTPUT).writeValueAsBytes(document)
        val etag = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes))
        val unchanged = request.checkNotModified(etag)
        return ResponseEntity.status(if (unchanged) HttpStatus.NOT_MODIFIED else HttpStatus.OK)
            .eTag(etag)
            .header("Cache-Control", "public, no-cache")
            .contentType(MediaType.APPLICATION_JSON)
            .body(if (unchanged) null else bytes)
    }
}

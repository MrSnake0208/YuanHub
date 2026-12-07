package com.lhs.share.hub.controller.inventory

import com.lhs.share.hub.service.inventory.ItemCatalogAdminService
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RestController
import java.time.Duration

@RestController
class ItemCatalogIconController(private val service: ItemCatalogAdminService) {
    @GetMapping("/v1/inventory/catalog/icons/{id}/{revision}.png", produces = [MediaType.IMAGE_PNG_VALUE])
    fun icon(@PathVariable id: String, @PathVariable revision: String): ResponseEntity<ByteArray> {
        val icon = service.icon(id, revision) ?: return ResponseEntity.notFound().build()
        return ResponseEntity.ok()
            .cacheControl(CacheControl.maxAge(Duration.ofDays(1)).cachePublic())
            .contentType(MediaType.IMAGE_PNG)
            .body(icon)
    }
}

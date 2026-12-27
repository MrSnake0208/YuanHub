package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.achievement.AchievementScanRequest
import com.lhs.share.hub.service.achievement.AchievementService
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RestController

@RestController
class OpenApiAchievementSyncController(private val tokens: OpenApiTokenService, private val service: AchievementService) {
    @RequireOpenApiToken
    @PostMapping(
        "/open-api/achievements/sync",
        consumes = [MediaType.APPLICATION_JSON_VALUE],
        produces = [MediaType.APPLICATION_JSON_VALUE],
    )
    fun sync(@RequestHeader(value = "Authorization", required = false) auth: String?, @RequestBody body: JsonNode): ResponseEntity<*> {
        val principal = tokens.validateAuthorization(auth, OpenApiPermission.ACHIEVEMENT_SYNC_WRITE)
        val result = service.syncScan(principal.userId, principal.accountId, AchievementScanRequest.decode(body))
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(result))
    }
}

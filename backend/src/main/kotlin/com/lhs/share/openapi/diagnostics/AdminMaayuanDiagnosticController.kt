package com.lhs.share.openapi.diagnostics

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import jakarta.validation.Valid
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PatchMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RequireJwt
@RestController
@RequestMapping("/v1/admin/maayuan-diagnostics")
class AdminMaayuanDiagnosticController(private val center: MaayuanDiagnosticCenterService, private val helper: AuthenticationHelper) {
    @GetMapping("/issues")
    fun issues(
        @RequestParam(defaultValue = "NEW") status: String,
        @RequestParam(required = false) reason: String?,
        @RequestParam(required = false) q: String?,
        @RequestParam(defaultValue = "lastSeen") sort: String,
        @RequestParam(defaultValue = "1") page: Int,
        @RequestParam(defaultValue = "20") pageSize: Int,
        @RequestParam(required = false) feature: String?,
        @RequestParam(required = false) resourceVersion: String?,
    ) = authorized {
        success(
            center.list(status, reason, q, sort, page, pageSize, includeTrace = true, feature = feature, resourceVersion = resourceVersion),
        )
    }

    @GetMapping("/issues/{id}")
    fun issue(@PathVariable id: String, @RequestParam(required = false) resourceVersion: String?) = authorized {
        success(center.detail(id, includeTrace = true, resourceVersion = resourceVersion))
    }

    @GetMapping("/events")
    fun events(
        @RequestParam feature: String,
        @RequestParam(required = false) after: String?,
        @RequestParam(required = false) cursor: String?,
        @RequestParam(defaultValue = "50") pageSize: Int,
    ) = authorized {
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(center.events(feature, after, cursor, pageSize)))
    }

    @GetMapping("/events/{eventId}")
    fun event(@PathVariable eventId: String) = authorized {
        ResponseEntity.ok()
            .cacheControl(CacheControl.noStore())
            .body(success(center.event(eventId, includeTrace = true)))
    }

    @GetMapping("/events/{eventId}/media/{assetId}", produces = [MediaType.ALL_VALUE])
    fun media(@PathVariable eventId: String, @PathVariable assetId: String) = authorized { center.mediaResponse(eventId, assetId) }

    @GetMapping("/events/{eventId}/log", produces = ["text/plain; charset=utf-8"])
    fun log(@PathVariable eventId: String) = authorized { center.logResponse(eventId) }

    @PatchMapping("/issues/{id}")
    fun update(
        @PathVariable id: String,
        @Valid @RequestBody request: DiagnosticIssueUpdateRequest,
        @RequestParam(required = false) resourceVersion: String?,
    ) = authorized {
        success(center.update(id, helper.requireUserId(), request, resourceVersion))
    }

    private fun <T> authorized(action: () -> T): T {
        center.requireAccess(helper.requireUserId())
        return action()
    }
}

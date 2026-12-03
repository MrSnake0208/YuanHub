package com.lhs.share.hub.controller.calendar

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.calendar.request.CalendarSubscriptionRequestDecoder
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.calendar.ActivityCalendarRewardService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@Tag(name = "Activity Calendar Rewards")
@RequireJwt
@RestController
@RequestMapping("/v1/activity-calendar/rewards", produces = [MediaType.APPLICATION_JSON_VALUE])
class ActivityCalendarRewardController(
    private val service: ActivityCalendarRewardService,
    private val helper: AuthenticationHelper,
    private val authorization: AdminAuthorizationService,
) {
    @GetMapping("/{eventId}")
    fun display(@PathVariable eventId: String) = helper.requireUserId().let { success(service.display(eventId)) }

    @GetMapping("/{eventId}/edit")
    fun editor(@PathVariable eventId: String) = requireEditor().let { success(service.editor(eventId)) }

    @GetMapping("/{eventId}/copy-sources/{sourceId}")
    fun copyText(@PathVariable eventId: String, @PathVariable sourceId: String) =
        requireEditor().let { success(service.copyText(eventId, sourceId)) }

    @PostMapping("/{eventId}/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(@PathVariable eventId: String, @RequestBody body: JsonNode) = requireEditor().let {
        val (text, version) = CalendarSubscriptionRequestDecoder.rewardText(body)
        success(service.preview(eventId, text, version))
    }

    @PutMapping("/{eventId}", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun save(@PathVariable eventId: String, @RequestBody body: JsonNode) = requireEditor().let { actor ->
        val (text, version) = CalendarSubscriptionRequestDecoder.rewardText(body)
        success(service.save(actor, eventId, text, version))
    }

    private fun requireEditor() = helper.requireUserId().also {
        authorization.requirePermission(it, AdminPermission.ACTIVITY_REWARD_WRITE)
    }
}

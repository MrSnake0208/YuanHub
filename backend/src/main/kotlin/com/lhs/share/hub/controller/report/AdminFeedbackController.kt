package com.lhs.share.hub.controller.report

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.report.request.FeedbackMergeRequest
import com.lhs.share.hub.controller.report.request.FeedbackPublicStatusRequest
import com.lhs.share.hub.controller.report.request.FeedbackPublishRequest
import com.lhs.share.hub.controller.report.request.FeedbackTypeUpdateRequest
import com.lhs.share.hub.controller.report.request.FeedbackVersionRequest
import com.lhs.share.hub.controller.report.response.AdminFeedbackDetailResponse
import com.lhs.share.hub.controller.report.response.FeedbackReportListResponse
import com.lhs.share.hub.controller.report.response.FeedbackReportResponse
import com.lhs.share.hub.controller.report.response.FeedbackUnreadItem
import com.lhs.share.hub.controller.report.response.FeedbackVersionOptionResponse
import com.lhs.share.hub.repository.FeedbackDiagnosticFilter
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.service.report.FeedbackPublicAdministrationService
import com.lhs.share.hub.service.report.FeedbackReportService
import com.lhs.share.hub.service.report.FeedbackWorkflowService
import com.lhs.share.service.UserService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.tags.Tag
import jakarta.validation.Valid
import jakarta.validation.constraints.Size
import org.springframework.http.CacheControl
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PatchMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

/**
 * 反馈公开管理接口(管理员)。
 *
 * 权限沿用反馈板块管理权限;非管理员返回业务 status_code=403。
 * 所有接口返回更新后的内部工单详情,便于工作台直接刷新面板。
 */
@Tag(name = "Feedback Admin", description = "反馈公开管理与重复合并")
@RequireJwt
@RestController
@RequestMapping("/v1/admin/feedback")
class AdminFeedbackController(
    private val administrationService: FeedbackPublicAdministrationService,
    private val feedbackReportService: FeedbackReportService,
    private val workflowService: FeedbackWorkflowService,
    private val helper: AuthenticationHelper,
    private val userService: UserService,
) {
    data class AssignmentRequest(val targetUserId: String, val reason: String)
    data class ChangeAreaRequest(val workArea: String, val note: String)
    data class ParkRequest(val reason: String? = null, @field:Size(max = 1000) val reply: String? = null)
    data class MarkReadRequest(val messageId: String)

    @Operation(summary = "获取授权工单详情", description = "提交人邮箱仅在此后台详情返回，无邮箱时为 null。")
    @GetMapping("/{id}")
    fun detail(@PathVariable id: String): ResponseEntity<ApiResult<AdminFeedbackDetailResponse>> {
        val detail = feedbackReportService.getById(helper.requireUserId(), id, adminMode = true, includeParking = true)
        val reporterId = detail.reporter.id
        val email = userService.findByUsersId(listOf(reporterId))[reporterId]?.email?.takeIf { it.isNotBlank() }
        return ResponseEntity.ok()
            .cacheControl(CacheControl.noStore())
            .body(success(AdminFeedbackDetailResponse(detail, email)))
    }

    @Operation(
        summary = "查询授权反馈队列",
        description = "PENDING 为待回复、FOLLOWING 为无需回复；两者均排除搁置。PARKED 单独列出搁置工单。" +
            "保留 UNASSIGNED、CLAIMED、CLOSED、ALL；mine 按负责人筛选（UNASSIGNED 除外）。" +
            "needsReply 仍只用于 CLAIMED；队列计数使用相同筛选条件下的 total。",
    )
    @GetMapping("/queue")
    fun queue(
        @RequestParam(defaultValue = "UNASSIGNED") queue: String,
        @RequestParam(defaultValue = "1") page: Int,
        @RequestParam(defaultValue = "20") pageSize: Int,
        @RequestParam(required = false) workArea: String?,
        @RequestParam(required = false) type: String?,
        @RequestParam(required = false) q: String?,
        @RequestParam(defaultValue = "updatedAt") sortBy: String = "updatedAt",
        @RequestParam(defaultValue = "desc") sortOrder: String = "desc",
        @RequestParam(required = false) spaceId: String? = null,
        @RequestParam(required = false) source: String? = null,
        @RequestParam(required = false) feature: String? = null,
        @RequestParam(required = false) outcome: String? = null,
        @RequestParam(required = false) issueCode: String? = null,
        @RequestParam(required = false) operatorId: String? = null,
        @RequestParam(required = false) resourceVersion: String? = null,
        @RequestParam(defaultValue = "false") diagnosticCounts: Boolean = false,
        @RequestParam(required = false) reason: String? = null,
        @RequestParam(defaultValue = "false") mine: Boolean = false,
        @RequestParam(defaultValue = "false") needsReply: Boolean = false,
    ): ApiResult<FeedbackReportListResponse> = success(
        feedbackReportService.list(
            helper.requireUserId(), page, pageSize, null, type, workArea, null, false, null, q, sortBy, sortOrder, queue, spaceId,
            FeedbackDiagnosticFilter(
                source,
                feature,
                outcome,
                issueCode,
                operatorId,
                resourceVersion,
                diagnosticCounts,
                reason = reason,
            ).takeUnless { it == FeedbackDiagnosticFilter() },
            assignedToMe = mine,
            needsReply = needsReply,
            managementQueue = true,
        ),
    )

    @GetMapping("/queue/unread-summary")
    fun unreadSummary(): ApiResult<List<FeedbackUnreadItem>> = success(feedbackReportService.unreadSummary(helper.requireUserId()))

    @PostMapping("/{id}/claim")
    fun claim(@PathVariable id: String): ApiResult<FeedbackReportResponse> {
        val actor = helper.requireUserId()
        workflowService.claim(actor, id)
        return success(feedbackReportService.getById(actor, id, adminMode = true))
    }

    @PostMapping("/{id}/assign")
    fun assign(@PathVariable id: String, @RequestBody request: AssignmentRequest): ApiResult<FeedbackReportResponse> {
        val actor = helper.requireUserId()
        workflowService.assign(actor, id, request.targetUserId, request.reason)
        return success(feedbackReportService.getById(actor, id, adminMode = true))
    }

    @PostMapping("/{id}/work-area")
    fun changeArea(@PathVariable id: String, @RequestBody request: ChangeAreaRequest): ApiResult<FeedbackReportResponse> {
        val actor = helper.requireUserId()
        workflowService.changeArea(actor, id, request.workArea, request.note)
        return success(feedbackReportService.getById(actor, id, adminMode = true))
    }

    @GetMapping("/{id}/events")
    fun events(@PathVariable id: String): ApiResult<List<FeedbackWorkflowEvent>> =
        success(workflowService.events(helper.requireUserId(), id))

    @PostMapping("/{id}/park")
    fun park(@PathVariable id: String, @Valid @RequestBody(required = false) request: ParkRequest?): ApiResult<FeedbackReportResponse> {
        val actor = helper.requireUserId()
        workflowService.park(actor, id, request?.reason, request?.reply)
        return success(feedbackReportService.getById(actor, id, adminMode = true, includeParking = true))
    }

    @PostMapping("/{id}/unpark")
    fun unpark(@PathVariable id: String): ApiResult<FeedbackReportResponse> {
        val actor = helper.requireUserId()
        workflowService.unpark(actor, id)
        return success(feedbackReportService.getById(actor, id, adminMode = true, includeParking = true))
    }

    @PostMapping("/{id}/read")
    fun markRead(@PathVariable id: String, @RequestBody request: MarkReadRequest): ApiResult<Unit> {
        workflowService.markRead(helper.requireUserId(), id, request.messageId)
        return success()
    }

    @Operation(summary = "发布反馈到反馈广场")
    @PatchMapping("/{id}/publish")
    fun publish(@PathVariable id: String, @Valid @RequestBody request: FeedbackPublishRequest): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.publish(userId, id, request)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }

    @Operation(summary = "取消公开反馈")
    @PatchMapping("/{id}/unpublish")
    fun unpublish(@PathVariable id: String): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.unpublish(userId, id)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }

    @Operation(summary = "修改公开开发状态")
    @PatchMapping("/{id}/public-status")
    fun updatePublicStatus(
        @PathVariable id: String,
        @Valid @RequestBody request: FeedbackPublicStatusRequest,
    ): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.updatePublicStatus(userId, id, request)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }

    @Operation(summary = "合并重复反馈")
    @PostMapping("/{id}/merge")
    fun merge(@PathVariable id: String, @Valid @RequestBody request: FeedbackMergeRequest): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.merge(userId, id, request)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }

    @Operation(summary = "修改反馈类型")
    @PatchMapping("/{id}/type")
    fun updateType(@PathVariable id: String, @Valid @RequestBody request: FeedbackTypeUpdateRequest): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.updateType(userId, id, request)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }

    @Operation(summary = "获取反馈可关联的版本")
    @GetMapping("/version-options")
    fun versionOptions(@RequestParam(defaultValue = "yuanhub") spaceId: String): ApiResult<List<FeedbackVersionOptionResponse>> =
        success(administrationService.versionOptions(helper.requireUserId(), spaceId))

    @Operation(summary = "关联目标/完成版本")
    @PatchMapping("/{id}/versions")
    fun updateVersions(@PathVariable id: String, @Valid @RequestBody request: FeedbackVersionRequest): ApiResult<FeedbackReportResponse> {
        val userId = helper.requireUserId()
        administrationService.updateVersions(userId, id, request)
        return success(feedbackReportService.getById(userId, id, adminMode = true))
    }
}

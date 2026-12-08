package com.lhs.share.hub.controller.report

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.report.request.FeedbackAccessUpdateRequest
import com.lhs.share.hub.controller.report.response.CurrentFeedbackAccessResponse
import com.lhs.share.hub.controller.report.response.FeedbackAccessGrantResponse
import com.lhs.share.hub.controller.report.response.FeedbackAccessUserCandidateResponse
import com.lhs.share.hub.controller.report.response.FeedbackAreaOptionResponse
import com.lhs.share.hub.service.report.FeedbackAccessService
import com.mongodb.MongoException
import org.springframework.dao.DuplicateKeyException
import org.springframework.web.bind.annotation.DeleteMapping
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireJwt
class FeedbackAccessController(
    private val service: FeedbackAccessService,
    private val helper: AuthenticationHelper,
) {
    data class FeedbackCategoryRequest(val label: String)
    data class FeedbackCategoryVisibilityRequest(val hidden: Boolean)
    data class FeedbackCategoryOrderRequest(val keys: List<String>, val expectedKeys: List<String>)

    @GetMapping("/v1/reports/access")
    fun current(): ApiResult<CurrentFeedbackAccessResponse> =
        success(service.current(helper.requireUserId()))

    @GetMapping("/v1/admin/feedback-access")
    fun list(): ApiResult<List<FeedbackAccessGrantResponse>> = success(service.listGrants(helper.requireUserId()))

    @PostMapping("/v1/admin/feedback-categories")
    fun createCategory(@RequestBody request: FeedbackCategoryRequest): ApiResult<FeedbackAreaOptionResponse> =
        success(service.createCategory(helper.requireUserId(), request.label))

    @PutMapping("/v1/admin/feedback-categories/order")
    fun reorderCategories(@RequestBody request: FeedbackCategoryOrderRequest): ApiResult<List<FeedbackAreaOptionResponse>> =
        success(service.reorderCategories(helper.requireUserId(), request.keys, request.expectedKeys))

    @PutMapping("/v1/admin/feedback-categories/{key}")
    fun renameCategory(@PathVariable key: String, @RequestBody request: FeedbackCategoryRequest): ApiResult<FeedbackAreaOptionResponse> =
        success(service.renameCategory(helper.requireUserId(), key, request.label))

    @PutMapping("/v1/admin/feedback-categories/{key}/visibility")
    fun setCategoryVisibility(
        @PathVariable key: String,
        @RequestBody request: FeedbackCategoryVisibilityRequest,
    ): ApiResult<FeedbackAreaOptionResponse> = success(service.setCategoryHidden(helper.requireUserId(), key, request.hidden))

    @GetMapping("/v1/admin/feedback-access/users")
    fun searchUsers(
        @RequestParam q: String,
        @RequestParam page: Int = 1,
        @RequestParam size: Int = 10,
    ): ApiResult<List<FeedbackAccessUserCandidateResponse>> {
        return success(service.searchUserCandidates(helper.requireUserId(), q, page, size))
    }

    @PutMapping("/v1/admin/feedback-access/{userId}")
    fun update(@PathVariable userId: String, @RequestBody request: FeedbackAccessUpdateRequest): ApiResult<FeedbackAccessGrantResponse> {
        return try {
            success(service.updateGrant(helper.requireUserId(), userId, request))
        } catch (error: RuntimeException) {
            val conflict = generateSequence<Throwable>(error) { it.cause }.any {
                it is DuplicateKeyException || (it is MongoException && (it.code == 112 || it.hasErrorLabel("TransientTransactionError")))
            }
            if (conflict) throw ApiResultException(409, "授权正在被其他人修改，请刷新后重试")
            throw error
        }
    }

    @DeleteMapping("/v1/admin/feedback-access/{userId}")
    fun delete(
        @PathVariable userId: String,
        @RequestParam(name = "expected_revision", required = false) expectedRevision: String?,
    ): ApiResult<Unit> {
        service.deleteGrant(helper.requireUserId(), userId, expectedRevision)
        return success()
    }
}

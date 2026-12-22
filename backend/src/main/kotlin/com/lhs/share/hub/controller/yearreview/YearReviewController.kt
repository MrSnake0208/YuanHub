package com.lhs.share.hub.controller.yearreview

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.hub.controller.yearreview.response.YearReviewResponse
import com.lhs.share.hub.service.yearreview.YearReviewService
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireJwt
class YearReviewController(
    private val helper: AuthenticationHelper,
    private val service: YearReviewService,
) {
    @GetMapping("/v1/year-review")
    fun review(
        @RequestParam("account_id") accountId: String,
        @RequestParam year: Int,
    ): ResponseEntity<ApiResult<YearReviewResponse>> {
        val userId = helper.requireUserId()
        val review = service.review(userId, accountId, year)
            ?: return ResponseEntity.status(HttpStatus.FORBIDDEN).cacheControl(CacheControl.noStore())
                .body(ApiResult.fail(HttpStatus.FORBIDDEN.value(), "没有该功能的访问权限"))
        return ResponseEntity.ok().cacheControl(CacheControl.noStore())
            .body(ApiResult.success(review))
    }
}

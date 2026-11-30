package com.lhs.share.hub.controller.help

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.help.request.HelpArticleCreateRequest
import com.lhs.share.hub.controller.help.request.HelpArticleDraftRequest
import com.lhs.share.hub.controller.help.request.HelpArticleVersionRequest
import com.lhs.share.hub.controller.help.response.HelpArticleAdminDetail
import com.lhs.share.hub.controller.help.response.HelpArticleAdminItem
import com.lhs.share.hub.service.help.HelpArticleService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@Tag(name = "Help Center Admin", description = "Edit and publish help articles")
@RestController
@RequireJwt
@RequestMapping("/v1/admin/help/articles", produces = [MediaType.APPLICATION_JSON_VALUE])
class AdminHelpArticleController(
    private val service: HelpArticleService,
    private val helper: AuthenticationHelper,
) {
    @GetMapping
    fun list(): ApiResult<List<HelpArticleAdminItem>> = success(service.adminArticles(helper.requireUserId()))

    @GetMapping("/{id}")
    fun detail(@PathVariable id: String): ApiResult<HelpArticleAdminDetail> = success(service.adminArticle(helper.requireUserId(), id))

    @PostMapping(consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun create(@RequestBody request: HelpArticleCreateRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.create(helper.requireUserId(), request))

    @PutMapping("/{id}/draft", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun saveDraft(@PathVariable id: String, @RequestBody request: HelpArticleDraftRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.saveDraft(helper.requireUserId(), id, request))

    @PostMapping("/{id}/publish", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun publish(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.publish(helper.requireUserId(), id, request.expectedVersion))

    @PostMapping("/{id}/withdraw", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun withdraw(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.withdraw(helper.requireUserId(), id, request.expectedVersion))
}

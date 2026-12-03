package com.lhs.share.hub.controller.help

import com.lhs.share.common.controller.PagedDTO
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.help.request.HelpArticleCreateRequest
import com.lhs.share.hub.controller.help.request.HelpArticleDraftRequest
import com.lhs.share.hub.controller.help.request.HelpArticleVersionRequest
import com.lhs.share.hub.controller.help.request.HelpCategoryMoveRequest
import com.lhs.share.hub.controller.help.request.HelpCategoryRequest
import com.lhs.share.hub.controller.help.response.HelpArticleAdminDetail
import com.lhs.share.hub.controller.help.response.HelpArticleAdminItem
import com.lhs.share.hub.controller.help.response.HelpArticleOptions
import com.lhs.share.hub.controller.help.response.HelpRevisionItem
import com.lhs.share.hub.repository.entity.HelpArticleRevision
import com.lhs.share.hub.repository.entity.HelpCategory
import com.lhs.share.hub.service.help.HelpArticleService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.DeleteMapping
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@Tag(name = "Help Center Admin", description = "Edit and publish help articles")
@RestController
@RequireJwt
@RequestMapping("/v1/admin/help", produces = [MediaType.APPLICATION_JSON_VALUE])
class AdminHelpArticleController(
    private val service: HelpArticleService,
    private val helper: AuthenticationHelper,
) {
    @GetMapping("/articles")
    fun list(): ApiResult<List<HelpArticleAdminItem>> = success(service.adminArticles(helper.requireUserId()))

    @GetMapping("/articles/{id}")
    fun detail(@PathVariable id: String): ApiResult<HelpArticleAdminDetail> = success(service.adminArticle(helper.requireUserId(), id))

    @PostMapping("/articles", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun create(@RequestBody request: HelpArticleCreateRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.create(helper.requireUserId(), request))

    @PutMapping("/articles/{id}/draft", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun saveDraft(@PathVariable id: String, @RequestBody request: HelpArticleDraftRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.saveDraft(helper.requireUserId(), id, request))

    @PostMapping("/articles/{id}/publish", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun publish(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.publish(helper.requireUserId(), id, request.expectedVersion))

    @PostMapping("/articles/{id}/withdraw", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun withdraw(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.withdraw(helper.requireUserId(), id, request.expectedVersion))

    @PostMapping("/articles/{id}/delete")
    fun delete(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.delete(helper.requireUserId(), id, request.expectedVersion))

    @PostMapping("/articles/{id}/restore")
    fun restore(@PathVariable id: String, @RequestBody request: HelpArticleVersionRequest): ApiResult<HelpArticleAdminDetail> =
        success(service.restore(helper.requireUserId(), id, request.expectedVersion))

    @GetMapping("/articles/{id}/history")
    fun history(
        @PathVariable id: String,
        @RequestParam(defaultValue = "1") page: Int,
        @RequestParam(defaultValue = "20") size: Int,
    ): ApiResult<PagedDTO<HelpRevisionItem>> = success(service.history(helper.requireUserId(), id, page, size))

    @GetMapping("/articles/{id}/history/{version}")
    fun historyVersion(@PathVariable id: String, @PathVariable version: Long): ApiResult<HelpArticleRevision> =
        success(service.historyVersion(helper.requireUserId(), id, version))

    @PostMapping("/articles/{id}/history/{version}/restore")
    fun restoreHistory(
        @PathVariable id: String,
        @PathVariable version: Long,
        @RequestBody request: HelpArticleVersionRequest,
    ): ApiResult<HelpArticleAdminDetail> = success(service.restoreHistory(helper.requireUserId(), id, request.expectedVersion, version))

    @GetMapping("/options")
    fun options(): ApiResult<HelpArticleOptions> = success(service.options(helper.requireUserId()))

    @PostMapping("/categories")
    fun createCategory(@RequestBody request: HelpCategoryRequest): ApiResult<List<HelpCategory>> =
        success(service.createCategory(helper.requireUserId(), request.name))

    @PutMapping("/categories/{id}")
    fun renameCategory(@PathVariable id: String, @RequestBody request: HelpCategoryRequest): ApiResult<List<HelpCategory>> =
        success(service.renameCategory(helper.requireUserId(), id, request.name))

    @PostMapping("/categories/{id}/move")
    fun moveCategory(@PathVariable id: String, @RequestBody request: HelpCategoryMoveRequest): ApiResult<List<HelpCategory>> =
        success(service.moveCategory(helper.requireUserId(), id, request.delta))

    @DeleteMapping("/categories/{id}")
    fun deleteCategory(@PathVariable id: String): ApiResult<List<HelpCategory>> =
        success(service.deleteCategory(helper.requireUserId(), id))
}

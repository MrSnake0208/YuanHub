package com.lhs.share.hub.controller.help

import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.help.response.HelpArticlePublicDetail
import com.lhs.share.hub.controller.help.response.HelpArticlePublicItem
import com.lhs.share.hub.service.help.HelpArticleService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@Tag(name = "Help Center", description = "Read published help articles")
@RestController
@RequestMapping("/v1/help", produces = [MediaType.APPLICATION_JSON_VALUE])
class HelpArticleController(private val service: HelpArticleService) {
    @GetMapping("/articles")
    fun list(): ApiResult<List<HelpArticlePublicItem>> = success(service.publicArticles())

    @GetMapping("/articles/{id}")
    fun detail(@PathVariable id: String): ApiResult<HelpArticlePublicDetail> = success(service.publicArticle(id))

    @GetMapping("/pages/{pageKey}")
    fun forPage(@PathVariable pageKey: String): ApiResult<List<HelpArticlePublicDetail>> = success(service.publicForPage(pageKey))

    @GetMapping("/search")
    fun search(@RequestParam q: String): ApiResult<List<HelpArticlePublicDetail>> = success(service.searchPublic(q))
}

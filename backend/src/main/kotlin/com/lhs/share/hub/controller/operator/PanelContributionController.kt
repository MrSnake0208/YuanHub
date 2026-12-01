package com.lhs.share.hub.controller.operator

import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.repository.entity.PanelContributionCultivation
import com.lhs.share.hub.service.media.MediaStorageService
import com.lhs.share.hub.service.operator.ContributionConfigWrite
import com.lhs.share.hub.service.operator.ContributionOrganize
import com.lhs.share.hub.service.operator.ContributionReviewWrite
import com.lhs.share.hub.service.operator.ContributionSubmit
import com.lhs.share.hub.service.operator.ContributionUploadRequest
import com.lhs.share.hub.service.operator.PanelContributionService
import org.springframework.http.CacheControl
import org.springframework.http.HttpHeaders
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RequestPart
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.multipart.MultipartFile
import java.net.URI

@RequireJwt
@RestController
@RequestMapping("/v1/operator/panel-contribution")
class PanelContributionController(
    private val contributions: PanelContributionService,
    private val media: MediaStorageService,
    private val auth: AuthenticationHelper,
) {
    @GetMapping("/window")
    fun window() = auth.requireUserId().let { success(contributions.window()) }

    @GetMapping
    fun overview() = success(contributions.overview(auth.requireUserId()))

    @GetMapping("/submissions")
    fun mine(@RequestParam(defaultValue = "0") page: Int) = success(contributions.mySubmissions(auth.requireUserId(), page))

    @AccessLimit(times = 5, second = 60)
    @PostMapping("/submissions", consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
    fun submit(
        @RequestPart("submission") request: ContributionSubmit,
        @RequestPart("images", required = false) images: List<MultipartFile>?,
    ) = success(contributions.submit(auth.requireUserId(), request, images.orEmpty()))

    @AccessLimit(times = 5, second = 60)
    @PostMapping("/submissions/uploads", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun uploads(@RequestBody request: ContributionUploadRequest) = success(contributions.uploads(auth.requireUserId(), request))

    @AccessLimit(times = 5, second = 60)
    @PostMapping("/submissions/direct", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun submitDirect(@RequestBody request: ContributionSubmit) = success(contributions.submitDirect(auth.requireUserId(), request))

    @AccessLimit(times = 5, second = 60)
    @PostMapping("/submissions/{id}/withdraw")
    fun withdraw(@PathVariable id: String) = success(contributions.withdraw(auth.requireUserId(), id))

    @GetMapping("/submissions/{id}/images/{index}")
    fun image(@PathVariable id: String, @PathVariable index: Int): ResponseEntity<*> {
        val asset = contributions.image(auth.requireUserId(), id, index)
        contributions.imageUrl(asset).url?.let { url ->
            return ResponseEntity.status(HttpStatus.TEMPORARY_REDIRECT)
                .cacheControl(CacheControl.noStore()).location(URI.create(url)).build<Void>()
        }
        return ResponseEntity.ok()
            .cacheControl(CacheControl.noStore())
            .header(HttpHeaders.CONTENT_DISPOSITION, "inline")
            .header("X-Content-Type-Options", "nosniff")
            .contentType(MediaType.parseMediaType(asset.mime))
            .contentLength(asset.size)
            .body(media.loadAuthorizedAsset(asset))
    }

    @GetMapping("/submissions/{id}/images/{index}/url")
    fun imageUrl(@PathVariable id: String, @PathVariable index: Int): ResponseEntity<*> {
        val asset = contributions.image(auth.requireUserId(), id, index)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(contributions.imageUrl(asset)))
    }

    @GetMapping("/admin/reviews")
    fun reviews(@RequestParam(defaultValue = "0") page: Int) = success(contributions.reviews(auth.requireUserId(), page))

    @PutMapping("/admin/reviews/{id}")
    fun review(@PathVariable id: String, @RequestBody request: ContributionReviewWrite) =
        success(contributions.review(auth.requireUserId(), id, request))

    @PostMapping("/reviews/{id}/reference")
    fun reference(@PathVariable id: String, @RequestBody cultivation: PanelContributionCultivation) =
        success(contributions.reference(auth.requireUserId(), id, cultivation))

    @PutMapping("/admin/config")
    fun configure(@RequestBody request: ContributionConfigWrite) = success(contributions.configure(auth.requireUserId(), request))

    @PutMapping("/admin/progress")
    fun organize(@RequestBody request: ContributionOrganize) = success(contributions.organize(auth.requireUserId(), request))
}

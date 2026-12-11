package com.lhs.share.hub.controller.changelog

import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.changelog.request.ReleaseChangelogDraftRequest
import com.lhs.share.hub.controller.changelog.response.ReleaseChangelogDraftResponse
import com.lhs.share.hub.service.changelog.ChangelogApiException
import com.lhs.share.hub.service.changelog.ReleaseChangelogService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import java.security.MessageDigest

/**
 * Release automation endpoint that turns a published frontend version into an in-site
 * changelog **draft**. It stays outside the admin JWT surface and uses its own write token,
 * which is never the read-only release metadata token.
 */
@Tag(name = "Release Changelog", description = "Create the in-site changelog draft for a released frontend version")
@RestController
@RequestMapping("/v1/release/changelog-draft", produces = [MediaType.APPLICATION_JSON_VALUE])
class ReleaseChangelogController(
    private val service: ReleaseChangelogService,
    private val objectMapper: ObjectMapper,
    @param:Value("\${YUANHUB_CHANGELOG_DRAFT_TOKEN:}") private val token: String,
) {
    @Operation(summary = "Create a changelog draft for a released frontend version")
    @PostMapping(consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun create(
        @RequestHeader(value = "X-Release-Changelog", required = false) credential: String?,
        @RequestBody body: JsonNode,
    ): ApiResult<ReleaseChangelogDraftResponse> {
        // Authorise before looking at the body so an unconfigured endpoint looks absent.
        authorize(credential)
        val request = try {
            objectMapper.treeToValue(body, ReleaseChangelogDraftRequest::class.java)
        } catch (_: JsonProcessingException) {
            throw ChangelogApiException(
                HttpStatus.UNPROCESSABLE_ENTITY,
                "schema_validation_failed",
                "请求体包含不支持的字段",
            )
        }
        return success(ReleaseChangelogDraftResponse.of(service.createDraft(request)))
    }

    private fun authorize(credential: String?) {
        if (token.isBlank()) throw ChangelogApiException(HttpStatus.NOT_FOUND, "not_found", "Not Found")
        if (credential == null || !MessageDigest.isEqual(token.toByteArray(), credential.toByteArray())) {
            throw ChangelogApiException(HttpStatus.FORBIDDEN, "forbidden", "没有发布日志写入权限")
        }
    }
}

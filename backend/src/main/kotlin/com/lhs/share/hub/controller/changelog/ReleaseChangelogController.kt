package com.lhs.share.hub.controller.changelog

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.cfg.CoercionAction
import com.fasterxml.jackson.databind.cfg.CoercionInputShape
import com.fasterxml.jackson.databind.type.LogicalType
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.changelog.request.ReleaseChangelogDraftRequest
import com.lhs.share.hub.controller.changelog.response.ReleaseChangelogDraftResponse
import com.lhs.share.hub.service.changelog.ChangelogApiException
import com.lhs.share.hub.service.changelog.ReleaseChangelogService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.media.Content
import io.swagger.v3.oas.annotations.media.Schema
import io.swagger.v3.oas.annotations.parameters.RequestBody
import io.swagger.v3.oas.annotations.tags.Tag
import jakarta.servlet.http.HttpServletRequest
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.http.InvalidMediaTypeException
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.PostMapping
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
    objectMapper: ObjectMapper,
    @param:Value("\${YUANHUB_CHANGELOG_DRAFT_TOKEN:}") private val token: String,
) {
    private val requestReader = objectMapper.copy().apply {
        val text = coercionConfigFor(LogicalType.Textual)
        val boolean = coercionConfigFor(LogicalType.Boolean)
        for (shape in listOf(CoercionInputShape.Integer, CoercionInputShape.Float)) {
            text.setCoercion(shape, CoercionAction.Fail)
            boolean.setCoercion(shape, CoercionAction.Fail)
        }
        text.setCoercion(CoercionInputShape.Boolean, CoercionAction.Fail)
        boolean.setCoercion(CoercionInputShape.String, CoercionAction.Fail)
        boolean.setCoercion(CoercionInputShape.EmptyString, CoercionAction.Fail)
    }.readerFor(ReleaseChangelogDraftRequest::class.java)
        .with(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES, DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
        .with(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)

    @Operation(
        summary = "Create a changelog draft for a released frontend version",
        requestBody = RequestBody(
            required = true,
            content = [
                Content(
                    mediaType = MediaType.APPLICATION_JSON_VALUE,
                    schema = Schema(implementation = ReleaseChangelogDraftRequest::class),
                ),
            ],
        ),
    )
    @PostMapping
    fun create(
        @RequestHeader(value = "X-Release-Changelog", required = false) credential: String?,
        servletRequest: HttpServletRequest,
    ): ApiResult<ReleaseChangelogDraftResponse> {
        authorize(credential)
        val mediaType = try {
            servletRequest.contentType?.let(MediaType::parseMediaType)
        } catch (_: InvalidMediaTypeException) {
            null
        }
        if (mediaType == null || !MediaType.APPLICATION_JSON.includes(mediaType)) {
            throw ChangelogApiException(HttpStatus.UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type", "请求体必须使用 application/json")
        }
        if (servletRequest.contentLengthLong > MAX_BODY_BYTES) bodyTooLarge()
        val body = servletRequest.inputStream.readNBytes(MAX_BODY_BYTES + 1)
        if (body.size > MAX_BODY_BYTES) bodyTooLarge()
        val request = try {
            requestReader.readValue<ReleaseChangelogDraftRequest?>(body)
        } catch (_: JsonProcessingException) {
            null
        } ?: throw ChangelogApiException(
            HttpStatus.UNPROCESSABLE_ENTITY,
            "schema_validation_failed",
            "请求体必须符合草稿 JSON 格式",
        )
        return success(ReleaseChangelogDraftResponse.of(service.createDraft(request)))
    }

    private fun authorize(credential: String?) {
        if (token.isBlank()) throw ChangelogApiException(HttpStatus.NOT_FOUND, "not_found", "Not Found")
        if (credential == null || !MessageDigest.isEqual(token.toByteArray(), credential.toByteArray())) {
            throw ChangelogApiException(HttpStatus.FORBIDDEN, "forbidden", "没有发布日志写入权限")
        }
    }

    private fun bodyTooLarge(): Nothing = throw ChangelogApiException(
        HttpStatus.PAYLOAD_TOO_LARGE,
        "payload_too_large",
        "请求体不得超过 384 KiB",
    )

    private companion object {
        const val MAX_BODY_BYTES = 384 * 1024
    }
}

package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.handler.RecruitmentExceptionHandler
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.recruitment.RecruitmentApiException
import com.lhs.share.hub.service.recruitment.RecruitmentSyncService
import com.lhs.share.hub.service.recruitment.recruitmentInvalid
import com.lhs.share.hub.service.recruitment.syncSize
import com.lhs.share.hub.service.recruitment.syncUuid
import jakarta.servlet.http.HttpServletRequest
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireOpenApiToken
@RequestMapping(
    "/open-api/recruitment/sync",
    produces = [MediaType.APPLICATION_JSON_VALUE],
)
class OpenApiRecruitmentSyncController(
    private val tokens: OpenApiTokenService,
    private val service: RecruitmentSyncService,
    private val errors: RecruitmentExceptionHandler,
    private val betaErrors: BetaExceptionHandler,
) {
    @AccessLimit(times = 10, second = 60)
    @PostMapping("/pair", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun pair(request: HttpServletRequest) = read(request, action = service::pair)

    @AccessLimit(times = 30, second = 60)
    @PostMapping("/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(request: HttpServletRequest) = read(request, action = service::preview)

    @AccessLimit(times = 120, second = 60)
    @PostMapping("/preview/page", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun page(request: HttpServletRequest) = read(request, 4096, service::page)

    @AccessLimit(times = 30, second = 60)
    @PostMapping("/commit", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun commit(request: HttpServletRequest) = read(request, 4096, service::commit)

    @AccessLimit(times = 60, second = 60)
    @PostMapping("/ack", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun ack(request: HttpServletRequest) = read(request, 4096, service::ack)

    @GetMapping("/requests/{request_id}")
    fun receipt(request: HttpServletRequest, @PathVariable("request_id") id: String): ResponseEntity<*> {
        val receipt = service.receipt(principal(request), request.uuid("pair_id"), request.uuid("binding_epoch"), uuid(id))
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(receipt))
    }

    @GetMapping("/requests/{request_id}/document")
    fun document(request: HttpServletRequest, @PathVariable("request_id") id: String): ResponseEntity<ByteArray> {
        val bytes = service.document(
            principal(request), request.uuid("pair_id"), request.uuid("binding_epoch"), uuid(id), request.uuid("result_id"),
        )
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).contentType(MediaType.APPLICATION_JSON).body(bytes)
    }

    private fun HttpServletRequest.uuid(name: String) = uuid(getParameterValues(name)?.singleOrNull())
    private fun uuid(value: String?) = value?.takeIf { syncUuid.matches(it) } ?: throw recruitmentInvalid("同步标识不正确")
    private fun principal(request: HttpServletRequest) =
        tokens.validateAuthorization(request.getHeader("Authorization"), OpenApiPermission.RECRUITMENT_SYNC_READ)

    private fun read(
        request: HttpServletRequest,
        limit: Int = 12 * 1024 * 1024,
        action: (OpenApiPrincipal, ByteArray) -> JsonNode,
    ): ResponseEntity<*> {
        val principal = principal(request)
        val bytes = request.inputStream.readNBytes(limit + 1)
        syncSize(bytes.size, limit)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(action(principal, bytes)))
    }

    @ExceptionHandler(RecruitmentApiException::class)
    fun recruitment(error: RecruitmentApiException) = errors.recruitment(error)

    @ExceptionHandler(InventoryApiException::class)
    fun account(error: InventoryApiException) = errors.account(error)

    @ExceptionHandler(BetaApiException::class)
    fun beta(error: BetaApiException) = betaErrors.handle(error)

    @ExceptionHandler(ApiResultException::class)
    fun unavailable(error: ApiResultException) = errors.recruitment(
        RecruitmentApiException(HttpStatus.valueOf(error.statusCode), "sync_account_unavailable", "账号暂不可用"),
    )

    @ExceptionHandler(Exception::class)
    fun unexpected(@Suppress("UNUSED_PARAMETER") error: Exception) = errors.recruitment(
        RecruitmentApiException(HttpStatus.INTERNAL_SERVER_ERROR, "recruitment_internal_error", "招募同步失败，请稍后重试"),
    )
}

package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.hub.service.operator.OperatorPanelService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.Parameter
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/operator/panel", produces = [MediaType.APPLICATION_JSON_VALUE])
class OpenApiOperatorPanelController(
    private val tokens: OpenApiTokenService,
    private val panels: OperatorPanelService,
    private val betaErrors: BetaExceptionHandler,
) {
    @Operation(summary = "计算绑定账号已保存的密探面板", description = "需要 operator:panel:read，不传 account_id")
    @AccessLimit(times = 20, second = 60)
    @PostMapping("/current", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun current(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = calculate(authorization, request, panels::current)

    @Operation(summary = "预览绑定账号的密探面板草稿", description = "需要 operator:panel:read，不传 account_id")
    @AccessLimit(times = 60, second = 60)
    @PostMapping("/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = calculate(authorization, request, panels::preview)

    @ExceptionHandler(BetaApiException::class)
    fun betaAccess(error: BetaApiException) = betaErrors.handle(error)

    private fun <T> calculate(authorization: String?, request: JsonNode, panel: (String, JsonNode) -> T): ResponseEntity<ApiResult<T>> {
        val principal = try {
            tokens.validateAuthorization(authorization, OpenApiPermission.OPERATOR_PANEL_READ)
        } catch (error: ApiResultException) {
            if (error.statusCode != 401) throw error
            throw OperatorApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token owner is inactive")
        }
        val input = request as? ObjectNode
            ?: throw OperatorApiException(HttpStatus.BAD_REQUEST, "invalid", "Expected a JSON object")
        if (input.has("account_id")) {
            throw OperatorApiException(HttpStatus.BAD_REQUEST, "invalid", "Do not supply account_id", fieldPath = "account_id")
        }
        val bound = input.deepCopy().put("account_id", principal.accountId)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(panel(principal.userId, bound)))
    }
}

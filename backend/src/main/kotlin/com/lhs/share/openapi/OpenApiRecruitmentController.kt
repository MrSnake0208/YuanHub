package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.hub.controller.recruitment.request.RecruitmentCommandRequest
import com.lhs.share.hub.controller.recruitment.request.RecruitmentImportCommitRequest
import com.lhs.share.hub.controller.recruitment.request.RecruitmentImportPreviewRequest
import com.lhs.share.hub.controller.recruitment.request.RecruitmentRequestDecoder
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.recruitment.RecruitmentExchangeService
import com.lhs.share.hub.service.recruitment.RecruitmentService
import com.lhs.share.hub.service.recruitment.recruitmentInvalid
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.Parameter
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController
import java.time.LocalDate

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/recruitment", produces = [MediaType.APPLICATION_JSON_VALUE])
class OpenApiRecruitmentController(
    private val tokenService: OpenApiTokenService,
    private val recruitment: RecruitmentService,
    private val exchange: RecruitmentExchangeService,
    private val betaErrors: BetaExceptionHandler,
    mapper: ObjectMapper,
) {
    private val decoder = RecruitmentRequestDecoder(mapper)

    @Operation(summary = "读取绑定账号的招募档案", description = "需要 recruitment:read")
    @GetMapping("/archive")
    fun archive(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_READ).let { principal ->
        success(recruitment.archive(principal.userId, principal.accountId))
    }

    @Operation(summary = "分页读取绑定账号的招募事件", description = "需要 recruitment:read")
    @GetMapping("/events")
    fun events(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestParam(name = "pool_id", required = false) poolId: String?,
        @RequestParam(required = false) cursor: String?,
        @RequestParam(defaultValue = "50") limit: Int,
        @RequestParam(name = "date_from", required = false) dateFrom: LocalDate?,
        @RequestParam(name = "date_to", required = false) dateTo: LocalDate?,
        @RequestParam(defaultValue = "desc") order: String,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_READ).let { principal ->
        success(recruitment.page(principal.userId, principal.accountId, poolId, cursor, limit, dateFrom, dateTo, order))
    }

    @Operation(summary = "分页读取绑定账号的招募批次", description = "需要 recruitment:read")
    @GetMapping("/batches")
    fun batches(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestParam(name = "pool_id", required = false) poolId: String?,
        @RequestParam(required = false) cursor: String?,
        @RequestParam(defaultValue = "50") limit: Int,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_READ).let { principal ->
        success(recruitment.batches(principal.userId, principal.accountId, poolId, cursor, limit))
    }

    @Operation(summary = "导出绑定账号的招募档案", description = "需要 recruitment:read")
    @GetMapping("/export")
    fun export(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_READ).let { principal ->
        success(exchange.export(principal.userId, principal.accountId))
    }

    @Operation(summary = "执行绑定账号的招募命令", description = "需要 recruitment:write")
    @AccessLimit(times = 100, second = 60)
    @PostMapping("/commands", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun command(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_WRITE).let { principal ->
        val input = decoder.read(bind(request, principal.accountId), RecruitmentCommandRequest::class.java)
        success(recruitment.command(principal.userId, input))
    }

    @Operation(summary = "预览导入到绑定账号的招募档案", description = "需要 recruitment:write")
    @AccessLimit(times = 100, second = 60)
    @PostMapping("/import/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_WRITE).let { principal ->
        val input = decoder.read(bind(request, principal.accountId), RecruitmentImportPreviewRequest::class.java)
        success(exchange.preview(principal.userId, input))
    }

    @Operation(summary = "提交导入到绑定账号的招募档案", description = "需要 recruitment:write")
    @AccessLimit(times = 100, second = 60)
    @PostMapping("/import/commit", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun commit(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = tokenService.validateAuthorization(authorization, OpenApiPermission.RECRUITMENT_WRITE).let { principal ->
        val input = decoder.read(bind(request, principal.accountId), RecruitmentImportCommitRequest::class.java)
        success(exchange.commit(principal.userId, input))
    }

    // Keep Beta errors out of the recruitment advice's catch-all regardless of advice order.
    @ExceptionHandler(BetaApiException::class)
    fun betaAccess(error: BetaApiException) = betaErrors.handle(error)

    private fun bind(request: JsonNode, accountId: String): ObjectNode =
        (request as? ObjectNode ?: throw recruitmentInvalid("请求必须是JSON对象")).put("account_id", accountId)
}

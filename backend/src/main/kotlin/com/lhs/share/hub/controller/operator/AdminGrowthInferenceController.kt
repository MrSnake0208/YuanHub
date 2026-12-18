package com.lhs.share.hub.controller.operator

import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.MapperFeature
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.operator.GrowthExport
import com.lhs.share.hub.service.operator.GrowthInferenceService
import com.lhs.share.hub.service.operator.GrowthPreview
import com.lhs.share.hub.service.operator.GrowthQuery
import com.lhs.share.hub.service.operator.OperatorApiException
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireJwt
@RequestMapping("/v1/admin/operator-growth", produces = [MediaType.APPLICATION_JSON_VALUE])
class AdminGrowthInferenceController(
    private val helper: AuthenticationHelper,
    private val authorization: AdminAuthorizationService,
    private val audit: AdminAuditService,
    private val service: GrowthInferenceService,
    @param:Value("\${share.growth.export-users:}") exportUsers: String,
) {
    private val exporters = exportUsers.split(',').map { it.trim() }.filter { it.isNotEmpty() }.toSet()
    private val ruleMapper = jacksonObjectMapper()
    private val inputMapper = jacksonObjectMapper()
        .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
        .enable(DeserializationFeature.FAIL_ON_NULL_FOR_PRIMITIVES)
        .disable(DeserializationFeature.ACCEPT_FLOAT_AS_INT)
        .disable(MapperFeature.ALLOW_COERCION_OF_SCALARS)

    @PostMapping("/context")
    @AccessLimit(times = 20, second = 60)
    fun context() = respond("context") { user -> service.context(user in exporters) }

    @PostMapping("/resolve")
    @AccessLimit(times = 40, second = 60)
    fun resolve(@RequestBody body: JsonNode) = respond("resolve") { service.resolve(parse<GrowthQuery>(body)) }

    @PostMapping("/preview")
    @AccessLimit(times = 60, second = 60)
    fun preview(@RequestBody body: JsonNode) = respond("preview") { service.preview(parse<GrowthPreview>(body)) }

    @PostMapping("/export")
    @AccessLimit(times = 3, second = 60)
    fun export(@RequestBody body: JsonNode) = respond("export") {
        val input = parse<GrowthExport>(body)
        val rule = service.export(input)
        audit.record(AdminAuditLog(actorUserId = it, action = AdminAuditAction.OPERATOR_GROWTH_EXPORT, targetResource = rule.operatorId))
        ruleMapper.valueToTree<JsonNode>(rule)
    }

    private fun <T : Any> respond(operation: String, action: (String) -> T): ResponseEntity<ApiResult<T>> {
        val user = helper.requireUserId()
        if (!authorization.hasRole(user, AdminRole.SUPER_ADMIN) || (operation == "export" && user !in exporters)) {
            throw OperatorApiException(HttpStatus.FORBIDDEN, "forbidden", "没有该操作的访问权限")
        }
        if (operation != "export") {
            audit.record(AdminAuditLog(actorUserId = user, action = AdminAuditAction.OPERATOR_GROWTH_QUERY, targetResource = operation))
        }
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(action(user)))
    }

    private inline fun <reified T : Any> parse(body: JsonNode): T = try {
        val query = if (T::class.java == GrowthQuery::class.java) body else body.path("query")
        val samples = query.path("samples")
        if (!samples.isArray || samples.size() > 110 || samples.any { !it.isObject }) invalid()
        inputMapper.treeToValue(body, T::class.java) ?: invalid()
    } catch (_: com.fasterxml.jackson.core.JsonProcessingException) {
        invalid()
    }

    private fun invalid(): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "growth_invalid", "成长反推请求格式无效")
}

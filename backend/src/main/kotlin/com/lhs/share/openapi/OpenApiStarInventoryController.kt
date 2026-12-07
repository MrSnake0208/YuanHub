package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.hub.controller.star.request.StarInventoryEntryRequest
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.star.StarInventoryOperation
import com.lhs.share.hub.service.star.StarStateService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.Parameter
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import java.util.UUID

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/star/inventory", produces = [MediaType.APPLICATION_JSON_VALUE])
class OpenApiStarInventoryController(
    private val tokenService: OpenApiTokenService,
    private val states: StarStateService,
    private val betaErrors: BetaExceptionHandler,
) {
    @Operation(summary = "读取连接码绑定账号的星石背包", description = "需要 star:inventory:read")
    @GetMapping
    fun current(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
    ) = authorize(authorization, OpenApiPermission.STAR_INVENTORY_READ).let { principal ->
        success(states.current(principal.userId, principal.accountId))
    }

    @Operation(summary = "逐颗修改连接码绑定账号的星石背包", description = "需要 star:inventory:write，每批最多 100 条操作")
    @AccessLimit(times = 100, second = 60)
    @PostMapping("/ops", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun applyOperations(
        @Parameter(hidden = true)
        @RequestHeader(value = "Authorization", required = false) authorization: String?,
        @RequestBody request: JsonNode,
    ) = authorize(authorization, OpenApiPermission.STAR_INVENTORY_WRITE).let { principal ->
        request.requireFields(setOf("expected_generation", "expected_revision", "ops"))
        val generation = request.version("expected_generation")
        val revision = request.version("expected_revision")
        val ops = request.path("ops")
        if (!ops.isArray || ops.size() !in 1..100) invalid("ops must contain 1 to 100 operations")
        val operations = ops.map(::readOperation)
        val state = states.patchInventory(principal.userId, principal.accountId, generation, revision, operations)
        val addedIds = operations.filterIsInstance<StarInventoryOperation.Add>().map { it.entry.instanceId }
        success(StarInventoryOpsResponse(state.generation, state.revision, addedIds))
    }

    // The inventory advice also handles unexpected exceptions; preserve the normal Beta response.
    @ExceptionHandler(BetaApiException::class)
    fun betaAccess(error: BetaApiException) = betaErrors.handle(error)

    private fun authorize(authorization: String?, scope: OpenApiPermission): OpenApiPrincipal = try {
        tokenService.validateAuthorization(authorization, scope)
    } catch (error: ApiResultException) {
        // An inactive account is rejected by the Beta guard before a principal is returned.
        if (error.statusCode != 401) throw error
        throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token owner is inactive")
    }

    private fun readOperation(op: JsonNode): StarInventoryOperation = when (op.path("op").textValue()) {
        "add" -> {
            op.requireFields(ENTRY_FIELDS + "op")
            StarInventoryOperation.Add(
                StarInventoryEntryRequest(
                    UUID.randomUUID().toString(),
                    op.text("kind"),
                    op.text("name"),
                    op.text("quality"),
                    op.level(),
                    op.get("breakthrough_stage"),
                ),
            )
        }
        "update" -> {
            op.requireFields(ENTRY_FIELDS + setOf("op", "instance_id"))
            if (ENTRY_FIELDS.none(op::has)) invalid("update must include at least one star field")
            StarInventoryOperation.Update(
                op.text("instance_id"),
                op.takeIf { it.has("kind") }?.text("kind"),
                op.takeIf { it.has("name") }?.text("name"),
                op.takeIf { it.has("quality") }?.text("quality"),
                op.takeIf { it.has("level") }?.level(),
                op.get("breakthrough_stage"),
            )
        }
        "remove" -> {
            op.requireFields(setOf("op", "instance_id"))
            StarInventoryOperation.Remove(op.text("instance_id"))
        }
        else -> invalid("op must be add, update or remove")
    }

    private fun JsonNode.requireFields(allowed: Set<String>) {
        if (!isObject) invalid("Expected a JSON object")
        fieldNames().forEachRemaining { if (it !in allowed) invalid("Unknown field: $it") }
    }

    private fun JsonNode.text(field: String): String = path(field).textValue()
        ?.takeIf { field != "name" || it.length <= 256 } ?: invalid("$field must be valid text")

    private fun JsonNode.level(): Int {
        val value = path("level")
        if (!value.isIntegralNumber || !value.canConvertToInt()) invalid("level must be an integer")
        return value.intValue()
    }

    private fun JsonNode.version(field: String): Long {
        val value = path(field)
        if (!value.isIntegralNumber || !value.canConvertToLong() || value.longValue() < 0) {
            invalid("$field must be a nonnegative integer")
        }
        return value.longValue()
    }

    private fun invalid(message: String): Nothing =
        throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "star_state_invalid_snapshot", message)

    companion object {
        private val ENTRY_FIELDS = setOf("kind", "name", "quality", "level", "breakthrough_stage")
    }
}

data class StarInventoryOpsResponse(val generation: Long, val revision: Long, val addedInstanceIds: List<String>)

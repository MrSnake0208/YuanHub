package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.operator.OperatorTrainingRunService
import org.springframework.http.CacheControl
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/operator/training-run")
class OpenApiTrainingRunController(private val tokens: OpenApiTokenService, private val service: OperatorTrainingRunService) {
    @GetMapping
    fun get(@RequestHeader("Authorization", required = false) authorization: String?) = principal(authorization).let {
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(mapOf("run" to service.get(it.userId, it.accountId))))
    }

    @PostMapping("/batches")
    fun claim(@RequestHeader("Authorization", required = false) authorization: String?, @RequestBody body: JsonNode) =
        principal(authorization).let {
            success(service.claim(it.userId, it.accountId, body))
        }

    @PutMapping("/batches/{execution_id}/result")
    fun result(
        @RequestHeader("Authorization", required = false) authorization: String?,
        @PathVariable("execution_id") execution: String,
        @RequestBody body: JsonNode,
    ) = principal(authorization).let {
        success(mapOf("run" to service.result(it.userId, it.accountId, execution, body)))
    }

    private fun principal(authorization: String?) =
        tokens.validateAuthorization(authorization, OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE)
}

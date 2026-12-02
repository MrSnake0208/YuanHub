package com.lhs.share.hub.controller.operator

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.handler.OperatorExceptionHandler
import com.lhs.share.hub.repository.entity.OperatorTrainingRun
import com.lhs.share.hub.service.operator.OperatorTrainingRunService
import com.lhs.share.openapi.OpenApiTrainingRunController
import org.springframework.core.Ordered
import org.springframework.core.annotation.Order
import org.springframework.web.bind.annotation.DeleteMapping
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.bind.annotation.RestControllerAdvice

@RestController
@RequestMapping("/v1/operator/training-run")
class OperatorTrainingRunController(private val service: OperatorTrainingRunService, private val helper: AuthenticationHelper) {
    @GetMapping
    fun get(@RequestParam("account_id") account: String) = response(account, service.get(helper.requireUserId(), account))

    @PutMapping
    fun replace(@RequestParam("account_id") account: String, @RequestBody body: JsonNode) =
        response(account, service.replace(helper.requireUserId(), account, body))

    @DeleteMapping
    fun cancel(@RequestParam("account_id") account: String) = response(account, service.cancel(helper.requireUserId(), account))

    @PostMapping("/batches/{execution_id}/resolve")
    fun resolve(@RequestParam("account_id") account: String, @PathVariable("execution_id") execution: String, @RequestBody body: JsonNode) =
        response(account, service.resolve(helper.requireUserId(), account, execution, body))

    private fun response(account: String, run: OperatorTrainingRun?) = success(mapOf("account_id" to account, "run" to run))
}

@Order(Ordered.HIGHEST_PRECEDENCE)
@RestControllerAdvice(assignableTypes = [OperatorTrainingRunController::class, OpenApiTrainingRunController::class])
class TrainingRunExceptionHandler : OperatorExceptionHandler()

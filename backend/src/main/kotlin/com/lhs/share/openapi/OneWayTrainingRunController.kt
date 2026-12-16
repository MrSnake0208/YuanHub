package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.doc.RequireOpenApiToken
import com.lhs.share.hub.service.operator.OperatorTrainingRunService
import org.springframework.http.CacheControl
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireOpenApiToken
@RequestMapping("/open-api/v2/operator/training-run")
class OneWayTrainingRunController(private val tokens: OpenApiTokenService, private val service: OperatorTrainingRunService) {
    @PostMapping("/dispatch")
    fun dispatch(
        @RequestHeader("Authorization", required = false) authorization: String?,
        @RequestHeader("Idempotency-Key") key: String,
    ) = ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(service.dispatch(tokens.training(authorization), key))

    @PostMapping("/result")
    fun submit(@RequestHeader("Authorization", required = false) authorization: String?, @RequestBody body: JsonNode): ResponseEntity<Void> {
        service.submit(tokens.training(authorization), body)
        return ResponseEntity.noContent().build()
    }

    @ExceptionHandler(Exception::class)
    fun rejected(error: Exception) = oneWayError(error)
}

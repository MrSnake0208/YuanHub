package com.lhs.share.handler

import com.lhs.share.hub.controller.redeem.AdminRedeemCodeController
import com.lhs.share.hub.controller.redeem.RedeemCodeController
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.core.Ordered
import org.springframework.core.annotation.Order
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.HttpStatusCode
import org.springframework.http.ResponseEntity
import org.springframework.http.converter.HttpMessageNotReadableException
import org.springframework.web.bind.MissingServletRequestParameterException
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.RestControllerAdvice
import org.springframework.web.server.ResponseStatusException

@Order(Ordered.HIGHEST_PRECEDENCE)
@RestControllerAdvice(assignableTypes = [RedeemCodeController::class, AdminRedeemCodeController::class])
class RedeemCodeExceptionHandler {
    @ExceptionHandler(InventoryApiException::class)
    fun api(error: InventoryApiException) = response(error.status, error.code, error.message)

    @ExceptionHandler(HttpMessageNotReadableException::class, MissingServletRequestParameterException::class)
    fun invalid() = response(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", "请求字段或类型不符合兑换码要求")

    @ExceptionHandler(ResponseStatusException::class)
    fun authentication(error: ResponseStatusException) = response(error.statusCode, "unauthorized", "请先登录")

    private fun response(status: HttpStatusCode, code: String, message: String) = ResponseEntity.status(
        status,
    ).cacheControl(CacheControl.noStore()).body(mapOf("error" to mapOf("code" to code, "message" to message)))
}

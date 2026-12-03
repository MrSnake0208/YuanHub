package com.lhs.share.handler

import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.help.AdminHelpArticleController
import com.lhs.share.hub.controller.help.HelpArticleController
import com.lhs.share.hub.controller.help.HelpImageController
import com.lhs.share.hub.controller.help.response.HelpArticleError
import com.lhs.share.hub.controller.help.response.HelpArticleErrorResponse
import com.lhs.share.hub.service.help.HelpArticleApiException
import org.springframework.core.Ordered
import org.springframework.core.annotation.Order
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.http.converter.HttpMessageNotReadableException
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.RestControllerAdvice

@Order(Ordered.HIGHEST_PRECEDENCE)
@RestControllerAdvice(assignableTypes = [HelpArticleController::class, AdminHelpArticleController::class, HelpImageController::class])
class HelpArticleExceptionHandler {
    @ExceptionHandler(ApiResultException::class)
    fun permission(error: ApiResultException): ResponseEntity<ApiResult<Nothing>> =
        ResponseEntity.status(error.statusCode).body(ApiResult.fail(error.statusCode, error.message))

    @ExceptionHandler(HelpArticleApiException::class)
    fun api(error: HelpArticleApiException): ResponseEntity<HelpArticleErrorResponse> =
        ResponseEntity.status(error.status).body(HelpArticleErrorResponse(HelpArticleError(error.code, error.message, error.lines)))

    @ExceptionHandler(HttpMessageNotReadableException::class)
    fun invalid(): ResponseEntity<HelpArticleErrorResponse> = ResponseEntity.status(HttpStatus.UNPROCESSABLE_ENTITY)
        .body(HelpArticleErrorResponse(HelpArticleError("schema_validation_failed", "请求字段缺失或格式不正确")))
}

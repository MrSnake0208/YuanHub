package com.lhs.share.hub.controller.account

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.hub.service.sharing.RevocationResult
import com.lhs.share.hub.service.sharing.ShareRevocationService
import com.lhs.share.service.jwt.JwtAuthToken
import jakarta.servlet.http.HttpServletRequest
import org.springframework.core.Ordered
import org.springframework.core.annotation.Order
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.security.core.Authentication
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.bind.annotation.RestControllerAdvice

@RequireJwt
@RestController
@RequestMapping("/user/share-revocation", consumes = ["application/json"], produces = ["application/json"])
class ShareRevocationController(private val service: ShareRevocationService) {
    private val json = ObjectMapper().enable(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)
        .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
    private val reference = Regex("[a-zA-Z0-9_-]{43}")

    private fun login(auth: Authentication?) = auth as? JwtAuthToken
        ?: throw OperatorApiException(HttpStatus.UNAUTHORIZED, "login_required", "请重新登录并验证身份")

    private fun invalid(): Nothing = throw OperatorApiException(HttpStatus.BAD_REQUEST, "invalid_request", "请检查请求")

    private fun field(request: HttpServletRequest, key: String): String {
        if (request.queryString != null || (key != "intent" && request.getHeader("If-Match") != null)) invalid()
        val bytes = request.inputStream.readNBytes(4097)
        if (bytes.size > 4096) invalid()
        val node = try {
            json.readTree(bytes)
        } catch (_: JsonProcessingException) {
            invalid()
        }
        if (node == null || !node.isObject || node.size() != 1 || !node.path(key).isTextual) invalid()
        return node.path(key).textValue().also {
            if (it.isEmpty() || (key != "password" && key != "intent" && !reference.matches(it))) invalid()
        }
    }

    @AccessLimit(times = 16, second = 120)
    @PostMapping("/verify")
    fun verify(auth: Authentication?, request: HttpServletRequest) =
        ApiResult.success(service.verify(login(auth), field(request, "password")))

    @AccessLimit
    @PostMapping("/prepare")
    fun prepare(auth: Authentication?, request: HttpServletRequest) =
        ApiResult.success(service.prepare(login(auth), field(request, "selection")))

    @AccessLimit
    @PostMapping("/confirm")
    fun confirm(auth: Authentication?, request: HttpServletRequest): ApiResult<RevocationResult> {
        val token = login(auth)
        if (field(request, "intent") != "revoke_all") invalid()
        val match = request.getHeaders("If-Match").toList().singleOrNull()
        if (match == null || match.length != 45 || !match.startsWith('"') || !match.endsWith('"') ||
            !reference.matches(match.substring(1, 44))
        ) throw OperatorApiException(HttpStatus.CONFLICT, "share_refresh_required", "请重新验证身份")
        return ApiResult.success(service.confirm(token, match.substring(1, 44)))
    }

    @AccessLimit
    @PostMapping("/receipt")
    fun receipt(auth: Authentication?, request: HttpServletRequest) =
        ApiResult.success(service.receipt(login(auth), field(request, "request")))
}

@Order(Ordered.HIGHEST_PRECEDENCE)
@RestControllerAdvice(assignableTypes = [ShareRevocationController::class])
class ShareRevocationAdvice {
    @ExceptionHandler(Exception::class)
    fun error(error: Exception): ResponseEntity<*> {
        val cause = error as? OperatorApiException
        val status = cause?.status ?: HttpStatus.SERVICE_UNAVAILABLE
        return ResponseEntity.status(status).header("Cache-Control", "private, no-store")
            .body(mapOf("error" to mapOf("code" to (cause?.code ?: "revocation_unavailable"))))
    }
}

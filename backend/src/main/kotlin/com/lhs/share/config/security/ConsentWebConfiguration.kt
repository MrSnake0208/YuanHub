package com.lhs.share.config.security

import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.handler.featureDisabledResponse
import com.lhs.share.hub.service.consent.ConsentException
import com.lhs.share.hub.service.consent.ConsentService
import com.lhs.share.hub.service.consent.missing
import com.lhs.share.service.jwt.JwtAuthToken
import jakarta.servlet.DispatcherType
import jakarta.servlet.http.HttpServletRequest
import jakarta.servlet.http.HttpServletResponse
import org.springframework.core.Ordered
import org.springframework.core.annotation.Order
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.security.core.context.SecurityContextHolder
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.RestControllerAdvice
import org.springframework.web.method.HandlerMethod
import org.springframework.web.servlet.HandlerInterceptor
import org.springframework.web.servlet.HandlerMapping
import org.springframework.web.servlet.config.annotation.InterceptorRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer

/** Match Spring's resolved method and route, including old sessions issued before enforcement. */
class ConsentWebConfiguration(private val consent: ConsentService) : WebMvcConfigurer {
    override fun addInterceptors(registry: InterceptorRegistry) {
        registry.addInterceptor(object : HandlerInterceptor {
            override fun preHandle(request: HttpServletRequest, response: HttpServletResponse, handler: Any): Boolean {
                if (request.dispatcherType != DispatcherType.REQUEST || handler !is HandlerMethod || request.method == "OPTIONS") return true
                val path = request.getAttribute(HandlerMapping.BEST_MATCHING_PATTERN_ATTRIBUTE)?.toString().orEmpty()
                val operation = request.method + " " + path
                if (path.startsWith("/user/registration/") || path.startsWith("/user/notice/") ||
                    path.startsWith("/user/choices") || path == "/user/sendRegistrationToken" || path == "/user/register"
                ) {
                    response.setHeader("Cache-Control", "private, no-store")
                    response.setHeader("Referrer-Policy", "no-referrer")
                    if (request.queryString != null) missing()
                }
                if (!consent.catalog.enabled || operation in ESSENTIAL) return true
                val auth = SecurityContextHolder.getContext().authentication as? JwtAuthToken ?: return true
                // Anonymous reads keep the guest projection even if a paused session supplies its bearer.
                if (operation in VIEW) {
                    if (consent.status(auth.subject).restricted) SecurityContextHolder.clearContext()
                    return true
                }
                if (path.startsWith("/open-api/")) return true // Separate credential chain checks its actual owner.
                val purpose = when {
                    path == "/v1/accounts/share" || path.startsWith("/v1/accounts/share/") || path.startsWith("/v1/operator/share") -> "sharing"
                    else -> null
                }
                consent.requireAccount(auth.subject, purpose)
                return true
            }
        }).order(-120)
    }

    private companion object {
        val VIEW = setOf(
            "GET /v1/operator/share/view/{shareCode}", "GET /v1/star/share/view/{code}",
            "POST /v1/operator/share/view", "POST /v1/star/share/view",
        )
        val ESSENTIAL = setOf(
            "GET /user/choices", "POST /user/notice/start", "POST /user/notice/display", "POST /user/choices/decisions",
            "POST /user/logout", "POST /user/refresh", "POST /user/password/reset", "POST /user/password/reset_request",
            "POST /user/share-revocation/verify", "POST /user/share-revocation/prepare",
            "POST /user/share-revocation/confirm", "POST /user/share-revocation/receipt",
            "GET /user/open-api/tokens", "GET /user/open-api/permissions", "DELETE /user/open-api/tokens/{tokenId}",
            "PATCH /user/open-api/tokens/{tokenId}/scopes", "GET /user/operator-match/connections",
            "DELETE /user/operator-match/connections/{id}", "GET /user/integration-tokens", "GET /user/integration-tokens/scopes",
            "DELETE /user/integration-tokens/{tokenId}", "DELETE /v1/accounts/share", "DELETE /v1/accounts/share/v2",
            "DELETE /v1/operator/share", "GET /v1/beta/me", "GET /v1/beta/status",
            "GET /v1/operator/training-run/review-accounts", "GET /v1/operator/training-run", "DELETE /v1/operator/training-run",
            "POST /v1/operator/training-run/batches/{execution_id}/resolve",
            "GET /v1/public/config", "GET /version", "GET /v1/inventory/catalog", "GET /v1/operator/catalog",
            "GET /v1/recruitment/catalog", "GET /v1/achievements/catalog",
        )
    }
}

@Order(Ordered.HIGHEST_PRECEDENCE)
@RestControllerAdvice
class ConsentAdvice {
    @ExceptionHandler(ConsentException::class)
    fun refusal(error: ConsentException, request: HttpServletRequest): ResponseEntity<*> {
        val external = request.servletPath.startsWith("/open-api/")
        val code = if (external) "operation_unavailable" else error.code
        val message = if (external) "当前操作不可用" else error.message.orEmpty()
        return ResponseEntity.status(error.status).contentType(MediaType.APPLICATION_JSON).cacheControl(CacheControl.noStore())
            .body(mapOf("error" to mapOf("code" to code, "message" to message)))
    }

    @ExceptionHandler(FeatureDisabledException::class)
    fun disabled(error: FeatureDisabledException) = featureDisabledResponse(error)
}

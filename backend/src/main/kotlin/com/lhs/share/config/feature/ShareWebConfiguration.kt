package com.lhs.share.config.feature

import jakarta.servlet.http.HttpServletRequest
import jakarta.servlet.http.HttpServletResponse
import org.springframework.web.servlet.HandlerInterceptor
import org.springframework.web.servlet.HandlerMapping
import org.springframework.web.servlet.config.annotation.InterceptorRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer
import org.springframework.http.HttpStatus
import com.lhs.share.hub.service.operator.OperatorApiException

class ShareWebConfiguration(private val features: FeatureSettings, private val state: ShareStateStore) : WebMvcConfigurer {
    override fun addInterceptors(registry: InterceptorRegistry) {
        registry.addInterceptor(object : HandlerInterceptor {
            override fun preHandle(request: HttpServletRequest, response: HttpServletResponse, handler: Any): Boolean {
                response.setHeader("Cache-Control", "private, no-store")
                response.setHeader("Referrer-Policy", "no-referrer")
                response.setHeader("X-Robots-Tag", "noindex, nofollow, noarchive, nosnippet")
                response.addHeader("Vary", "Authorization")
                val pattern = request.getAttribute(HandlerMapping.BEST_MATCHING_PATTERN_ATTRIBUTE).toString()
                if (request.method in setOf("PUT", "POST", "PATCH", "DELETE") &&
                    pattern in LEGACY && request.getHeader("If-Match") != null
                ) {
                    throw OperatorApiException(HttpStatus.CONFLICT, "share_refresh_required", "请重新打开分享设置")
                }
                return true
            }
        }).order(-110).addPathPatterns(
            "/v1/operator/share/**", "/v1/star/share/**", "/v1/accounts/share/**", "/user/share-revocation/**",
            "/v1/accounts/*/game", "/v1/accounts/*/game-check", "/user/info", "/user/search", "/hub/post/**",
        )

        // 先限流。共享锁由 MVC 在同步响应写完（包括异常处理）后释放。
        registry.addInterceptor(object : HandlerInterceptor {
            override fun preHandle(request: HttpServletRequest, response: HttpServletResponse, handler: Any): Boolean {
                if (request.method == "OPTIONS") return true
                val pattern = request.getAttribute(HandlerMapping.BEST_MATCHING_PATTERN_ATTRIBUTE).toString()
                features.requireView(if (pattern.startsWith("/v1/operator/")) "operator" else "star")
                request.setAttribute(LEASE, state.enter())
                return true
            }

            override fun afterCompletion(request: HttpServletRequest, response: HttpServletResponse, handler: Any, ex: Exception?) {
                (request.getAttribute(LEASE) as? AutoCloseable)?.close()
            }
        }).order(10).addPathPatterns("/v1/operator/share/view/**", "/v1/star/share/view/**")
    }

    private companion object {
        const val LEASE = "yuanhub.share.read-lease"
        val LEGACY = setOf("/v1/operator/share", "/v1/operator/share/regenerate", "/v1/accounts/share", "/v1/accounts/share/regenerate")
    }
}

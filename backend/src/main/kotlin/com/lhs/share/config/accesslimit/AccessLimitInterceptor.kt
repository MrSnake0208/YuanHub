package com.lhs.share.config.accesslimit

import com.lhs.share.common.utils.IpUtil
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.fail
import com.lhs.share.service.DataTransferService
import io.github.oshai.kotlinlogging.KotlinLogging
import jakarta.servlet.http.HttpServletRequest
import jakarta.servlet.http.HttpServletResponse
import org.springframework.core.io.ClassPathResource
import org.springframework.data.redis.core.StringRedisTemplate
import org.springframework.data.redis.core.script.RedisScript
import org.springframework.http.HttpHeaders
import org.springframework.http.HttpStatus
import org.springframework.web.method.HandlerMethod
import org.springframework.web.servlet.HandlerInterceptor
import java.security.MessageDigest
import java.util.HexFormat

/**
 * [AccessLimit] 注解的拦截器实现。
 *
 * 按身份、HTTP 方法和接口路径计数。登录请求按 userId，OpenAPI Bearer 请求按连接码摘要；
 * 无凭据时回退为真实 IP，byIp 则始终按真实 IP。
 * Redis 计数使用固定时间窗口：仅第一次请求设置 TTL，后续请求不会续期窗口。
 */
class AccessLimitInterceptor(
    private val stringRedisTemplate: StringRedisTemplate,
    private val dataTransferService: DataTransferService,
    private val authenticationHelper: AuthenticationHelper,
) : HandlerInterceptor {
    private val log = KotlinLogging.logger { }

    private val incrementFixedWindowScript: RedisScript<Long> = RedisScript.of(
        ClassPathResource("redis-lua/accessLimitIncrementFixedWindow.lua"),
        Long::class.java,
    )

    @Throws(Exception::class)
    override fun preHandle(request: HttpServletRequest, response: HttpServletResponse, handler: Any): Boolean {
        val ann = (handler as? HandlerMethod)?.method?.getAnnotation(AccessLimit::class.java) ?: return true
        val authenticatedIdentity = if (ann.byIp) {
            null
        } else {
            authenticationHelper.obtainUserId()?.let { "user:$it" } ?: openApiIdentity(request)
        }
        val identity = authenticatedIdentity ?: "ip:${IpUtil.getIpAddr(request)}"
        val key = "access-limit:$identity:${request.method}:${request.requestURI}"

        val count = stringRedisTemplate.execute(
            incrementFixedWindowScript,
            listOf(key),
            ann.second.toString(),
        ) ?: 1L

        if (count > ann.times) {
            val identityType = identity.substringBefore(':')
            log.info { "$identityType ${request.method} ${request.requestURI} 请求过于频繁 ($count/${ann.times})" }
            val result = fail(HttpStatus.TOO_MANY_REQUESTS.value(), "请求过于频繁")
            response.setHeader("Retry-After", ann.second.toString())
            dataTransferService.writeJson(response, result, HttpStatus.TOO_MANY_REQUESTS.value())
            return false
        }

        return true
    }

    private fun openApiIdentity(request: HttpServletRequest): String? {
        if (!request.requestURI.startsWith("/open-api/")) return null
        val token = request.getHeader(HttpHeaders.AUTHORIZATION)
            ?.takeIf { it.startsWith("Bearer ", ignoreCase = true) }
            ?.substringAfter(' ')
            ?.trim()
            ?.takeIf { it.isNotEmpty() } ?: return null
        val digest = MessageDigest.getInstance("SHA-256").digest(token.toByteArray())
        return "token:${HexFormat.of().formatHex(digest, 0, 16)}"
    }
}

package com.lhs.share.config.clientversion

import com.lhs.share.service.ClientVersionStatistics
import jakarta.servlet.http.HttpServletRequest
import jakarta.servlet.http.HttpServletResponse
import org.springframework.web.servlet.HandlerInterceptor

/**
 * 客户端版本统计拦截器。
 *
 * 前端只在本来就会触发跨域预检的请求上携带 X-YuanHub-Client 头；
 * 这里只做计数，不校验、不拦截，版本不合法时直接忽略。
 */
class ClientVersionInterceptor(private val statistics: ClientVersionStatistics) : HandlerInterceptor {
    @Throws(Exception::class)
    override fun preHandle(request: HttpServletRequest, response: HttpServletResponse, handler: Any): Boolean {
        val version = request.getHeader(CLIENT_HEADER)
            ?.trim()
            ?.takeIf { it.length <= MAX_VERSION_LENGTH && VERSION_PATTERN.matches(it) }
            ?: return true
        statistics.record(version)
        return true
    }

    private companion object {
        const val CLIENT_HEADER = "X-YuanHub-Client"
        const val MAX_VERSION_LENGTH = 40
        val VERSION_PATTERN = Regex("""\d+\.\d+\.\d+(?:-[A-Za-z0-9.]+)?""")
    }
}

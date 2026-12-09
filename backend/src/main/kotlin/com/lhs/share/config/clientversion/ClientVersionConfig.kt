package com.lhs.share.config.clientversion

import com.lhs.share.service.ClientVersionStatistics
import org.springframework.context.annotation.Configuration
import org.springframework.web.servlet.config.annotation.InterceptorRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer

/**
 * 注册客户端版本统计拦截器
 */
@Configuration
class ClientVersionConfig(
    private val clientVersionStatistics: ClientVersionStatistics,
) : WebMvcConfigurer {
    override fun addInterceptors(registry: InterceptorRegistry) {
        registry.addInterceptor(ClientVersionInterceptor(clientVersionStatistics))
    }
}

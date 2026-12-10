package com.lhs.share.config.clientversion

import com.lhs.share.service.ClientVersionStatistics
import org.springframework.beans.factory.ObjectProvider
import org.springframework.context.annotation.Configuration
import org.springframework.web.servlet.config.annotation.InterceptorRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer

/**
 * 注册客户端版本统计拦截器
 */
@Configuration
class ClientVersionConfig(
    private val clientVersionStatisticsProvider: ObjectProvider<ClientVersionStatistics>,
) : WebMvcConfigurer {
    override fun addInterceptors(registry: InterceptorRegistry) {
        val stats = clientVersionStatisticsProvider.ifAvailable ?: return
        registry.addInterceptor(ClientVersionInterceptor(stats))
    }
}

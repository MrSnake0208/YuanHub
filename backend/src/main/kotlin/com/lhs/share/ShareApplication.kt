package com.lhs.share

import com.lhs.share.config.feature.FeatureSettings
import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.boot.autoconfigure.SpringBootApplication
import org.springframework.boot.autoconfigure.data.mongo.MongoRepositoriesAutoConfiguration
import org.springframework.boot.context.properties.ConfigurationPropertiesScan
import org.springframework.boot.runApplication
import org.springframework.cache.annotation.EnableCaching
import org.springframework.context.annotation.Bean
import org.springframework.scheduling.annotation.EnableAsync
import org.springframework.scheduling.annotation.EnableScheduling
import org.springframework.security.config.annotation.method.configuration.EnableMethodSecurity

/**
 * 应用入口
 *
 * 开启异步任务、缓存抽象、定时任务和方法级安全校验
 */
@EnableAsync
@EnableCaching
@EnableScheduling
@SpringBootApplication(exclude = [MongoRepositoriesAutoConfiguration::class])
@ConfigurationPropertiesScan
@EnableMethodSecurity
class ShareApplication {
    @Bean
    fun featureSettings(): FeatureSettings = FeatureSettings.current.also { settings ->
        val log = KotlinLogging.logger { }
        settings.releaseConfig.items.forEach { (key, item) ->
            log.info { "Feature $key=${item.value} source=${item.source}" }
        }
    }
}

fun main(args: Array<String>) {
    // 在 Spring 实例化业务 Bean、执行初始化与定时任务前完成自检。
    FeatureSettings.current
    runApplication<ShareApplication>(*args)
}

package com.lhs.share

import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.config.feature.ShareWebConfiguration
import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.boot.autoconfigure.SpringBootApplication
import org.springframework.boot.autoconfigure.data.mongo.MongoRepositoriesAutoConfiguration
import org.springframework.boot.context.properties.ConfigurationPropertiesScan
import org.springframework.boot.runApplication
import org.springframework.cache.annotation.EnableCaching
import org.springframework.context.annotation.Bean
import org.springframework.core.env.Environment
import org.springframework.core.env.Profiles
import java.nio.file.Path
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
    fun shareStateStore(settings: FeatureSettings, environment: Environment): ShareStateStore {
        val managed = System.getenv("YUANHUB_JAR") != null || environment.acceptsProfiles(Profiles.of("prod")) ||
            settings.releaseConfig.instanceProfile == "controlled"
        return ShareStateStore(settings, if (managed) Path.of("shared/state") else null)
    }

    @Bean
    fun shareWebConfiguration(settings: FeatureSettings, state: ShareStateStore) = ShareWebConfiguration(settings, state)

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

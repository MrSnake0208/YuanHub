package com.lhs.share.service

import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.data.redis.core.StringRedisTemplate
import org.springframework.scheduling.annotation.Scheduled
import org.springframework.stereotype.Service
import java.time.Duration
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong

private val log = KotlinLogging.logger { }

/**
 * 客户端版本请求统计。
 *
 * 前端只在会触发跨域预检的请求上携带 X-YuanHub-Client 版本头，拦截器在此累积内存计数，
 * 每 60 秒批量写入 Redis Hash：键 yuanhub:client-version:<yyyyMMdd>（业务时区），
 * 字段为版本号，HINCRBY 累加并设 8 天过期。蓝绿两个槽位共用 Redis，天然累加。
 * Redis 失败仅记日志并把计数放回缓冲，不影响请求；内存条目数与单日字段数同设上限，
 * 超出后忽略新版本，flush 后移除计数已清零的闲置条目。
 */
@Service
class ClientVersionStatistics(private val redis: StringRedisTemplate) {
    private val buffer = ConcurrentHashMap<String, AtomicLong>()

    fun record(version: String) {
        // 内存中不同版本数与 Redis 字段数同设上限；超出后新版本直接忽略。
        if (buffer.size >= MAX_VERSIONS && version !in buffer) return
        buffer.computeIfAbsent(version) { AtomicLong() }.incrementAndGet()
    }

    /** 最近 N 天每天各版本的请求次数，按日期升序返回。 */
    fun recentDailyCounts(days: Int): Map<String, Map<String, Long>> {
        val today = LocalDate.now(BUSINESS_ZONE)
        return (days - 1 downTo 0).associate { offset ->
            val date = today.minusDays(offset.toLong())
            val counts = try {
                redis.opsForHash<String, String, String>().entries(redisKey(date))
                    .mapNotNull { (version, count) -> count.toLongOrNull()?.let { version to it } }
                    .toMap()
            } catch (error: Exception) {
                log.warn { "读取客户端版本统计失败: ${error.javaClass.simpleName}" }
                emptyMap()
            }
            date.format(DAY_FORMAT) to counts
        }
    }

    @Scheduled(fixedDelay = 60_000, initialDelay = 60_000)
    fun flushToRedis() {
        if (buffer.isEmpty()) return
        val day = redisKey(LocalDate.now(BUSINESS_ZONE))
        buffer.forEach { (version, counter) ->
            val pending = counter.getAndSet(0L)
            if (pending <= 0L) {
                // 移除计数已清零的闲置条目；remove 按实例匹配，与并发 record 互不覆盖，
                // 极端窗口内迟到的单次计数最多丢失一次，之后的 record 会重建条目。
                buffer.remove(version, counter)
                return@forEach
            }
            if (!flushVersion(day, version, pending)) {
                // 写入失败把计数放回缓冲，期间新增的计数仍然保留。
                counter.addAndGet(pending)
            }
        }
    }

    private fun flushVersion(day: String, version: String, count: Long): Boolean = try {
        val hash = redis.opsForHash<String, String, String>()
        if (hash.hasKey(day, version) || (hash.size(day) ?: 0L) < MAX_FIELDS) {
            hash.increment(day, version, count)
            runCatching { redis.expire(day, Duration.ofDays(EXPIRE_DAYS)) }
                .onFailure { log.warn { "设置客户端版本统计过期时间失败: ${it.javaClass.simpleName}" } }
        } else {
            log.info { "客户端版本统计单日字段数已达上限，忽略新版本 $version" }
        }
        true
    } catch (error: Exception) {
        log.warn { "写入客户端版本统计失败: ${error.javaClass.simpleName}" }
        false
    }

    private companion object {
        val BUSINESS_ZONE: ZoneId = ZoneId.of("Asia/Shanghai")
        val DAY_FORMAT: DateTimeFormatter = DateTimeFormatter.BASIC_ISO_DATE
        const val KEY_PREFIX = "yuanhub:client-version:"
        const val MAX_VERSIONS = 200
        const val MAX_FIELDS = MAX_VERSIONS.toLong()
        const val EXPIRE_DAYS = 8L

        fun redisKey(date: LocalDate) = KEY_PREFIX + date.format(DAY_FORMAT)
    }
}

package com.lhs.share.config

import com.github.benmanes.caffeine.cache.Caffeine
import org.springframework.transaction.support.TransactionSynchronization
import org.springframework.transaction.support.TransactionSynchronizationManager
import java.util.concurrent.TimeUnit

/** Never publish or consume a process-wide snapshot inside a database transaction. */
internal class LocalReadCache<K : Any, V : Any>(private val ttlSeconds: Long, private val capacity: Long) {
    private fun newCache() = if (ttlSeconds > 0) {
        Caffeine.newBuilder().maximumSize(capacity).expireAfterWrite(ttlSeconds, TimeUnit.SECONDS).build<K, V>()
    } else {
        null
    }

    @Volatile private var cache = newCache()

    fun get(key: K, load: () -> V): V {
        val current = cache ?: return load()
        if (TransactionSynchronizationManager.isActualTransactionActive()) return load()
        return requireNotNull(current.get(key) { load() })
    }

    fun replaceIfCurrent(key: K, previous: V, updated: V) {
        if (cache != null) afterWrite { cache?.asMap()?.replace(key, previous, updated) }
    }

    fun invalidate(key: K) {
        if (cache != null) afterWrite { cache?.invalidate(key) }
    }

    fun clear() {
        // An in-flight load against the previous generation cannot refill this one.
        if (cache != null) afterWrite { cache = newCache() }
    }

    private fun afterWrite(action: () -> Unit) {
        if (TransactionSynchronizationManager.isSynchronizationActive()) {
            TransactionSynchronizationManager.registerSynchronization(object : TransactionSynchronization {
                override fun afterCompletion(status: Int) = action()
            })
        } else {
            action()
        }
    }
}

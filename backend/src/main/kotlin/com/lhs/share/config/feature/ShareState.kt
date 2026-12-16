package com.lhs.share.config.feature

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.service.operator.OperatorApiException
import java.io.IOException
import java.nio.channels.FileChannel
import java.nio.channels.FileLock
import java.nio.channels.OverlappingFileLockException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.StandardOpenOption
import java.security.MessageDigest
import java.util.HexFormat
import org.springframework.http.HttpStatus

/** 上次完全关闭的代次与内容授权代次一起变化，不能随代码或预设回退。 */
data class ShareState(
    val epoch: Long,
    val operator: Long,
    val star: Long,
    val locked: Boolean,
    val operatorMode: String,
    val starMode: String,
) {
    fun closedAt(view: String): Long = when (view) {
        "operator" -> operator
        "star" -> star
        else -> error("Unknown share view")
    }

    fun mode(view: String): String = when (view) {
        "operator" -> operatorMode
        "star" -> starMode
        else -> error("Unknown share view")
    }
}

fun FeatureSettings.viewMode(view: String): ShareMode {
    val feature = when (view) {
        "operator" -> Feature.SHARE_OPERATOR_BOX
        "star" -> Feature.SHARE_STAR_BAG
        else -> error("Unknown share view")
    }
    return if (isEnabled(feature)) shareMode else ShareMode.DISABLED
}

fun FeatureSettings.requireView(view: String) {
    require(Feature.ONLINE_SHARE)
    require(if (view == "operator") Feature.SHARE_OPERATOR_BOX else Feature.SHARE_STAR_BAG)
}

internal fun shareUnavailable(): Nothing =
    throw OperatorApiException(HttpStatus.SERVICE_UNAVAILABLE, "share_unavailable", "分享暂时不可用，请稍后再试")

/**
 * 两个槽位共用同一锁文件。JVM 的 FileLock 不能重叠，进程内持有一把共享锁并计数。
 * 脚本写入 locked 后以 POSIX 独占锁等待在途响应结束。只读元数据探针不参与排空。
 */
class ShareStateStore(private val features: FeatureSettings, private val directory: Path?) {
    private val mapper = ObjectMapper().enable(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)
        .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
    private var highest: ShareState? = null
    private var channel: FileChannel? = null
    private var lock: FileLock? = null
    private var readers = 0
    private val local = ShareState(1, 0, 0, false, features.viewMode("operator").code, features.viewMode("star").code)

    @Synchronized
    fun snapshot(): ShareState? {
        val dir = directory ?: return local
        return try {
            val file = dir.resolve("share-content-epoch")
            val proof = dir.resolve("share-content.sha256")
            if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS) || !Files.isRegularFile(proof, LinkOption.NOFOLLOW_LINKS) ||
                !Files.isRegularFile(dir.resolve("share-content.lock"), LinkOption.NOFOLLOW_LINKS) ||
                Files.size(file) > 2048 || Files.size(proof) != 64L
            ) return null
            val bytes = Files.readAllBytes(file)
            val digest = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes))
            if (Files.readString(proof) != digest) return null
            val node = mapper.readTree(bytes)
            if (node.size() != 6 || !node.path("locked").isBoolean) return null
            for (key in listOf("epoch", "operator", "star")) {
                val value = node.path(key)
                if (!value.isIntegralNumber || !value.canConvertToLong() || value.longValue() < 0) return null
            }
            val state = ShareState(
                node["epoch"].longValue(), node["operator"].longValue(), node["star"].longValue(),
                node["locked"].booleanValue(), node.path("operator_mode").asText(), node.path("star_mode").asText(),
            )
            val previous = highest
            if (state.epoch == 0L) return null
            if (previous != null && (state.epoch < previous.epoch || state.operator < previous.operator || state.star < previous.star)) return null
            for (view in listOf("operator", "star")) {
                if (state.closedAt(view) > state.epoch || ShareMode.entries.none { it.code == state.mode(view) }) return null
                if (state.mode(view) == "disabled" && state.closedAt(view) == 0L) return null
            }
            highest = state
            state
        } catch (_: IOException) {
            null
        }
    }

    fun active(): ShareState? = snapshot()?.takeIf {
        !it.locked && it.operatorMode == features.viewMode("operator").code && it.starMode == features.viewMode("star").code
    }

    @Synchronized
    fun enter(): AutoCloseable {
        if (directory != null && readers == 0) {
            try {
                val file = FileChannel.open(directory.resolve("share-content.lock"), StandardOpenOption.READ, LinkOption.NOFOLLOW_LINKS)
                channel = file
                lock = file.tryLock(0, Long.MAX_VALUE, true)
            } catch (_: IOException) {
                channel?.close()
                shareUnavailable()
            } catch (_: OverlappingFileLockException) {
                channel?.close()
                shareUnavailable()
            }
            if (lock == null) {
                channel?.close()
                shareUnavailable()
            }
        }
        readers++
        return AutoCloseable { leave() }
    }

    @Synchronized
    private fun leave() {
        if (--readers == 0) {
            try {
                lock?.release()
            } finally {
                channel?.close()
                lock = null
                channel = null
            }
        }
    }
}

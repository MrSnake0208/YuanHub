package com.lhs.share.hub.service.media

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.MediaKind
import com.lhs.share.hub.repository.entity.effectiveKind
import java.nio.file.Files
import java.nio.file.Path

private val generatedId = Regex("med_[0-9a-f]{16}")
private val feedbackExtensions = setOf("jpg", "png", "webp", "txt", "log", "json", "pdf", "zip")

internal fun MediaAsset.hasFeedbackStorageKey(): Boolean =
    privateStorage && feedbackUpload && storageBackend == null && diagnosticEventId == null &&
        contributionRequestKey == null && generatedId.matches(id.orEmpty()) &&
        storagePath.substringBeforeLast('.') == id && storagePath.substringAfterLast('.') in feedbackExtensions

internal fun MediaAsset.hasDiagnosticStorageKey(): Boolean {
    if (!privateStorage || diagnosticEventId == null || feedbackUpload || feedbackTicketId != null ||
        contributionRequestKey != null || !generatedId.matches(id.orEmpty())
    ) return false
    return when (storageBackend) {
        "cos" -> when (mime) {
            "application/gzip" -> storagePath == "diagnostics/logs/$id.log.gz"
            "image/jpeg" -> storagePath == "diagnostics/images/$id.jpg"
            else -> false
        }
        null -> when (mime) {
            "application/json" -> storagePath == "diagnostic-$id.json"
            "image/jpeg" -> storagePath == "diagnostic-$id.jpg" && effectiveKind() == MediaKind.IMAGE
            else -> false
        }
        else -> false
    }
}

/** 校验实际目录，含尚未创建的末级目录，避免私有件经静态映射或目录别名公开。 */
internal fun mediaRoots(config: ShareProperties.Media): Pair<Path, Path> {
    fun resolve(dir: String): Path {
        require(dir.isNotBlank())
        val path = Path.of(dir).toAbsolutePath().normalize()
        val existing = generateSequence(path) { it.parent }.first { Files.exists(it, java.nio.file.LinkOption.NOFOLLOW_LINKS) }
        return existing.toRealPath().resolve(existing.relativize(path)).normalize()
    }
    val publicRoot = resolve(config.dir)
    val privateRoot = resolve(config.privateDir)
    require(!privateRoot.startsWith(publicRoot) && !publicRoot.startsWith(privateRoot)) { "媒体目录配置不安全" }
    return publicRoot to privateRoot
}

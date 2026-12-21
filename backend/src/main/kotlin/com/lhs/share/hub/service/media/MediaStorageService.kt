package com.lhs.share.hub.service.media

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.hub.repository.MediaAssetRepository
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.MediaKind
import com.lhs.share.hub.repository.entity.effectiveKind
import org.slf4j.LoggerFactory
import org.springframework.core.io.FileSystemResource
import org.springframework.core.io.Resource
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionSynchronization
import org.springframework.transaction.support.TransactionSynchronizationManager
import org.springframework.web.multipart.MultipartFile
import org.springframework.web.server.ResponseStatusException
import java.io.IOException
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.security.SecureRandom
import java.time.Instant
import java.util.Locale

/**
 * Hub 库媒体文件存储服务
 *
 * 处理文件上传校验、磁盘/COS 存储及元数据持久化。
 * 公开图片映射到 /media/;诊断图片可写 COS,私有媒体须经过调用方授权读取。
 */
@Service
class MediaStorageService(
    private val mediaAssetRepository: MediaAssetRepository,
    private val properties: ShareProperties,
    val cosStorage: CosMediaStorage = CosMediaStorage(properties),
) {
    private val random = SecureRandom()
    val cleanupPaused: Boolean get() = properties.media.cleanupPaused
    private val hexChars = "0123456789abcdef"

    private data class UploadType(
        val kind: MediaKind,
        val mime: String,
        val extension: String,
    )

    /**
     * 上传文件:校验 → 临时文件 → 本地正式文件或 COS 对象 → 元数据持久化。
     *
     * @param ownerUserId 上传用户 id
     * @param file 上传的 multipart 文件
     * @return 持久化后的 [MediaAsset]
     * @throws ResponseStatusException 校验失败时抛出
     */
    fun upload(
        ownerUserId: String,
        file: MultipartFile,
        privateStorage: Boolean = false,
        diagnosticEventId: String? = null,
        diagnosticExpiresAt: Instant? = null,
        publicImageOnly: Boolean = false,
        feedbackUpload: Boolean = false,
    ): MediaAsset {
        require(diagnosticEventId == null || privateStorage) { "Diagnostic media must be private" }
        require(!feedbackUpload || (privateStorage && diagnosticEventId == null))
        // 校验文件非空
        if (file.isEmpty) {
            throw ResponseStatusException(HttpStatus.BAD_REQUEST, "上传文件为空")
        }

        val originalName = file.originalFilename.orEmpty()
        val uploadType = classify(originalName, file.contentType)
        if (publicImageOnly && (privateStorage || uploadType.kind != MediaKind.IMAGE)) {
            throw ResponseStatusException(HttpStatus.BAD_REQUEST, "帮助中心仅支持上传 JPG、PNG 或 WebP 图片")
        }

        // 先用 multipart 元数据快速拒绝明显超限的请求,落盘后再按实际字节数复核
        val maxSize = properties.media.maxSize
        if (file.size > maxSize) {
            throw ResponseStatusException(
                HttpStatus.PAYLOAD_TOO_LARGE,
                "文件大小超过限制(${maxSize / 1024 / 1024} MiB)",
            )
        }

        // 生成唯一 id
        val medId = generateMedId()
        val filePrefix = if (diagnosticEventId == null) medId else "diagnostic-$medId"
        val storedFileName = "$filePrefix.${uploadType.extension}"
        val useCos = privateStorage && uploadType.kind == MediaKind.IMAGE && diagnosticEventId != null && cosStorage.enabled
        val storagePath = when {
            useCos -> "diagnostics/images/$medId.jpg"
            uploadType.kind == MediaKind.IMAGE && !privateStorage -> "/media/$storedFileName"
            else -> storedFileName
        }

        // 确保存储目录存在
        val mediaDir = storageRoot(if (privateStorage) MediaKind.FILE else uploadType.kind)
        try {
            Files.createDirectories(mediaDir)
        } catch (e: IOException) {
            throw ResponseStatusException(HttpStatus.INTERNAL_SERVER_ERROR, "无法创建存储目录")
        }

        val tempPath = try {
            Files.createTempFile(mediaDir, "$filePrefix-", ".upload")
        } catch (e: IOException) {
            throw ResponseStatusException(HttpStatus.INTERNAL_SERVER_ERROR, "无法创建临时文件", e)
        }
        val targetPath = mediaDir.resolve(storedFileName)
        var cosUploaded = false
        try {
            file.inputStream.use { input ->
                Files.copy(input, tempPath, StandardCopyOption.REPLACE_EXISTING)
            }
            val storedSize = Files.size(tempPath)
            if (storedSize == 0L) {
                throw ResponseStatusException(HttpStatus.BAD_REQUEST, "上传文件为空")
            }
            if (storedSize > maxSize) {
                throw ResponseStatusException(
                    HttpStatus.PAYLOAD_TOO_LARGE,
                    "文件大小超过限制(${maxSize / 1024 / 1024} MiB)",
                )
            }
            val header = Files.newInputStream(tempPath).use { input -> input.readNBytes(CONTENT_PREFIX_SIZE) }
            if (!hasExpectedContent(header, uploadType.mime)) {
                throw ResponseStatusException(HttpStatus.BAD_REQUEST, contentMismatchMessage(header, uploadType.mime))
            }

            if (useCos) {
                cosStorage.put(storagePath, tempPath, uploadType.mime, storedSize)
                cosUploaded = true
            } else {
                moveToTarget(tempPath, targetPath)
            }

            // 持久化元数据;任一步失败都清理本次产生的文件
            val asset = MediaAsset(
                id = medId,
                ownerUserId = ownerUserId,
                originalName = originalName.ifBlank { storedFileName },
                mime = uploadType.mime,
                size = storedSize,
                storagePath = storagePath,
                kind = uploadType.kind,
                privateStorage = privateStorage,
                feedbackUpload = feedbackUpload,
                diagnosticEventId = diagnosticEventId,
                diagnosticExpiresAt = diagnosticExpiresAt,
                storageBackend = if (useCos) "cos" else null,
            )
            return mediaAssetRepository.save(asset).also {
                if (publicImageOnly && TransactionSynchronizationManager.isSynchronizationActive()) {
                    TransactionSynchronizationManager.registerSynchronization(object : TransactionSynchronization {
                        override fun afterCompletion(status: Int) {
                            if (status == TransactionSynchronization.STATUS_ROLLED_BACK) deleteQuietly(targetPath)
                        }
                    })
                }
            }
        } catch (e: Exception) {
            if (useCos) {
                if (cosUploaded) {
                    try {
                        cosStorage.delete(storagePath)
                    } catch (_: Exception) {
                        logger.warn("COS 上传回滚删除失败")
                    }
                }
            } else {
                cleanup(tempPath, targetPath)
            }
            if (e is IOException) throw ResponseStatusException(HttpStatus.INTERNAL_SERVER_ERROR, "文件写入失败", e)
            throw e
        } finally {
            if (useCos) deleteQuietly(tempPath)
        }
    }

    fun createPendingDiagnosticImage(ownerUserId: String, eventId: String, size: Long, expiresAt: Instant): MediaAsset {
        check(cosStorage.enabled) { "COS direct upload is unavailable" }
        require(size in 1..524288)
        val id = generateMedId()
        return mediaAssetRepository.save(
            MediaAsset(
                id = id,
                ownerUserId = ownerUserId,
                originalName = "$id.jpg",
                mime = "image/jpeg",
                size = size,
                storagePath = "diagnostics/images/$id.jpg",
                kind = MediaKind.IMAGE,
                privateStorage = true,
                diagnosticEventId = eventId,
                diagnosticExpiresAt = expiresAt,
                storageBackend = "cos",
                status = "pending",
            ),
        )
    }

    fun createPendingDiagnosticLog(ownerUserId: String, eventId: String, size: Long, expiresAt: Instant): MediaAsset {
        check(cosStorage.enabled) { "COS direct upload is unavailable" }
        require(size in 1..(4L * 1024 * 1024))
        val id = generateMedId()
        return mediaAssetRepository.save(
            MediaAsset(
                id = id,
                ownerUserId = ownerUserId,
                originalName = "$eventId.log.gz",
                mime = "application/gzip",
                size = size,
                storagePath = "diagnostics/logs/$id.log.gz",
                kind = MediaKind.FILE,
                privateStorage = true,
                diagnosticEventId = eventId,
                diagnosticExpiresAt = expiresAt,
                storageBackend = "cos",
                status = "pending",
            ),
        )
    }

    /** Diagnostic retention deletes the private file before removing its database reference. */
    fun deletePrivateFile(asset: MediaAsset) {
        if (!asset.privateStorage || asset.diagnosticEventId == null) {
            throw IllegalArgumentException("Only private diagnostic files can be deleted")
        }
        require(asset.hasDiagnosticStorageKey())
        if (asset.storageBackend == "cos") {
            cosStorage.delete(asset.storagePath)
            return
        }
        val path = storageRoot(MediaKind.FILE).resolve(asset.storagePath)
        require(!Files.isSymbolicLink(path))
        Files.deleteIfExists(path)
    }

    /** Only diagnostic-prefixed files can be reclaimed after a rolled-back or terminated ingestion. */
    fun deleteDiagnosticOrphans(before: Instant) {
        val root = storageRoot(MediaKind.FILE)
        if (!Files.isDirectory(root)) return
        val pattern = Regex("diagnostic-(med_[0-9a-f]{16})(?:\\.(?:jpg|json)|-.*\\.upload)")
        Files.list(root).use { paths ->
            paths.forEach { path ->
                val match = pattern.matchEntire(path.fileName.toString())
                if (match != null && Files.getLastModifiedTime(path).toInstant() < before) {
                    if (!mediaAssetRepository.existsById(match.groupValues[1])) Files.deleteIfExists(path)
                }
            }
        }
    }

    fun loadPrivateFile(asset: MediaAsset): Resource {
        if (asset.effectiveKind() != MediaKind.FILE) throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
        return loadAuthorizedAsset(asset)
    }

    /**
     * Safe machine-facing read for an already authorized feedback media asset.
     *
     * The caller must prove ticket ownership/reference first. This method only
     * resolves the stored asset inside the configured root for its actual kind.
     */
    fun loadAuthorizedAsset(asset: MediaAsset): Resource {
        val kind = asset.effectiveKind()
        if (asset.deletedAt != null || asset.status != "ready" || asset.storageBackend !in setOf(null, "cos") ||
            (asset.diagnosticEventId != null &&
                (!asset.hasDiagnosticStorageKey() || asset.diagnosticExpiresAt?.isAfter(Instant.now()) != true)) ||
            (asset.feedbackUpload && !asset.hasFeedbackStorageKey())
        ) {
            throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
        }
        if (asset.storageBackend == "cos") {
            val diagnosticLog = kind == MediaKind.FILE && asset.mime == "application/gzip" && asset.diagnosticEventId != null
            // 共建直传截图仅通过共建的签名读取入口访问。
            if (asset.diagnosticEventId == null || !asset.privateStorage || (kind != MediaKind.IMAGE && !diagnosticLog) || asset.status != "ready" ||
                asset.contributionRequestKey != null
            ) {
                throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
            }
            return cosStorage.load(asset.storagePath)
        }
        val storageKey = when (kind) {
            MediaKind.IMAGE ->
                if (asset.privateStorage) {
                    asset.storagePath
                } else {
                    asset.storagePath
                        .takeIf { it.startsWith("/media/") }
                        ?.removePrefix("/media/")
                        ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
                }
            MediaKind.FILE -> asset.storagePath
        }
        val relativePath = try {
            Path.of(storageKey)
        } catch (_: Exception) {
            throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
        }
        if (relativePath.isAbsolute || relativePath.nameCount != 1 || relativePath.fileName.toString() != storageKey) {
            throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
        }
        val root = storageRoot(if (asset.privateStorage) MediaKind.FILE else kind)
        val path = root.resolve(relativePath).normalize()
        if (!path.startsWith(root) || !Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) {
            throw ResponseStatusException(HttpStatus.NOT_FOUND, "附件不存在")
        }
        return FileSystemResource(path)
    }

    private fun classify(originalName: String, contentType: String?): UploadType {
        val extension = originalName.substringAfterLast('.', "").lowercase(Locale.ROOT)
        val declaredMime = contentType
            ?.substringBefore(';')
            ?.trim()
            ?.lowercase(Locale.ROOT)
            .orEmpty()
        val type = when (extension) {
            "jpg", "jpeg" -> UploadType(MediaKind.IMAGE, "image/jpeg", "jpg")
                .takeIf { declaredMime == "image/jpeg" }
            "png" -> UploadType(MediaKind.IMAGE, "image/png", "png")
                .takeIf { declaredMime == "image/png" }
            "webp" -> UploadType(MediaKind.IMAGE, "image/webp", "webp")
                .takeIf { declaredMime == "image/webp" }
            "txt", "log" -> UploadType(MediaKind.FILE, "text/plain", extension)
                .takeIf { declaredMime in TEXT_FILE_MIMES }
            "json" -> UploadType(MediaKind.FILE, "application/json", "json")
                .takeIf { declaredMime == "application/json" }
            "pdf" -> UploadType(MediaKind.FILE, "application/pdf", "pdf")
                .takeIf { declaredMime == "application/pdf" }
            "zip" -> UploadType(MediaKind.FILE, "application/zip", "zip")
                .takeIf { declaredMime == "application/zip" || declaredMime == "application/x-zip-compressed" }
            else -> null
        }
        return type ?: throw ResponseStatusException(
            HttpStatus.BAD_REQUEST,
            "仅支持 JPG、PNG、WebP、TXT、LOG、JSON、PDF 或 ZIP",
        )
    }

    private fun storageRoot(kind: MediaKind): Path {
        val (publicRoot, privateRoot) = mediaRoots(properties.media)
        return if (kind == MediaKind.IMAGE) publicRoot else privateRoot
    }

    private fun moveToTarget(source: Path, target: Path) {
        try {
            Files.move(source, target, StandardCopyOption.ATOMIC_MOVE)
        } catch (_: AtomicMoveNotSupportedException) {
            Files.move(source, target)
        }
    }

    private fun contentMismatchMessage(header: ByteArray, mime: String): String = when {
        mime != "application/zip" -> "文件实际内容和后缀名对不上，可能是改过后缀或文件已损坏，请检查后再上传"
        startsWith(header, RAR_SIGNATURE) -> "这个压缩包实际是 RAR 格式，请重新压缩成 ZIP 后再上传"
        startsWith(header, SEVEN_ZIP_SIGNATURE) -> "这个压缩包实际是 7z 格式，请重新压缩成 ZIP 后再上传"
        else -> "这个文件不是真正的 ZIP 压缩包，请重新压缩成 ZIP 后再上传"
    }

    fun hasExpectedContent(header: ByteArray, mime: String): Boolean = when (mime) {
        "image/jpeg" -> startsWith(header, JPEG_SIGNATURE)
        "image/png" -> startsWith(header, PNG_SIGNATURE)
        "image/webp" -> startsWith(header, RIFF_SIGNATURE) && startsWith(header, WEBP_SIGNATURE, 8)
        "application/pdf" -> startsWith(header, PDF_SIGNATURE)
        "application/zip" -> ZIP_SIGNATURES.any { startsWith(header, it) }
        "text/plain", "application/json" -> header.none { it == 0.toByte() }
        else -> false
    }

    private fun startsWith(actual: ByteArray, expected: ByteArray, offset: Int = 0): Boolean {
        return actual.size >= offset + expected.size && expected.indices.all { actual[offset + it] == expected[it] }
    }

    private fun cleanup(tempPath: Path, targetPath: Path) {
        deleteQuietly(tempPath)
        deleteQuietly(targetPath)
    }

    private fun deleteQuietly(path: Path) {
        try {
            Files.deleteIfExists(path)
        } catch (_: Exception) {
            // 清理失败不能覆盖原始上传或元数据异常
        }
    }

    /**
     * 生成 med_<16位hex> 格式的唯一 id
     */
    private fun generateMedId(): String {
        val bytes = ByteArray(8)
        random.nextBytes(bytes)
        val hex = bytes.joinToString("") { b ->
            val v = b.toInt() and 0xFF
            "${hexChars[v shr 4]}${hexChars[v and 0x0F]}"
        }
        return "med_$hex"
    }

    companion object {
        private val logger = LoggerFactory.getLogger(MediaStorageService::class.java)
        private const val CONTENT_PREFIX_SIZE = 8192
        private val TEXT_FILE_MIMES = setOf("", "text/plain", "text/x-log", "application/octet-stream")
        private val JPEG_SIGNATURE = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte())
        private val PNG_SIGNATURE = byteArrayOf(
            0x89.toByte(),
            0x50.toByte(),
            0x4E.toByte(),
            0x47.toByte(),
            0x0D.toByte(),
            0x0A.toByte(),
            0x1A.toByte(),
            0x0A.toByte(),
        )
        private val RIFF_SIGNATURE = byteArrayOf(0x52, 0x49, 0x46, 0x46)
            .map { it.toByte() }
            .toByteArray()
        private val WEBP_SIGNATURE = byteArrayOf(0x57, 0x45, 0x42, 0x50)
            .map { it.toByte() }
            .toByteArray()
        private val PDF_SIGNATURE = "%PDF-".toByteArray()
        private val RAR_SIGNATURE = byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07)
        private val SEVEN_ZIP_SIGNATURE = byteArrayOf(0x37, 0x7A, 0xBC.toByte(), 0xAF.toByte(), 0x27, 0x1C)
        private val ZIP_SIGNATURES = listOf(
            byteArrayOf(0x50, 0x4B, 0x03, 0x04),
            byteArrayOf(0x50, 0x4B, 0x05, 0x06),
            byteArrayOf(0x50, 0x4B, 0x07, 0x08),
        )
    }
}

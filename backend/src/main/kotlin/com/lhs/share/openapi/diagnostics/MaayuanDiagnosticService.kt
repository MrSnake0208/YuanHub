package com.lhs.share.openapi.diagnostics

import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.hub.repository.entity.FeedbackAgentReview
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.repository.entity.MaayuanDiagnosticEvent
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.MediaKind
import com.lhs.share.hub.service.media.MediaStorageService
import com.lhs.share.openapi.OpenApiPrincipal
import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.scheduling.annotation.Scheduled
import org.springframework.stereotype.Service
import org.springframework.transaction.PlatformTransactionManager
import org.springframework.transaction.support.TransactionTemplate
import java.time.Duration
import java.time.Instant
import javax.mail.internet.ContentDisposition
import javax.mail.internet.ContentType
import javax.mail.internet.MimeMultipart
import javax.mail.util.ByteArrayDataSource

internal val DIAGNOSTIC_RAW_RETENTION: Duration = Duration.ofDays(30)
internal val DIAGNOSTIC_EVENT_RETENTION: Duration = Duration.ofDays(90)
internal const val DIAGNOSTIC_SOURCE = "maayuan_diagnostic"
internal const val DIAGNOSTIC_IMAGE_LIMIT = 10L * 1024 * 1024 * 1024

@Document("maayuan_diagnostic_storage")
data class DiagnosticStorageBudget(@Id val id: String = "images", val bytes: Long = 0)

/** Keep only the event key after payload retention, so old retries cannot recreate an event. */
@Document("maayuan_diagnostic_receipts")
data class DiagnosticEventReceipt(@Id val id: String)

@Service
class MaayuanDiagnosticService(
    private val parser: MaayuanDiagnosticParser,
    private val quotas: MaayuanDiagnosticQuota,
    private val media: MediaStorageService,
    private val recorder: MaayuanDiagnosticIssueRecorder,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    @param:Qualifier("hubTransactionManager") transactionManager: PlatformTransactionManager,
    private val features: FeatureSettings = FeatureSettings.current,
) {
    private val log = KotlinLogging.logger { }
    private val transactions = TransactionTemplate(transactionManager)

    fun receive(principal: OpenApiPrincipal, body: ByteArray, contentType: String, reward: Boolean = false): DiagnosticReceipt {
        features.require(Feature.DIAGNOSTICS_INTAKE)
        val (manifestBytes, files) = multipart(body, contentType)
        val manifest = if (reward) parser.parseReward(manifestBytes) else parser.parse(manifestBytes)
        if (manifest.images.size != files.size) diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Image index/count mismatch")
        if (recorded(manifest.eventId)) {
            return DiagnosticReceipt("duplicate", manifest.eventId)
        }
        val images = files.mapIndexed { index, bytes ->
            val roi = manifest.images[index].roi
            decodeDiagnosticImage(bytes, roi[2], roi[3], reencode = true)
        }
        quotas.packet(principal, files.sumOf { it.size.toLong() }, starScan = manifest.feature == "star_backpack_scan")
        return persist(principal, manifest, images.size, images.sumOf { it.size.toLong() }) { index, now ->
            media.upload(
                principal.userId,
                DiagnosticUpload("diagnostic-$index.jpg", "image/jpeg", images[index]),
                privateStorage = true,
                diagnosticEventId = manifest.eventId,
                diagnosticExpiresAt = now.plus(DIAGNOSTIC_RAW_RETENTION),
            )
        }
    }

    fun intents(principal: OpenApiPrincipal, body: ByteArray): DiagnosticIntentReceipt {
        features.require(Feature.DIAGNOSTICS_INTAKE)
        if (!media.cosStorage.enabled) diagnosticError(HttpStatus.CONFLICT, "direct_upload_unavailable")
        val request = parser.parseIntent(body)
        val manifest = request.manifest
        if (recorded(manifest.eventId)) return DiagnosticIntentReceipt("duplicate", manifest.eventId)
        val bytes = request.uploads.sumOf { it.size } + (request.log?.size ?: 0L)
        quotas.packet(principal, bytes, starScan = manifest.feature == "star_backpack_scan")
        val uploads = mutableListOf<DiagnosticUploadIntent>()
        var logUpload: DiagnosticLogUploadIntent? = null
        val createLog: ((Instant) -> MediaAsset)? = request.log?.let { declaration ->
            { now ->
                val asset = media.createPendingDiagnosticLog(
                    principal.userId,
                    manifest.eventId,
                    declaration.size,
                    now.plus(DIAGNOSTIC_RAW_RETENTION),
                )
                val headers = mapOf(
                    "Content-Type" to "application/gzip",
                    "Content-MD5" to declaration.contentMd5,
                    "Content-Length" to asset.size.toString(),
                )
                features.require(Feature.DIAGNOSTICS_INTAKE)
                logUpload = DiagnosticLogUploadIntent(
                    "PUT",
                    media.cosStorage.presignPut(asset.storagePath, headers),
                    headers,
                    media.cosStorage.putUrlTtlSeconds,
                )
                asset
            }
        }
        val result = persist(principal, manifest, request.uploads.size, bytes, createLog) { index, now ->
            val asset = media.createPendingDiagnosticImage(
                principal.userId,
                manifest.eventId,
                request.uploads[index].size,
                now.plus(DIAGNOSTIC_RAW_RETENTION),
            )
            val headers = mapOf(
                "Content-Type" to "image/jpeg",
                "Content-MD5" to request.uploads[index].contentMd5,
                "Content-Length" to asset.size.toString(),
            )
            features.require(Feature.DIAGNOSTICS_INTAKE)
            uploads +=
                DiagnosticUploadIntent(
                    index,
                    "PUT",
                    media.cosStorage.presignPut(asset.storagePath, headers),
                    headers,
                    media.cosStorage.putUrlTtlSeconds,
                )
            asset
        }
        return DiagnosticIntentReceipt(
            result.status,
            manifest.eventId,
            if (result.status == "accepted") uploads else emptyList(),
            if (result.status == "accepted") logUpload else null,
        )
    }

    private fun persist(
        principal: OpenApiPrincipal,
        manifest: MaayuanDiagnosticManifest,
        imageCount: Int,
        imageBytes: Long,
        createLog: ((Instant) -> MediaAsset)? = null,
        createImage: (Int, Instant) -> MediaAsset,
    ): DiagnosticReceipt {
        val assets = mutableListOf<MediaAsset>()
        val now = Instant.now()
        var status = "accepted"
        try {
            transactions.executeWithoutResult {
                val reserved = imageBytes == 0L || reserveImages(imageBytes)
                status = if (reserved) "accepted" else "accepted_without_images"
                assets += media.upload(
                    principal.userId,
                    DiagnosticUpload("manifest.json", "application/json", parser.bytes(manifest)),
                    privateStorage = true,
                    diagnosticEventId = manifest.eventId,
                    diagnosticExpiresAt = now.plus(DIAGNOSTIC_EVENT_RETENTION),
                )
                if (reserved) {
                    repeat(imageCount) { index ->
                        assets += createImage(index, now)
                    }
                    createLog?.let { assets += it(now) }
                }
                features.require(Feature.DIAGNOSTICS_INTAKE)
                recorder.record(principal, manifest, assets, now)
                mongo.insert(DiagnosticEventReceipt(manifest.eventId))
            }
            return DiagnosticReceipt(status, manifest.eventId)
        } catch (error: Exception) {
            // An insert may have committed before a network error; never remove its referenced evidence.
            val existing = mongo.findById(manifest.eventId, MaayuanDiagnosticEvent::class.java)
            val referenced = existing?.let {
                listOfNotNull(it.manifestAssetId, it.log?.assetId) + it.images.map { image -> image.assetId }
            }.orEmpty()
            assets.filterNot { it.id in referenced }.forEach(::deleteAsset)
            val ownsCommittedAssets = assets.isNotEmpty() && assets.all { it.id in referenced }
            if (existing != null && ownsCommittedAssets) return DiagnosticReceipt(status, manifest.eventId)
            if (recorded(manifest.eventId)) return DiagnosticReceipt("duplicate", manifest.eventId)
            throw error
        }
    }

    fun complete(principal: OpenApiPrincipal, eventId: String, body: ByteArray): DiagnosticCompleteReceipt {
        features.require(Feature.DIAGNOSTICS_INTAKE)
        parser.requireEmptyObject(body)
        val id = eventId.lowercase()
        val event = mongo.findById(id, MaayuanDiagnosticEvent::class.java)
            ?: diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic event not found")
        if (event.summary.feature == REWARD_SCREENSHOT || event.userId != principal.userId || event.accountId != principal.accountId ||
            !event.createdAt.isAfter(Instant.now().minus(DIAGNOSTIC_RAW_RETENTION))
        ) {
            diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic event not found")
        }
        if (event.images.none { it.status == "pending" } && event.log?.status != "pending") {
            return DiagnosticCompleteReceipt(
                images = event.images.mapIndexed { index, image ->
                    DiagnosticCompleteImage(index, image.status)
                },
                log = event.log?.let { DiagnosticCompleteLog(it.status) },
            )
        }
        val manifestAsset = mongo.findById(event.manifestAssetId, MediaAsset::class.java)
            ?: diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic manifest expired")
        if (manifestAsset.diagnosticEventId != id || manifestAsset.ownerUserId != principal.userId || !manifestAsset.privateStorage ||
            manifestAsset.deletedAt != null || manifestAsset.diagnosticExpiresAt?.isAfter(Instant.now()) != true
        ) {
            diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic manifest not found")
        }
        event.images.forEach { image ->
            if (image.status != "pending") return@forEach
            val asset = mongo.findById(image.assetId, MediaAsset::class.java)
            if (asset != null && (
                    asset.diagnosticEventId != id || asset.ownerUserId != principal.userId ||
                        !asset.privateStorage || asset.storageBackend != "cos" || asset.kind != MediaKind.IMAGE
                    )
            ) {
                diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic image not found")
            }
            val status = when {
                asset == null -> "missing"
                asset.status != "pending" -> asset.status
                else -> confirmUpload(asset, 524288)
            }
            completeAssetStatus(id, image.assetId, asset, status, "images")
        }
        event.log?.takeIf { it.status == "pending" }?.let { log ->
            val asset = mongo.findById(log.assetId, MediaAsset::class.java)
            if (asset != null && (
                    asset.diagnosticEventId != id || asset.ownerUserId != principal.userId || !asset.privateStorage ||
                        asset.storageBackend != "cos" || asset.kind != MediaKind.FILE || asset.mime != "application/gzip"
                    )
            ) {
                diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic log not found")
            }
            val status = when {
                asset == null -> "missing"
                asset.status != "pending" -> asset.status
                else -> confirmUpload(asset, DIAGNOSTIC_LOG_COMPRESSED_LIMIT)
            }
            completeAssetStatus(id, log.assetId, asset, status, "log")
        }
        val completed = mongo.findById(id, MaayuanDiagnosticEvent::class.java)
            ?: diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic event not found")
        return DiagnosticCompleteReceipt(
            images = completed.images.mapIndexed { index, image ->
                DiagnosticCompleteImage(index, image.status)
            },
            log = completed.log?.let { DiagnosticCompleteLog(it.status) },
        )
    }

    private fun completeAssetStatus(eventId: String, assetId: String, asset: MediaAsset?, status: String, field: String) {
        transactions.executeWithoutResult {
            features.require(Feature.DIAGNOSTICS_INTAKE)
            var finalStatus = status
            if (asset != null && asset.status == "pending") {
                // A conditional transition and the budget decrement commit together, including concurrent complete calls.
                val pending = Query(
                    Criteria.where("_id").`is`(asset.id).and("status").`is`("pending")
                        .and("diagnosticEventId").`is`(eventId).and("ownerUserId").`is`(asset.ownerUserId)
                        .and("deletedAt").`is`(null).and("diagnosticExpiresAt").gt(Instant.now()),
                )
                val changed = mongo.findAndModify(pending, Update().set("status", status), MediaAsset::class.java)
                if (changed == null) {
                    finalStatus = mongo.findById(assetId, MediaAsset::class.java)?.takeIf {
                        it.diagnosticEventId == eventId && it.ownerUserId == asset.ownerUserId && it.deletedAt == null &&
                            it.diagnosticExpiresAt?.isAfter(Instant.now()) == true && it.status != "pending"
                    }?.status ?: diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic upload expired")
                } else if (status in setOf("missing", "invalid")) {
                    releaseImages(changed.size)
                }
            }
            val reference = Query(
                Criteria.where("_id").`is`(eventId).and("$field.assetId").`is`(assetId)
                    .and("createdAt").gt(Instant.now().minus(DIAGNOSTIC_RAW_RETENTION)),
            )
            val path = if (field == "images") "images.$.status" else "log.status"
            if (mongo.updateFirst(reference, Update().set(path, finalStatus), MaayuanDiagnosticEvent::class.java).matchedCount != 1L) {
                diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic event expired")
            }
        }
    }

    // ready confirms the upload only. Validate the exact bytes served by the read endpoints.
    private fun confirmUpload(asset: MediaAsset, maxBytes: Int): String {
        if (asset.deletedAt != null || asset.diagnosticExpiresAt?.isAfter(Instant.now()) != true) {
            diagnosticError(HttpStatus.NOT_FOUND, "Diagnostic upload expired")
        }
        val size = media.cosStorage.headSize(asset.storagePath) ?: return "missing"
        if (size == asset.size && size in 1..maxBytes) return "ready"
        media.cosStorage.delete(asset.storagePath)
        return "invalid"
    }

    private fun multipart(body: ByteArray, contentType: String): Pair<ByteArray, List<ByteArray>> {
        if (body.size > MaayuanDiagnosticFilter.MAX_REQUEST_BYTES) diagnosticError(HttpStatus.PAYLOAD_TOO_LARGE, "Request exceeds 2 MiB")
        try {
            val type = ContentType(contentType)
            if (!type.match("multipart/form-data") || type.getParameter("boundary").isNullOrBlank()) {
                diagnosticError(HttpStatus.BAD_REQUEST, "Invalid multipart boundary")
            }
            val multipart = MimeMultipart(ByteArrayDataSource(body, contentType))
            if (multipart.count !in 1..4 || !multipart.isComplete) diagnosticError(HttpStatus.BAD_REQUEST, "Invalid multipart parts")
            var manifest: ByteArray? = null
            val files = mutableListOf<ByteArray>()
            repeat(multipart.count) { index ->
                val part = multipart.getBodyPart(index)
                val disposition = ContentDisposition(part.getHeader("Content-Disposition")?.singleOrNull().orEmpty())
                val name = disposition.getParameter("name")
                val mime = ContentType(part.contentType).baseType.lowercase()
                val encoding = part.getHeader("Content-Transfer-Encoding")?.singleOrNull()?.lowercase()
                if (disposition.disposition != "form-data" || encoding !in listOf(null, "binary", "8bit")) {
                    diagnosticError(HttpStatus.BAD_REQUEST, "Invalid multipart disposition/encoding")
                }
                val bytes = part.inputStream.use { it.readNBytes(512 * 1024 + 1) }
                when (name) {
                    "manifest" -> {
                        if (manifest != null || mime != "application/json") diagnosticError(HttpStatus.BAD_REQUEST, "Invalid manifest part")
                        if (bytes.size > 64 * 1024) diagnosticError(HttpStatus.PAYLOAD_TOO_LARGE, "manifest exceeds 64 KiB")
                        manifest = bytes
                    }
                    "files" -> {
                        if (mime != "image/jpeg") diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Expected JPEG")
                        if (bytes.size > 512 * 1024) diagnosticError(HttpStatus.PAYLOAD_TOO_LARGE, "JPEG exceeds 512 KiB")
                        files += bytes
                    }
                    else -> diagnosticError(HttpStatus.BAD_REQUEST, "Unknown multipart field")
                }
            }
            return (manifest ?: diagnosticError(HttpStatus.BAD_REQUEST, "Missing manifest")) to files
        } catch (error: org.springframework.web.server.ResponseStatusException) {
            throw error
        } catch (_: Exception) {
            diagnosticError(HttpStatus.BAD_REQUEST, "Invalid multipart body")
        }
    }

    private fun reserveImages(bytes: Long): Boolean {
        val key = Query(Criteria.where("_id").`is`("images"))
        mongo.upsert(key, Update().setOnInsert("bytes", 0L), DiagnosticStorageBudget::class.java)
        val room = Query(Criteria.where("_id").`is`("images").and("bytes").lte(DIAGNOSTIC_IMAGE_LIMIT - bytes))
        return mongo.findAndModify(
            room,
            Update().inc("bytes", bytes),
            FindAndModifyOptions.options().returnNew(true),
            DiagnosticStorageBudget::class.java,
        ) != null
    }

    private fun releaseImages(bytes: Long) {
        mongo.updateFirst(Query(Criteria.where("_id").`is`("images")), Update().inc("bytes", -bytes), DiagnosticStorageBudget::class.java)
    }

    private fun deleteAsset(asset: MediaAsset) {
        media.deletePrivateFile(asset)
        val query = Query(Criteria.where("_id").`is`(asset.id))
        if (!mongo.exists(query, MediaAsset::class.java)) return
        transactions.executeWithoutResult {
            val removed = mongo.findAndRemove(query, MediaAsset::class.java) ?: return@executeWithoutResult
            if ((removed.kind == MediaKind.IMAGE || removed.mime == "application/gzip") && removed.status !in setOf("missing", "invalid")) {
                releaseImages(removed.size)
            }
            val reference = org.bson.Document("id", asset.id)
            mongo.updateMulti(
                Query(Criteria.where("source").`is`(DIAGNOSTIC_SOURCE)),
                Update().pull("messages.$[].images", reference).pull("messages.$[].files", reference),
                FeedbackTicket::class.java,
            )
        }
    }

    @Scheduled(fixedDelay = 3_600_000, initialDelay = 60_000)
    fun cleanup() {
        if (!media.cleanupPaused) cleanupAt(Instant.now())
    }

    fun cleanupAt(now: Instant) {
        val expired = Criteria.where("diagnosticEventId").ne(null).and("diagnosticExpiresAt").lte(now)
        mongo.stream(Query(expired), MediaAsset::class.java).use { assets -> assets.forEach { cleanupAsset(it) } }
        val oldEvents = Query(Criteria.where("createdAt").lte(now.minus(DIAGNOSTIC_EVENT_RETENTION)))
        mongo.stream(oldEvents, MaayuanDiagnosticEvent::class.java).use { events ->
            events.forEach { event ->
                val attachments = mongo.find(Query(Criteria.where("diagnosticEventId").`is`(event.id)), MediaAsset::class.java)
                if (attachments.all { it.diagnosticExpiresAt?.let { expiry -> expiry <= now } == true && cleanupAsset(it) }) {
                    mongo.remove(Query(Criteria.where("_id").`is`(event.id)), MaayuanDiagnosticEvent::class.java)
                }
            }
        }
        val oldTickets = Query(Criteria.where("source").`is`(DIAGNOSTIC_SOURCE).and("createdAt").lte(now.minus(DIAGNOSTIC_EVENT_RETENTION)))
        mongo.stream(oldTickets, FeedbackTicket::class.java).use { tickets ->
            tickets.forEach { ticket ->
                val event = checkNotNull(ticket.id).removePrefix("rpt_diag_")
                val attachments = mongo.find(Query(Criteria.where("diagnosticEventId").`is`(event)), MediaAsset::class.java)
                if (attachments.all { it.diagnosticExpiresAt?.let { expiry -> expiry <= now } == true && cleanupAsset(it) }) {
                    transactions.executeWithoutResult {
                        val related = Query(Criteria.where("ticketId").`is`(ticket.id))
                        mongo.remove(related, FeedbackAgentReview::class.java)
                        mongo.remove(related, FeedbackWorkflowEvent::class.java)
                        mongo.remove(Query(Criteria.where("_id").`is`(ticket.id)), FeedbackTicket::class.java)
                    }
                }
            }
        }
        runCatching { media.deleteDiagnosticOrphans(now.minus(Duration.ofHours(1))) }
            .onFailure { log.error { "Diagnostic orphan cleanup will retry: ${it.javaClass.simpleName}" } }
    }

    private fun cleanupAsset(asset: MediaAsset): Boolean = try {
        check(asset.diagnosticExpiresAt != null && asset.feedbackTicketId == null && !asset.feedbackUpload)
        val eventId = checkNotNull(asset.diagnosticEventId)
        val event = mongo.findById(eventId, MaayuanDiagnosticEvent::class.java)
        val legacy = mongo.findById("rpt_diag_$eventId", FeedbackTicket::class.java)
        check(event != null || legacy?.source == DIAGNOSTIC_SOURCE)
        if (event != null) {
            check(event.userId == asset.ownerUserId)
            check(asset.id == event.manifestAssetId || event.images.any { it.assetId == asset.id } || event.log?.assetId == asset.id)
        }
        if (legacy != null) check(legacy.source == DIAGNOSTIC_SOURCE && legacy.reporterUserId == asset.ownerUserId)
        deleteAsset(asset)
        true
    } catch (error: Exception) {
        log.error { "Diagnostic media cleanup will retry: ${error.javaClass.simpleName}" }
        false
    }

    private fun recorded(eventId: String): Boolean =
        mongo.exists(Query(Criteria.where("_id").`is`(eventId)), DiagnosticEventReceipt::class.java)
}

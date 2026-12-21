package com.lhs.share.openapi.diagnostics

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.handler.GlobalExceptionHandler
import com.lhs.share.handler.IntegrationExceptionHandler
import com.lhs.share.hub.repository.entity.FeedbackDiagnosticSummary
import com.lhs.share.hub.repository.entity.MaayuanDiagnosticEvent
import com.lhs.share.hub.repository.entity.MaayuanDiagnosticImage
import com.lhs.share.hub.repository.entity.MaayuanDiagnosticIssue
import com.lhs.share.hub.repository.entity.MaayuanDiagnosticLog
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.MediaKind
import com.lhs.share.hub.service.media.MediaStorageService
import com.lhs.share.hub.service.operator.PanelContributionService
import com.lhs.share.hub.service.report.FeedbackAccessService
import com.lhs.share.hub.service.report.FeedbackArea
import com.lhs.share.openapi.OpenApiPrincipal
import com.lhs.share.openapi.integration.IntegrationPrincipal
import com.lhs.share.openapi.integration.IntegrationScope
import com.lhs.share.openapi.integration.IntegrationTokenService
import com.mongodb.client.result.UpdateResult
import io.mockk.Called
import io.mockk.every
import io.mockk.mockk
import io.mockk.slot
import io.mockk.verify
import org.bson.Document
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.core.io.ByteArrayResource
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Update
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.content
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.web.server.ResponseStatusException
import java.io.ByteArrayOutputStream
import java.time.Instant
import java.util.stream.Stream
import java.util.zip.GZIPOutputStream

class MaayuanDiagnosticOwnershipTest {
    private val mapper = jacksonObjectMapper()
    private val parser = MaayuanDiagnosticParser(mapper)
    private val now = Instant.now()

    @Test
    fun `external analysis checks diagnostic scope and manifest rights before closing downloads`() {
        val features = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_EXTERNAL_ANALYSIS" to "false"))
        val tokens = mockk<IntegrationTokenService>()
        val mongo = mockk<MongoTemplate>()
        val access = mockk<FeedbackAccessService>()
        val media = mockk<MediaStorageService>()
        val center = MaayuanDiagnosticCenterService(mongo, access, mockk(), media, mapper, features)
        val reader = IntegrationPrincipal("id", "reader", "AI", setOf("diagnostics:read"), setOf(FeedbackArea.MAAYUAN))
        every { tokens.validateAuthorization("Bearer read", IntegrationScope.DIAGNOSTICS_READ) } returns reader
        every { mongo.findById("event", MaayuanDiagnosticEvent::class.java) } returns logEvent("event")
        every { access.operatorAreas("reader") } returns emptySet()
        val mvc = MockMvcBuilders.standaloneSetup(OpenApiMaayuanDiagnosticController(center, tokens, features))
            .setControllerAdvice(IntegrationExceptionHandler(), GlobalExceptionHandler()).build()
        fun read(path: String) = mvc.perform(get("/open-api/maayuan-diagnostics/$path").header("Authorization", "Bearer read"))
        read("events/event/media/manifest").andExpect(status().isForbidden)
        every { access.operatorAreas("reader") } returns setOf(FeedbackArea.MAAYUAN)
        for (path in listOf("events/event/media/manifest", "events/event", "issues/id")) {
            read(path).andExpect(status().isNotFound).andExpect(jsonPath("$.error.feature").value("externalAnalysis"))
        }
        every { tokens.validateAuthorization("Bearer read", IntegrationScope.DIAGNOSTICS_READ) } returns reader.copy(feedbackAreas = null)
        read("issues/id").andExpect(status().isForbidden)
        verify(exactly = 0) { media.loadAuthorizedAsset(any()) }
    }

    @Test
    fun `reader downloads only ready images of the requested event`() {
        val image = asset("image").copy(mime = "image/jpeg", diagnosticEventId = "event")
        val event = logEvent("event").copy(images = listOf(MaayuanDiagnosticImage("image", "name_area")))
        val mongo = mockk<MongoTemplate>()
        val access = mockk<FeedbackAccessService>()
        val media = mockk<MediaStorageService>()
        every { mongo.findById("event", MaayuanDiagnosticEvent::class.java) } returns event
        every { access.operatorAreas("reader") } returns emptySet()
        every { mongo.findById("image", MediaAsset::class.java) } returns image
        every { media.loadAuthorizedAsset(image) } returns ByteArrayResource(byteArrayOf(1))
        val center = MaayuanDiagnosticCenterService(mongo, access, mockk(), media, mapper)

        val tokens = mockk<IntegrationTokenService>()
        val reader = IntegrationPrincipal("id", "reader", "AI", setOf("diagnostics:read"), setOf(FeedbackArea.MAAYUAN))
        every { tokens.validateAuthorization("Bearer read", IntegrationScope.DIAGNOSTICS_READ) } returns reader
        val mvc = MockMvcBuilders.standaloneSetup(OpenApiMaayuanDiagnosticController(center, tokens))
            .setControllerAdvice(IntegrationExceptionHandler()).build()
        val path = "/open-api/maayuan-diagnostics/events/event"
        fun download(id: String) = mvc.perform(get("$path/media/$id").header("Authorization", "Bearer read"))

        download("image").andExpect(status().isOk)
        download("manifest").andExpect(status().isForbidden)
        download("log").andExpect(status().isNotFound)
        download("another-image").andExpect(status().isNotFound)
        for (unavailable in listOf(
            image.copy(diagnosticEventId = "other"),
            image.copy(ownerUserId = "other"),
            image.copy(mime = "application/gzip"),
            image.copy(status = "pending"),
            image.copy(diagnosticExpiresAt = now),
        )) {
            every { mongo.findById("image", MediaAsset::class.java) } returns unavailable
            download("image").andExpect(status().isNotFound)
        }
        val manifest = asset("manifest").copy(diagnosticEventId = event.id)
        every { mongo.findById("manifest", MediaAsset::class.java) } returns manifest
        every { media.loadAuthorizedAsset(manifest) } returns ByteArrayResource("""{"trace":[],"issues":[],"images":[]}""".toByteArray())
        mvc.perform(get(path).header("Authorization", "Bearer read")).andExpect(status().isOk)
            .andExpect(jsonPath("$.data.id").value(event.id))
            .andExpect(jsonPath("$.data.manifest.trace").doesNotExist())
            .andExpect(jsonPath("$.data.log").doesNotExist())

        every { tokens.validateAuthorization("Bearer read", IntegrationScope.DIAGNOSTICS_READ) } returns reader.copy(feedbackAreas = null)
        download("image").andExpect(status().isForbidden)
        verify(exactly = 1) { media.loadAuthorizedAsset(image) }
    }

    @Test
    fun `operator groups replace mixed historical IDs with only their own subject`() {
        val manifest = parser.parse(diagnosticManifest()).copy(
            issues = listOf(DiagnosticIssue("data_review", "disc", operatorIds = listOf("char_a", "char_b"))),
        )
        val mongo = mockk<MongoTemplate>()
        val updates = mutableListOf<Update>()
        every { mongo.findById(any(), MaayuanDiagnosticIssue::class.java) } returns MaayuanDiagnosticIssue(
            "old", "old", "data_review", "data_review", "operator", "char_a",
            firstSeenAt = now, lastSeenAt = now, latestEventId = "old", operatorIds = listOf("char_a", "char_b"),
        )
        every { mongo.upsert(any(), capture(updates), MaayuanDiagnosticIssue::class.java) } returns UpdateResult.acknowledged(1, 1, null)
        every { mongo.insert(any<MaayuanDiagnosticEvent>()) } answers { firstArg() }

        MaayuanDiagnosticIssueRecorder(mongo).record(OpenApiPrincipal("user", "account"), manifest, listOf(asset("manifest")), now)

        assertEquals(
            listOf(listOf("char_a"), listOf("char_b")),
            updates.map { it.updateObject.get("\$set", Document::class.java)["operatorIds"] },
        )
    }

    @Test
    fun `shared recorder preserves owners for ready and pending uploads including unknown identity`() {
        val original = parser.parse(diagnosticManifest())
        val manifest = original.copy(images = original.images + original.images.single().copy(index = 1, operatorId = null))
        for (status in listOf("ready", "pending")) {
            val mongo = mockk<MongoTemplate>()
            val saved = slot<MaayuanDiagnosticEvent>()
            every { mongo.findById(any(), MaayuanDiagnosticIssue::class.java) } returns null
            every { mongo.upsert(any(), any<Update>(), MaayuanDiagnosticIssue::class.java) } returns UpdateResult.acknowledged(1, 1, null)
            every { mongo.insert(capture(saved)) } answers { firstArg() }

            MaayuanDiagnosticIssueRecorder(mongo).record(
                OpenApiPrincipal("user", "account"),
                manifest,
                listOf(asset("manifest"), asset("image", status), asset("unknown", status)),
                now,
            )

            assertEquals(listOf("char_test", null), saved.captured.images.map { it.operatorId })
            assertEquals(listOf(status, status), saved.captured.images.map { it.status })
        }
    }

    @Test
    fun `event responses backfill missing owners from manifest without changing the stored event`() {
        val manifest = parser.parse(diagnosticManifest())
        val json = parser.bytes(
            manifest.copy(
                images = listOf(
                    manifest.images.single(),
                    manifest.images.single().copy(index = 1, operatorId = "char_b"),
                    manifest.images.single().copy(index = 2, operatorId = null),
                ),
            ),
        )
        val stored = MaayuanDiagnosticEvent(
            manifest.eventId,
            "user",
            "account",
            now,
            FeedbackDiagnosticSummary("operator_info_collection", "failed", emptyList(), listOf("char_test", "char_b"), "1"),
            "manifest",
            listOf(
                MaayuanDiagnosticImage("new", "disc_cells", operatorId = "char_saved"),
                MaayuanDiagnosticImage("legacy", "name_area"),
                MaayuanDiagnosticImage("unknown", "name_area"),
            ),
            emptyList(),
        )
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        val manifestAsset = asset("manifest").copy(diagnosticEventId = stored.id)
        every { mongo.findById(stored.id, MaayuanDiagnosticEvent::class.java) } returns stored
        every { mongo.findById(any(), MediaAsset::class.java) } answers { if (firstArg<String>() == "manifest") manifestAsset else null }
        every { media.loadAuthorizedAsset(manifestAsset) } returns ByteArrayResource(json)
        val service = MaayuanDiagnosticCenterService(mongo, mockk(), mockk(), media, mapper)

        for (includeTrace in listOf(false, true)) {
            val response = service.event(stored.id, includeTrace = includeTrace)
            assertEquals(listOf("char_saved", "char_b", null), response.images.map { it.operatorId })
            val snakeJson = mapper.copy().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
                .valueToTree<JsonNode>(response.images)
            assertEquals("char_b", snakeJson.at("/1/operator_id").asText())
        }
        assertNull(stored.images[1].operatorId)
    }

    @Test
    fun `intents combine image and log quotas and reserve neither upload when storage is full`() {
        val mongo = mockk<MongoTemplate>(relaxed = true)
        val media = mockk<MediaStorageService>(relaxed = true)
        val quotas = mockk<MaayuanDiagnosticQuota>(relaxed = true)
        val events = mutableListOf<MaayuanDiagnosticEvent>()
        val principal = OpenApiPrincipal("user", "account")
        val manifest = parser.parse(diagnosticManifest())
        val image = asset("image", "pending").copy(mime = "image/jpeg", kind = MediaKind.IMAGE)
        val log = logAsset(manifest.eventId, gzip("运行完成".toByteArray()))
        every { mongo.exists(any(), DiagnosticEventReceipt::class.java) } returns false
        every { mongo.findById(any(), MaayuanDiagnosticIssue::class.java) } returns null
        every { mongo.insert(capture(events)) } answers { firstArg() }
        every { mongo.findAndModify(any(), any<Update>(), any<FindAndModifyOptions>(), DiagnosticStorageBudget::class.java) } returns
            DiagnosticStorageBudget(bytes = 100)
        every { media.cosStorage.enabled } returns true
        every { media.cosStorage.putUrlTtlSeconds } returns 600
        every { media.cosStorage.presignPut(any(), any()) } returns "https://signed"
        every { media.upload(any(), any(), any(), any(), any()) } returns asset("manifest")
        every { media.createPendingDiagnosticImage(any(), any(), any(), any()) } returns image
        every { media.createPendingDiagnosticLog(any(), any(), any(), any()) } returns log
        val service = ingestion(mongo, media, quotas)
        val intent = mapper.createObjectNode().apply {
            set<JsonNode>("manifest", mapper.readTree(parser.bytes(manifest)))
            putArray("uploads").addObject().put("size", 100).put("content_md5", "AAAAAAAAAAAAAAAAAAAAAA==")
        }
        val old = service.intents(principal, mapper.writeValueAsBytes(intent))
        assertNull(old.logUpload)
        assertNull(events.last().log)
        intent.putObject("log").put("size", log.size).put("content_md5", "AAAAAAAAAAAAAAAAAAAAAA==")
        val receipt = service.intents(principal, mapper.writeValueAsBytes(intent))
        assertEquals("application/gzip", receipt.logUpload?.headers?.get("Content-Type"))
        assertEquals(log.size.toString(), receipt.logUpload?.headers?.get("Content-Length"))
        assertEquals("AAAAAAAAAAAAAAAAAAAAAA==", receipt.logUpload?.headers?.get("Content-MD5"))
        assertEquals(MaayuanDiagnosticLog("log", "pending", log.size), events.last().log)
        assertEquals(listOf("image"), events.last().images.map { it.assetId })
        verify { quotas.packet(principal, 100, any()) }
        verify { quotas.packet(principal, 100 + log.size, any()) }
        every { mongo.findAndModify(any(), any<Update>(), any<FindAndModifyOptions>(), DiagnosticStorageBudget::class.java) } returns null
        val refused = service.intents(principal, mapper.writeValueAsBytes(intent))
        assertEquals("accepted_without_images", refused.status)
        assertTrue(refused.uploads.isEmpty())
        assertNull(refused.logUpload)
        assertNull(events.last().log)
        verify(exactly = 1) { media.createPendingDiagnosticLog(any(), any(), any(), any()) }
        verify {
            mongo.findAndModify(
                match { it.queryObject.get("bytes", Document::class.java)["\$lte"] == DIAGNOSTIC_IMAGE_LIMIT - 100 - log.size },
                any<Update>(),
                any<FindAndModifyOptions>(),
                DiagnosticStorageBudget::class.java,
            )
        }
    }

    @Test
    fun `disabled intake refuses multipart direct signing and completion before touching storage or quota`() {
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        val quotas = mockk<MaayuanDiagnosticQuota>()
        val disabled = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_DIAGNOSTICS_INTAKE" to "false"))
        val service = MaayuanDiagnosticService(parser, quotas, media, MaayuanDiagnosticIssueRecorder(mongo), mongo, mockk(), disabled)
        val principal = OpenApiPrincipal("user", "account")
        val error = com.lhs.share.config.feature.FeatureDisabledException::class.java
        assertThrows(error) { service.receive(principal, byteArrayOf(), "") }
        assertThrows(error) { service.intents(principal, byteArrayOf()) }
        assertThrows(error) { service.complete(principal, "event", byteArrayOf()) }
        verify(exactly = 0) { quotas.packet(any(), any(), any()) }
    }

    @Test
    fun `event deadline stops late completion and reads even if a stored log deadline is longer`() {
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        val event = logEvent().copy(createdAt = now.minus(DIAGNOSTIC_RAW_RETENTION))
        every { mongo.findById(event.id, MaayuanDiagnosticEvent::class.java) } returns event
        val principal = OpenApiPrincipal("user", "account")
        val error = assertThrows(ResponseStatusException::class.java) {
            ingestion(mongo, media).complete(principal, event.id, "{}".toByteArray())
        }
        assertEquals(404, error.statusCode.value())
        val image = asset("image").copy(mime = "image/jpeg", diagnosticEventId = event.id)
        every { mongo.findById(event.id, MaayuanDiagnosticEvent::class.java) } returns
            event.copy(images = listOf(MaayuanDiagnosticImage("image", "name_area")))
        every { mongo.findById("image", MediaAsset::class.java) } returns image
        val center = MaayuanDiagnosticCenterService(mongo, mockk(), mockk(), media, mapper)
        assertThrows(com.lhs.share.controller.response.ApiResultException::class.java) { center.mediaResponse(event.id, "image") }
        verify(exactly = 0) { media.loadAuthorizedAsset(any()) }
    }

    @Test
    fun `log only completion checks size without downloading and releases invalid or missing reservations once`() {
        val good = gzip("运行完成\n".toByteArray())
        val cases = listOf(
            "ready" to good.size.toLong(),
            "invalid" to good.size.toLong() + 1,
            "missing" to null,
        )
        for ((expected, size) in cases) {
            val mongo = mockk<MongoTemplate>(relaxed = true)
            val media = mockk<MediaStorageService>(relaxed = true)
            val cos = media.cosStorage
            var event = logEvent()
            var stored = logAsset(event.id, good)
            event = event.copy(log = event.log!!.copy(size = stored.size))
            val updates = mutableListOf<Update>()
            every { mongo.findById(event.id, MaayuanDiagnosticEvent::class.java) } answers { event }
            every { mongo.findById("manifest", MediaAsset::class.java) } returns asset("manifest").copy(diagnosticEventId = event.id)
            every { mongo.findById("log", MediaAsset::class.java) } answers { stored }
            every { cos.headSize(stored.storagePath) } returns size
            every { mongo.findAndModify(any(), any<Update>(), MediaAsset::class.java) } answers {
                val previous = stored
                stored = stored.copy(status = secondArg<Update>().updateObject.get("\$set", Document::class.java).getString("status"))
                previous
            }
            every { mongo.updateFirst(any(), any<Update>(), MaayuanDiagnosticEvent::class.java) } answers {
                val state = secondArg<Update>().updateObject.get("\$set", Document::class.java).getString("log.status")
                event = event.copy(log = event.log!!.copy(status = state))
                UpdateResult.acknowledged(1, 1, null)
            }
            every { mongo.updateFirst(any(), capture(updates), DiagnosticStorageBudget::class.java) } returns
                UpdateResult.acknowledged(1, 1, null)
            val service = ingestion(mongo, media)
            repeat(2) {
                val result = service.complete(OpenApiPrincipal("user", "account"), event.id, "{}".toByteArray())
                assertTrue(result.images.isEmpty())
                assertEquals(expected, result.log?.status)
            }
            assertEquals(expected, stored.status)
            assertEquals(if (expected == "ready") 0 else 1, updates.size)
            if (updates.isNotEmpty()) assertEquals(-stored.size, updates.single().updateObject.get("\$inc", Document::class.java)["bytes"])
            verify(exactly = 0) { cos.load(any()) }
            verify(exactly = if (expected == "invalid") 1 else 0) { cos.delete(stored.storagePath) }
        }
        assertEquals("A".repeat(DIAGNOSTIC_LOG_TEXT_LIMIT), decodeDiagnosticLog(gzip(ByteArray(DIAGNOSTIC_LOG_TEXT_LIMIT) { 65 })))
    }

    @Test
    fun `other users accounts and mismatched log assets cannot complete the upload`() {
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        val event = logEvent()
        every { mongo.findById(event.id, MaayuanDiagnosticEvent::class.java) } returns event
        val service = ingestion(mongo, media)
        for (principal in listOf(OpenApiPrincipal("other", "account"), OpenApiPrincipal("user", "other"))) {
            val error = assertThrows(ResponseStatusException::class.java) {
                service.complete(principal, event.id, "{}".toByteArray())
            }
            assertEquals(404, error.statusCode.value())
        }
        val log = logAsset(event.id, gzip("test".toByteArray()))
        every { mongo.findById("manifest", MediaAsset::class.java) } returns asset("manifest").copy(diagnosticEventId = event.id)
        every { media.loadAuthorizedAsset(any()) } returns ByteArrayResource(diagnosticManifest(event.id, withImage = false))
        val invalidAssets = listOf(log.copy(ownerUserId = "other"), log.copy(diagnosticEventId = "other"), log.copy(privateStorage = false))
        for (invalid in invalidAssets) {
            every { mongo.findById("log", MediaAsset::class.java) } returns invalid
            val error = assertThrows(ResponseStatusException::class.java) {
                service.complete(OpenApiPrincipal("user", "account"), event.id, "{}".toByteArray())
            }
            assertEquals(404, error.statusCode.value())
        }
        verify(exactly = 0) { media.cosStorage }
    }

    @Test
    fun `admin log endpoint returns UTF8 text and rejects unavailable expired and mismatched logs with HTTP 404`() {
        val bytes = gzip("运行日志\n".toByteArray())
        val log = logAsset("event", bytes).copy(status = "ready")
        var event = logEvent("event").copy(log = MaayuanDiagnosticLog("log", "ready", log.size))
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        val access = mockk<FeedbackAccessService>()
        val helper = mockk<AuthenticationHelper>()
        every { helper.requireUserId() } returns "admin"
        every { access.operatorAreas("admin") } returns setOf(FeedbackArea.MAAYUAN)
        every { mongo.findById(event.id, MaayuanDiagnosticEvent::class.java) } answers { event }
        every { mongo.findById("log", MediaAsset::class.java) } returns log
        every { media.loadAuthorizedAsset(log) } returns ByteArrayResource(bytes)
        val manifest = asset("manifest").copy(diagnosticEventId = event.id)
        every { mongo.findById("manifest", MediaAsset::class.java) } returns manifest
        every { media.loadAuthorizedAsset(manifest) } returns ByteArrayResource(diagnosticManifest(withImage = false))
        val center = MaayuanDiagnosticCenterService(mongo, access, mockk(), media, mapper)
        assertEquals(DiagnosticEventLog("log", "ready", log.size, false), center.event(event.id, includeTrace = true).log)
        assertNull(center.event(event.id).log)
        val mvc = MockMvcBuilders.standaloneSetup(AdminMaayuanDiagnosticController(center, helper))
            .setControllerAdvice(IntegrationExceptionHandler()).build()
        mvc.perform(get("/v1/admin/maayuan-diagnostics/events/event/log")).andExpect(status().isOk)
            .andExpect(content().contentType("text/plain;charset=UTF-8"))
            .andExpect(content().string("运行日志\n"))
            .andExpect(header().string("X-Content-Type-Options", "nosniff"))
        val malformed = listOf(
            gzip(ByteArray(DIAGNOSTIC_LOG_TEXT_LIMIT + 1) { 65 }),
            gzip(byteArrayOf(0xc3.toByte(), 0x28)),
            byteArrayOf(1, 2, 3),
        )
        for (content in malformed) {
            val badLog = log.copy(size = content.size.toLong())
            event = event.copy(log = MaayuanDiagnosticLog("log", "ready", badLog.size))
            every { mongo.findById("log", MediaAsset::class.java) } returns badLog
            every { media.loadAuthorizedAsset(badLog) } returns ByteArrayResource(content)
            mvc.perform(get("/v1/admin/maayuan-diagnostics/events/event/log")).andExpect(status().isNotFound)
        }
        event = event.copy(log = MaayuanDiagnosticLog("log", "ready", log.size))
        val unavailable = listOf(
            null,
            log.copy(status = "pending"),
            log.copy(status = "invalid"),
            log.copy(status = "missing"),
            log.copy(diagnosticExpiresAt = now.minusSeconds(1)),
            log.copy(ownerUserId = "other"),
            log.copy(diagnosticEventId = "other"),
            log.copy(privateStorage = false),
        )
        for (asset in unavailable) {
            every { mongo.findById("log", MediaAsset::class.java) } returns asset
            mvc.perform(get("/v1/admin/maayuan-diagnostics/events/event/log")).andExpect(status().isNotFound)
        }
        every { mongo.findById("log", MediaAsset::class.java) } returns null
        assertTrue(center.event(event.id, includeTrace = true).log!!.expired)
        event = event.copy(log = null)
        mvc.perform(get("/v1/admin/maayuan-diagnostics/events/event/log")).andExpect(status().isNotFound)
        every { access.operatorAreas("admin") } returns emptySet()
        mvc.perform(get("/v1/admin/maayuan-diagnostics/events/event/log")).andExpect(status().isForbidden)
        verify(exactly = 1) { media.loadAuthorizedAsset(log) }
    }

    @Test
    fun `retention releases pending and ready log budgets but never releases invalid or missing twice`() {
        for (state in listOf("pending", "ready", "invalid", "missing")) {
            val mongo = mockk<MongoTemplate>(relaxed = true)
            val media = mockk<MediaStorageService>(relaxed = true)
            val asset = logAsset("event", gzip("test".toByteArray())).copy(status = state, diagnosticExpiresAt = now.minusSeconds(1))
            every { mongo.findById("event", MaayuanDiagnosticEvent::class.java) } returns logEvent("event")
            every { mongo.findById("rpt_diag_event", com.lhs.share.hub.repository.entity.FeedbackTicket::class.java) } returns null
            every { mongo.stream(any(), MediaAsset::class.java) } answers { Stream.of(asset) }
            every { mongo.stream(any(), MaayuanDiagnosticEvent::class.java) } answers { Stream.empty() }
            every { mongo.stream(any(), com.lhs.share.hub.repository.entity.FeedbackTicket::class.java) } answers { Stream.empty() }
            every { mongo.exists(any(), MediaAsset::class.java) } returns true
            every { mongo.findAndRemove(any(), MediaAsset::class.java) } returns asset
            ingestion(mongo, media).cleanupAt(now)
            verify(exactly = 1) { media.deletePrivateFile(asset) }
            verify(exactly = if (state in listOf("pending", "ready")) 1 else 0) {
                mongo.updateFirst(
                    any(),
                    match<Update> { it.updateObject.get("\$inc", Document::class.java)["bytes"] == -asset.size },
                    DiagnosticStorageBudget::class.java,
                )
            }
        }
    }

    @Test
    fun `paused media maintenance skips both scheduled jobs before storage access`() {
        val mongo = mockk<MongoTemplate>()
        val media = mockk<MediaStorageService>()
        every { media.cleanupPaused } returns true
        ingestion(mongo, media).cleanup()
        PanelContributionService(
            mockk(), mockk(), mockk(), mockk(), media, mockk(), mockk(), mockk(), mockk(), mongo,
        ).cleanupContributionUploads()
        verify { mongo wasNot Called }
        verify(exactly = 2) { media.cleanupPaused }
    }

    private fun ingestion(mongo: MongoTemplate, media: MediaStorageService, quotas: MaayuanDiagnosticQuota = mockk(relaxed = true)) =
        MaayuanDiagnosticService(parser, quotas, media, MaayuanDiagnosticIssueRecorder(mongo), mongo, mockk(relaxed = true))

    private fun logEvent(id: String = "00000000-0000-0000-0000-000000000002") = MaayuanDiagnosticEvent(
        id,
        "user",
        "account",
        now,
        FeedbackDiagnosticSummary("operator_info_collection", "failed", emptyList(), emptyList(), "1"),
        "manifest",
        emptyList(),
        emptyList(),
        log = MaayuanDiagnosticLog("log", "pending", 1),
    )

    private fun logAsset(eventId: String, bytes: ByteArray) = asset("log", "pending").copy(
        mime = "application/gzip",
        kind = MediaKind.FILE,
        diagnosticEventId = eventId,
        storageBackend = "cos",
        size = bytes.size.toLong(),
        storagePath = "diagnostics/logs/log.log.gz",
    )

    private fun gzip(bytes: ByteArray): ByteArray = ByteArrayOutputStream().use { output ->
        GZIPOutputStream(output).use { it.write(bytes) }
        output.toByteArray()
    }

    private fun asset(id: String, status: String = "ready") = MediaAsset(
        id = id, ownerUserId = "user", originalName = id, mime = "application/json", size = 1, storagePath = id,
        privateStorage = true, diagnosticExpiresAt = now.plusSeconds(3600), status = status,
    )
}

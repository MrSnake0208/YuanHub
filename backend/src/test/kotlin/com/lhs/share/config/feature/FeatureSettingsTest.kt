package com.lhs.share.config.feature

import com.lhs.share.handler.GlobalExceptionHandler
import com.lhs.share.handler.IntegrationExceptionHandler
import com.lhs.share.hub.controller.request.HubPostCreateRequest
import com.lhs.share.hub.service.HubPostService
import com.lhs.share.openapi.diagnostics.OpenApiMaayuanDiagnosticController
import com.lhs.share.openapi.feedback.OpenApiFeedbackController
import com.lhs.share.openapi.integration.IntegrationTokenService
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.springframework.http.MediaType
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import java.security.MessageDigest
import java.nio.channels.FileChannel
import java.nio.channels.OverlappingFileLockException
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardOpenOption
import java.util.HexFormat

class FeatureSettingsTest {
    private val profile = "YUANHUB_INSTANCE_PROFILE"
    private val preset = "YUANHUB_FEATURE_PRESET"
    private val upload = "YUANHUB_FEATURE_PUBLIC_MEDIA_UPLOAD"
    private val posts = "YUANHUB_FEATURE_SAMPLE_POSTS"

    @Test
    fun `live share protection rejects missing corrupted sealed regressed and mismatched snapshots and drains readers`() {
        val directory = Files.createTempDirectory(Path.of("build"), "share-state-")
        val guard = ShareStateStore(FeatureSettings.resolve(emptyMap()), directory)
        val file = directory.resolve("share-content-epoch")
        val proof = directory.resolve("share-content.sha256")
        val lock = directory.resolve("share-content.lock")
        fun publish(epoch: Int, mode: String = "full", locked: Boolean = false, star: Int = 0) {
            val raw = """{"epoch":$epoch,"operator":0,"star":$star,"locked":$locked,"operator_mode":"full","star_mode":"$mode"}"""
            Files.writeString(file, raw)
            Files.writeString(proof, HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(raw.toByteArray())))
        }
        try {
            assertEquals(null, guard.active())
            Files.createFile(lock)
            publish(0)
            assertEquals(null, guard.active())
            publish(1)
            assertEquals(1L, guard.active()?.epoch)
            Files.writeString(file, "{}")
            assertEquals(null, guard.active())
            publish(2, locked = true, star = 2)
            assertTrue(guard.snapshot()!!.locked)
            assertEquals(null, guard.active())
            publish(2, "disabled", star = 2)
            assertEquals(null, guard.active())
            publish(1)
            assertEquals(null, guard.snapshot())
            publish(3)
            assertEquals(null, guard.snapshot())
            publish(3, star = 2)
            assertEquals(3L, guard.active()?.epoch)
            FileChannel.open(lock, StandardOpenOption.WRITE).use { probe ->
                guard.enter().use {
                    guard.enter().use { assertThrows<OverlappingFileLockException> { probe.tryLock() } }
                    assertThrows<OverlappingFileLockException> { probe.tryLock() }
                }
                checkNotNull(probe.tryLock()).release()
            }
        } finally {
            for (path in listOf(file, proof, lock, directory)) Files.deleteIfExists(path)
        }
    }

    @Test
    fun `uncontrolled default preserves full behavior without publishing private capabilities`() {
        val settings = FeatureSettings.resolve(mapOf("OTHER" to "ignored"))
        assertTrue(Feature.entries.all { settings.isEnabled(it) })
        assertTrue(settings.releaseConfig.items.values.all { it.source == "preset(full)" })
        assertEquals("", settings.releaseConfig.inputFingerprint)
        assertEquals("uncontrolled", settings.releaseConfig.instanceProfile)
        assertEquals(
            mapOf(
                "publicMediaUpload" to true, "externalAnalysis" to true, "crossUserVisibility" to true,
                "thirdPartyConnections" to true, "operatorMatch" to true, "syncDownload" to true, "dataSync" to true, "taskExecution" to true,
                "onlineShare" to ShareMode.FULL, "shareOperatorBox" to true, "shareStarBag" to true,
            ),
            settings.publicConfig.features,
        )
        assertEquals(settings.publicConfig.revision, settings.releaseConfig.publicRevision)
    }

    @Test
    fun `views require a supported mode and posts require cross-user visibility`() {
        val mode = "YUANHUB_FEATURE_ONLINE_SHARE"
        val box = "YUANHUB_FEATURE_SHARE_OPERATOR_BOX"
        val bag = "YUANHUB_FEATURE_SHARE_STAR_BAG"
        val visibility = "YUANHUB_FEATURE_CROSS_USER_VISIBILITY"
        val partial = FeatureSettings.resolve(mapOf(profile to "controlled", preset to "full", mode to "structured", bag to "true"))
        assertEquals(ShareMode.STRUCTURED, partial.shareMode)
        assertTrue(partial.isEnabled(Feature.SHARE_STAR_BAG))
        assertFalse(partial.isEnabled(Feature.SHARE_OPERATOR_BOX))
        val disabled = FeatureSettings.resolve(mapOf(mode to "disabled", box to "true", visibility to "false", posts to "true"))
        for (key in listOf("shareOperatorBox", "shareStarBag", "samplePosts")) {
            assertEquals(FeatureValue(false, "dependency"), disabled.releaseConfig.items[key])
        }
        assertFalse(disabled.isEnabled(Feature.ONLINE_SHARE))
        assertTrue(disabled.isEnabled(Feature.PUBLIC_MEDIA_UPLOAD))
        for (invalid in listOf("true", "Full", " ", "unknown")) {
            assertThrows<IllegalStateException> { FeatureSettings.resolve(mapOf(mode to invalid)) }
        }
    }

    @Test
    fun `controlled full still closes unspecified strict capabilities and accepts explicit overrides`() {
        val settings = FeatureSettings.resolve(mapOf(profile to "controlled", upload to "true", preset to "full"))
        assertEquals("controlled", settings.releaseConfig.instanceProfile)
        assertEquals(FeatureValue(true, "override"), settings.releaseConfig.items["publicMediaUpload"])
        assertEquals(FeatureValue(false, "controlled-default"), settings.releaseConfig.items["samplePosts"])
        assertFalse(settings.isEnabled(Feature.EXTERNAL_ANALYSIS))
        val input = "YUANHUB_FEATURE_PRESET=full\nYUANHUB_FEATURE_PUBLIC_MEDIA_UPLOAD=true\n"
        val hash = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(input.toByteArray()))
        assertEquals("sha256:$hash", settings.releaseConfig.inputFingerprint)
    }

    @Test
    fun `tool switches depend on a granted connection and preserve only legacy upload compatibility`() {
        val controlled = mapOf(profile to "controlled", preset to "full")
        val connection = Feature.THIRD_PARTY_CONNECTIONS.envName
        val uploadSync = Feature.DATA_SYNC.envName
        val switches = listOf(Feature.OPERATOR_MATCH, Feature.SYNC_DOWNLOAD, Feature.DATA_SYNC, Feature.TASK_EXECUTION, Feature.DIAGNOSTICS_INTAKE)
        assertThrows<IllegalStateException> {
            FeatureSettings.resolve(controlled + (Feature.EXTERNAL_ANALYSIS.envName to "true"))
        }
        val implicit = FeatureSettings.resolve(controlled + (connection to "true"))
        assertTrue(implicit.isEnabled(Feature.DATA_SYNC))
        assertFalse(implicit.isExplicitlyEnabled(Feature.DATA_SYNC))
        assertTrue(switches.filterNot { it == Feature.DATA_SYNC }.none(implicit::isEnabled))
        val explicit = FeatureSettings.resolve(controlled + (connection to "true") + (uploadSync to "true"))
        assertTrue(explicit.isExplicitlyEnabled(Feature.DATA_SYNC))
        val disabled = FeatureSettings.resolve(controlled + switches.associate { it.envName to "true" })
        assertTrue(switches.none(disabled::isEnabled))
        assertFalse(disabled.isExplicitlyEnabled(Feature.DATA_SYNC))
        assertTrue(switches.all { disabled.releaseConfig.items[it.key]?.source == "dependency" })
        assertFalse(Feature.DIAGNOSTICS_INTAKE.key in explicit.publicConfig.features)
        assertFalse(FeatureSettings.resolve(mapOf(preset to "core", connection to "true")).isEnabled(Feature.DATA_SYNC))
    }

    @Test
    fun `revisions distinguish input changes from effective and public changes`() {
        val baseline = FeatureSettings.resolve(emptyMap()).releaseConfig
        val redundant = FeatureSettings.resolve(mapOf(posts to "true")).releaseConfig
        val privateOnly = FeatureSettings.resolve(mapOf(posts to "false")).releaseConfig
        val visible = FeatureSettings.resolve(mapOf(upload to "false")).releaseConfig
        assertNotEquals(baseline.inputFingerprint, redundant.inputFingerprint)
        assertEquals(baseline.fullRevision, redundant.fullRevision)
        assertNotEquals(baseline.fullRevision, privateOnly.fullRevision)
        assertEquals(baseline.publicRevision, privateOnly.publicRevision)
        assertNotEquals(baseline.publicRevision, visible.publicRevision)
    }

    @Test
    fun `unknown unsupported malformed and missing required settings fail before startup`() {
        assertThrows<IllegalStateException> { verifyFeatureRegistry(emptyList()) }
        val invalid = listOf(
            profile to "uncontrolled",
            profile to "controlled",
            profile to "",
            preset to "",
            preset to "Full",
            upload to "",
            upload to " true",
            upload to "FALSE",
            upload to "1",
            "YUANHUB_FEATURE_OPERATOR_RESERVE" to "false",
            "YUANHUB_FEATURE_TASK_EXECUTION" to "yes",
        )
        for (pair in invalid) {
            assertThrows<IllegalStateException> { FeatureSettings.resolve(mapOf(pair)) }
        }
    }

    @Test
    fun `disabled errors are uncached and omit private keys`() {
        val settings = FeatureSettings.resolve(mapOf(preset to "core"))
        for (feature in Feature.entries) {
            val failure = assertThrows<FeatureDisabledException> { settings.require(feature) }
            val response = GlobalExceptionHandler().featureDisabled(failure)
            assertEquals(404, response.statusCode.value())
            assertEquals("no-store", response.headers.cacheControl)
            val error = response.body!!.getValue("error")
            assertEquals("feature_disabled", error["code"])
            assertEquals(feature.key.takeIf { feature.isPublic }, error["feature"])
            assertFalse(error.containsKey("source"))
        }
    }

    @Test
    fun `sample post reads and creation stop before repository access`() {
        val settings = FeatureSettings.resolve(mapOf(posts to "false"))
        val service = HubPostService(mockk(), mockk(), settings)
        assertThrows<FeatureDisabledException> { service.list() }
        assertThrows<FeatureDisabledException> { service.listByUser("u1") }
        assertThrows<FeatureDisabledException> { service.getById("id") }
        assertThrows<FeatureDisabledException> { service.create("u1", HubPostCreateRequest("title", "content")) }
    }

    @Test
    fun `integration advice preserves the feature error even for binary downloads`() {
        val tokens = mockk<IntegrationTokenService>()
        every { tokens.validateAuthorization("Bearer fixture", any()) } throws FeatureDisabledException(Feature.EXTERNAL_ANALYSIS)
        val mvc = MockMvcBuilders.standaloneSetup(
            OpenApiFeedbackController(tokens, mockk(), mockk(), mockk(), mockk(), mockk()),
            OpenApiMaayuanDiagnosticController(mockk(), tokens),
        ).setControllerAdvice(IntegrationExceptionHandler(), GlobalExceptionHandler()).build()
        for (request in listOf(
            get("/open-api/feedback/queue"),
            get("/open-api/feedback/id/attachments/media").accept(MediaType.IMAGE_PNG),
            get("/open-api/maayuan-diagnostics/events/id/media/asset").accept(MediaType.APPLICATION_OCTET_STREAM),
        )) {
            mvc.perform(request.header("Authorization", "Bearer fixture"))
                .andExpect(status().isNotFound)
                .andExpect(header().string("Cache-Control", "no-store"))
                .andExpect(jsonPath("$.error.code").value("feature_disabled"))
                .andExpect(jsonPath("$.error.feature").value("externalAnalysis"))
                .andExpect(jsonPath("$.error.source").doesNotExist())
        }
    }
}

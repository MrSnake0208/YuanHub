package com.lhs.share.hub.service.achievement

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.achievement.request.AchievementPatch
import com.lhs.share.hub.controller.achievement.response.AchievementEntry
import com.lhs.share.hub.repository.AchievementRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.AchievementArchive
import com.lhs.share.hub.repository.entity.AchievementRecord
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.openapi.OpenApiAchievementScanCatalogController
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.springframework.mock.web.MockHttpServletRequest
import org.springframework.transaction.PlatformTransactionManager
import org.springframework.transaction.support.TransactionTemplate
import org.springframework.web.context.request.ServletWebRequest
import java.time.Instant
import java.time.LocalDate

class AchievementScanTest {
    private val entry = AchievementEntry("a", "如鸢", "b", "标题", "条件", 1, target = 10)
    private val saved = AchievementRecord(
        "a",
        "abandoned",
        favorite = true,
        note = "保留",
        progress = 8.0,
        updatedAt = Instant.EPOCH,
        revision = 1,
        source = "manual",
    )
    private val patch = AchievementPatch("a", setOf("status", "progress"), "incomplete", progress = 5.0)

    @Test
    fun publicCatalogOnlyExposesScanFieldsAndSupportsConditionalReads() {
        val catalogs = mockk<AchievementCatalogService>()
        every { catalogs.catalog("如鸢") } returns fixtureCatalog("如鸢")
        val mapper = achievementMapper()
        val controller = OpenApiAchievementScanCatalogController(catalogs, mapper)
        val response = controller.catalog("如鸢", ServletWebRequest(MockHttpServletRequest()))
        val document = mapper.readTree(response.body!!)
        assertEquals(setOf("game", "catalog_version", "categories", "entries"), document.fieldNames().asSequence().toSet())
        val row = document["entries"].first()
        assertEquals(setOf("achievement_id", "category_id", "name", "condition", "target"), row.fieldNames().asSequence().toSet())
        val request = MockHttpServletRequest("GET", "/open-api/achievements/scan-catalog")
        request.addHeader("If-None-Match", response.headers.getETag()!!)
        val cached = controller.catalog("如鸢", ServletWebRequest(request))
        assertEquals(304, cached.statusCode.value())
        assertNull(cached.body)
    }

    @Test
    fun onlyCompletionOverridesConfirmedState() {
        for (state in listOf("abandoned", "completed", "incomplete", "pending")) {
            val old = saved.copy(status = state, stateSource = "manual")
            assertNull(scanConflict(old, patch.copy(status = "completed"), entry))
            val different = if (state == "incomplete") "pending" else "incomplete"
            assertEquals(state, scanConflict(old, patch.copy(status = different), entry))
        }
        assertNull(scanConflict(null, patch, entry))
        assertEquals("unknown", scanConflict(saved, patch, null))
        assertEquals("progress_regression", scanConflict(saved.copy(status = "incomplete"), patch, entry))
        assertNull(scanFields(saved, patch.copy(status = "completed"), entry).progress)
    }

    @Test
    fun invalidTargetPrecedesStateConflictAndCompletionKeepsOldProgress() {
        val old = saved.copy(status = "incomplete")
        val invalid = patch.copy(status = "pending", progress = 11.0)
        assertEquals("invalid_progress", scanConflict(old, invalid, entry))
        assertEquals("incomplete", scanConflict(old, invalid.copy(progress = 5.0), entry))
        val completed = invalid.copy(status = "completed")
        assertNull(scanConflict(old, completed, entry))
        assertEquals(setOf("status"), scanFields(old, completed, entry).fields)
    }

    @Test
    fun goldFramesAndAbandonedIncompleteRowsPreserveTheEntireRecord() {
        val repository = mockk<AchievementRepository>()
        val accounts = mockk<SubAccountRepository>()
        val catalogs = mockk<AchievementCatalogService>()
        val catalog = fixtureCatalog("如鸢")
        val first = catalog.entries[0].achievementId
        val second = catalog.entries[1].achievementId
        val date = LocalDate.of(2025, 1, 2)
        val completed = saved.copy(achievementId = first, status = "completed", completedOn = date)
        val other = completed.copy(achievementId = second, progress = null)
        var archive = AchievementArchive("archive", "user", "account", "如鸢", listOf(completed, other), 1)
        every { accounts.findByUserIdAndAccountId("user", "account") } returns
            SubAccount(userId = "user", accountId = "account", name = "test", game = "如鸢")
        every { accounts.fenceRecruitmentWrite("user", "account", "如鸢") } returns true
        every { catalogs.catalog("如鸢") } returns catalog
        every { repository.find("user", "account") } answers { archive }
        every { repository.save(any()) } answers { firstArg<AchievementArchive>().also { archive = it } }
        val service = AchievementService(
            repository,
            accounts,
            catalogs,
            achievementMapper(),
            AchievementImportPreviews(),
            TransactionTemplate(mockk<PlatformTransactionManager>(relaxed = true)),
        )
        val request = AchievementScanRequest.decode(
            achievementMapper().readTree(
                """{"account_id":"account","game":"如鸢","records":[
                {"achievement_id":"$first","status":"pending","progress":10},
                {"achievement_id":"$second","status":"incomplete"}]}""",
            ),
        )
        for (state in listOf("completed", "abandoned", "incomplete", "pending")) {
            val original = completed.copy(status = state, completedOn = if (state == "completed") date else null)
            archive = archive.copy(records = listOf(original, other.copy(status = "abandoned", completedOn = null)))
            val before = archive
            val result = service.syncScan("user", "account", request)
            assertEquals(mapOf(second to "abandoned"), result.conflicts)
            assertEquals(0, result.updated)
            assertEquals(1, result.unchanged)
            assertEquals(before, archive)
            assertEquals(mapOf(second to 1L), result.reviewRevisions)
        }
        archive = archive.copy(records = listOf(completed, other.copy(status = "abandoned", completedOn = null)))
        val review = AchievementScanRequest.decode(
            achievementMapper().readTree(
                """{"account_id":"account","game":"如鸢","records":[
                {"achievement_id":"$first","status":"incomplete","review_status":"completed","review_revision":1},
                {"achievement_id":"$second","status":"incomplete","review_status":"abandoned","review_revision":0}]}""",
            ),
        )
        val receipt = service.syncScan("user", "account", review)
        assertEquals(1, receipt.updated)
        assertEquals(mapOf(second to "review_changed"), receipt.conflicts)
        val changed = archive.records.single { it.achievementId == first }
        assertEquals("incomplete", changed.status)
        assertNull(changed.completedOn)
        assertEquals(saved.progress, changed.progress)
        assertEquals(saved.favorite, changed.favorite)
        assertEquals(saved.note, changed.note)
        assertEquals("abandoned", archive.records.single { it.achievementId == second }.status)
    }

    @Test
    fun rejectPersonalFieldsAndUnsupportedWrites() {
        val mapper = ObjectMapper()
        fun parse(row: String) = AchievementScanRequest.decode(
            mapper.readTree("""{"account_id":"a","game":"如鸢","records":[$row]}"""),
        )
        val ok = """{"achievement_id":"a","status":"completed"}"""
        assertEquals("completed", parse(ok).records.single().status)
        assertThrows<InventoryApiException> { parse("""{"achievement_id":"b","status":"pending","unclaimed":true}""") }
        assertThrows<InventoryApiException> { parse("$ok,$ok") }
        assertThrows<InventoryApiException> { parse(ok.replace("completed", "abandoned")) }
        for (field in listOf("favorite", "note", "completed_on", "progress", "review_revision", "review_status")) {
            assertThrows<InventoryApiException> { parse("""{"achievement_id":"a","status":"completed","$field":null}""") }
        }
    }
}

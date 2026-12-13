package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.SerializationFeature
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeBatch
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeEvent
import com.lhs.share.hub.repository.entity.RecruitmentAgentSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentCatalogPool
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentPoolSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.time.Instant

class RecruitmentSyncPlannerTest {
    private val mapper = jacksonObjectMapper().registerModule(JavaTimeModule())
        .disable(SerializationFeature.WRITE_DATES_AS_TIMESTAMPS).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val planner = RecruitmentSyncPlanner(mapper)
    private val game = "如鸢"
    private val pool = RecruitmentPoolSnapshot("池", game, "catalog")
    private val directory = SyncDirectory(mapOf("catalog" to RecruitmentCatalogPool("catalog", game, "池")), mapOf("a" to 5, "b" to 4))
    private val input = SyncInput(
        SYNC_PROTOCOL, syncId("request"), "a", game, "archive", syncId("replica"), 1, "", RECRUITMENT_EXCHANGE_SCHEMA,
        pairId = syncId("pair"), bindingEpoch = syncId("epoch"), direction = "upload",
    )
    private val gold = RecruitmentExchangeEvent(
        "e", "p", pool, RecruitmentAgentSnapshot("a", "甲"), 25, 1, "unknown",
        source = "manual", createdAt = Instant.EPOCH, updatedAt = Instant.EPOCH,
    )

    private fun doc(vararg rows: RecruitmentExchangeEvent, progress: Long? = 3) = RecruitmentExchangeDocument(
        RECRUITMENT_EXCHANGE_SCHEMA, Instant.EPOCH, null, game, 1, 0, null, listOf(RecruitmentPool("p", pool, progress)),
        emptyList(), rows.toList(), emptyList(),
    )

    private fun bases(doc: RecruitmentExchangeDocument) = SyncFacts(doc, directory).values.map { (k, v) ->
        RecruitmentSyncBase(k.toString(), input.pairId!!, k.type, k.id, k.id, mapper.writeValueAsString(v))
    }

    private fun plan(
        local: RecruitmentExchangeDocument,
        hub: RecruitmentExchangeDocument,
        base: RecruitmentExchangeDocument? = null,
        request: SyncInput = input,
    ) = planner.plan(SyncSnapshot(request, "", local), hub, base?.let(::bases).orEmpty(), directory)

    @Test
    fun `gold progress and order share one option and ten to twenty five plus three nets eighteen`() {
        val before = doc(progress = 10)
        val local = doc(gold)
        val group = plan(local, before, before).groups.single()
        assertEquals(setOf("event", "progress", "order"), group.rows.map { it.type }.toSet())
        assertEquals(18L, group.delta)
        assertEquals("proposed", group.status)
        val selected = input.copy(selectionIds = listOf(group.options.first().optionId))
        assertEquals(28L, plan(local, before, before, selected).after)
        assertEquals("pending", plan(local, before, before, input.copy(direction = "download")).groups.single().status)
        assertThrows(RecruitmentApiException::class.java) { plan(local, before, before, selected.copy(direction = "download")) }
    }

    @Test
    fun `missing is blocked and private tombstone cannot remove anything`() {
        val deleted = gold.copy(deletedAt = Instant.EPOCH, deletedRevision = 1)
        assertTrue(plan(doc(), doc(gold), doc(gold)).groups.single().risks.contains("missing"))
        assertEquals("retained", plan(doc(deleted), doc()).groups.single().status)
        val conflict = plan(doc(deleted), doc(gold.copy(note = "改")), doc(gold)).groups.single()
        assertTrue("delete_conflict" in conflict.risks)
        assertEquals(setOf("use_local", "use_hub", "defer"), conflict.options.map { it.action }.toSet())
        assertEquals(null, conflict.selectedId)
        assertTrue("restore" in plan(doc(gold), doc(deleted), doc(deleted)).groups.single().risks)
    }

    @Test
    fun `independent edits remain independent and alias maps back to local keys`() {
        val other = gold.copy(eventId = "f", sortOrder = 2)
        val before = doc(gold, other)
        val local = doc(gold.copy(note = "本"), other)
        val hub = doc(gold, other.copy(upStatus = "up"))
        assertEquals(setOf("pending", "proposed"), plan(local, hub, before).groups.map { it.status }.toSet())
        val edited = doc(gold.copy(eventId = "local", note = "本"))
        val base = bases(doc(gold)).map { if (it.objectType == "event") it.copy(localKey = "local") else it }
        val row = planner.plan(SyncSnapshot(input, "", edited), doc(gold), base, directory).groups.single().rows.single()
        assertEquals("local", row.localKey)
        assertEquals("local_changed", row.status)
        assertTrue(plan(doc(gold.copy(agentSnapshot = gold.agentSnapshot.copy(name = "新名"))), doc(gold)).groups.isEmpty())
    }

    @Test
    fun `same result with different ids and simultaneous zero tails require explicit decision`() {
        val local = doc(gold, progress = 0)
        val hub = doc(gold.copy(eventId = "another"), progress = 0)
        val group = plan(local, hub).groups.single()
        assertTrue(group.risks.containsAll(listOf("both_gold", "possible_duplicate")))
        assertTrue(group.options.any { it.action == "same" })
        assertTrue(group.options.any { it.action == "keep_both" })
        assertEquals("conflict", group.status)
        assertEquals(group, plan(local, hub).groups.single())
    }

    @Test
    fun `download starts at phone total and keeps unselected local records`() {
        val local = doc(gold, progress = 0)
        val extra = gold.copy(eventId = "new", sortOrder = 2, pullSpan = 20)
        val hub = doc(extra, progress = 0)
        val request = input.copy(direction = "download")
        val preview = plan(local, hub, request = request)
        assertEquals(25L, preview.before)
        assertEquals(25L, preview.after)
        val option = preview.groups.single().options.single { it.action == "use_hub" }
        assertEquals(45L, plan(local, hub, request = request.copy(selectionIds = listOf(option.optionId))).after)
    }

    @Test
    fun `batch total counts once and wrong or duplicate pool is blocked`() {
        val batch = RecruitmentExchangeBatch("b", "p", 30, Instant.EPOCH)
        val local = doc(gold.copy(batchId = "b")).copy(batches = listOf(batch), baseline = 10)
        assertEquals(43L, plan(local, doc()).localTotal)
        val mismatch = doc(gold.copy(poolSnapshot = pool.copy(catalogPoolId = "other")))
        assertEquals("blocked", plan(mismatch, doc()).groups.single().status)
        val duplicate = local.copy(pools = local.pools + RecruitmentPool("second", pool))
        assertTrue(plan(duplicate, doc()).groups.any { "pool_ambiguous" in it.risks })
        assertTrue(plan(local, doc()).groups.any { it.rows.any { row -> row.type == "batch" } })
    }

    @Test
    fun `legacy indices skip old occurrence count and preserve identical rows with distinct ids`() {
        val row = """{"agent_id":"a","name":"甲","rarity":5,"pull_span":25,"up_status":"unknown","uncertain_span":false}"""
        val raw = """{"version":1,"exported_at":"1970-01-01T00:00:00Z","baseline":0,"current_pool_id":null,
            "pools":[{"pool_id":"p","name":"池","catalog_pool_id":"catalog","progress":null,"summary_only_count":0,
            "downloaded_indices":[0],"rows":[$row,$row]}]}"""
        val decoder = RecruitmentSyncSnapshot(mapper)
        fun read(value: String) = decoder.read(
            mapper.valueToTree(input.copy(direction = "normalize", format = "legacy", legacyPayload = value, localDigest = syncDigest(value))),
            false,
        )
        val snapshot = read(raw)
        assertEquals(snapshot, read(raw))
        val hints = snapshot.legacyHints
        assertTrue(hints[0].downloaded)
        assertFalse(hints[1].downloaded)
        assertNotEquals(hints[0].eventId, hints[1].eventId)
        assertEquals(syncId(syncId("archive", "catalog"), "a", "25", "1"), hints[1].historicalId)
        assertTrue(hints.all { syncUuid.matches(it.eventId) })
        assertThrows(RecruitmentApiException::class.java) { read(raw.replace("count\":0", "count\":1")) }
        assertThrows(RecruitmentApiException::class.java) { read(raw.replace("[0]", "[5]")) }
    }
}

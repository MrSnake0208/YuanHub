package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.service.recruitment.SYNC_PROTOCOL
import com.lhs.share.hub.service.recruitment.syncDigest
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get

class RecruitmentSyncMergeMongoTest : RecruitmentSyncWriteFixture() {
    private val phone = mapper.readTree(raw) as ObjectNode
    private val pair by lazy { call("pair", input(phone.toString())) }
    private val pairId get() = pair.path("pair_id").asText()
    private val live get() = phone.path("events")[0] as ObjectNode
    private val pool get() = phone.path("pools")[0] as ObjectNode
    private val timestamp = "2026-03-01T00:00:00Z"
    private var revision = 9L

    private fun request(direction: String = "upload"): ObjectNode {
        val frozen = input(phone.toString()).put("replica_id", pair.path("replica_id").asText()).put("local_revision", revision++)
        return preview(frozen, pair).put("direction", direction)
    }

    private fun select(
        direction: String = "upload",
        choice: String? = null,
        expect: Boolean = true,
    ): JsonNode {
        val request = request(direction)
        val first = call("preview", request)
        val options = request.putArray("selection_ids")
        for (group in first.path("groups")) {
            val action = choice ?: when (group.path("status").asText()) {
                "proposed" -> "apply"
                "conflict" -> if (direction == "upload") "use_local" else "use_hub"
                else -> "defer"
            }
            options.add(group.path("options").single { it.path("action").asText() == action }.path("option_id").asText())
        }
        request.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        val selected = call("preview", request)
        assertEquals(expect, selected.path("can_commit").asBoolean(), selected.toString())
        return selected
    }

    private fun upload(choice: String? = null) = call("commit", confirm(select(choice = choice)))

    private fun reverse(receipt: JsonNode): JsonNode {
        val input = undoInput(receipt)
        val plan = undo("preview", input)
        assertTrue(plan.path("groups").size() > 0)
        input.put("request_id", uuid()).put("preview_id", plan.path("preview_id").asText()).put("plan_hash", plan.path("plan_hash").asText())
        val result = undo("commit", input)
        assertEquals(result, undo("commit", input))
        return result
    }

    private fun markDeleted(node: ObjectNode = live) {
        phone.put("archive_revision", 4)
        node.put("deleted_at", timestamp).put("deleted_revision", 4)
        if (node.has("event_id")) node.put("updated_at", timestamp)
    }

    private fun restore(node: ObjectNode = live) {
        phone.put("archive_revision", 5)
        node.remove("deleted_at")
        node.remove("deleted_revision")
    }

    private fun createBatch(): ObjectNode {
        live.put("batch_id", "batch")
        return phone.withArray("batches").addObject().put("batch_id", "batch").put("pool_id", "mine")
            .put("total_pull_count", 40).put("created_at", "2026-01-01T00:00:00Z")
    }

    private fun row() = store.event("u", "a", "e")!!
    private fun batch() = store.batch("u", "a", "batch")!!
    private fun archive() = store.archive("u", "a")!!
    private fun advance() {
        val old = archive()
        assertTrue(store.saveArchive(old.copy(archiveRevision = old.archiveRevision + 1), true))
    }

    private fun download(): ObjectNode {
        val receipt = call("commit", confirm(select("download")))
        val path = "/open-api/recruitment/sync/requests/" + receipt.path("request_id").asText() + "/document"
        val response = mvc.perform(
            get(path).header("Authorization", "Bearer $bearer").param("pair_id", pairId)
                .param("binding_epoch", pair.path("binding_epoch").asText()).param("result_id", receipt.path("result_id").asText()),
        ).andReturn().response
        assertEquals(200, response.status)
        val json = response.contentAsByteArray.toString(Charsets.UTF_8)
        assertEquals(receipt.path("result_digest").asText(), syncDigest(json))
        val ack = mapper.createObjectNode().put("protocol", SYNC_PROTOCOL).put("outcome", "applied")
            .put("applied_local_revision", revision++)
        for (field in listOf("pair_id", "binding_epoch", "result_id", "request_id", "result_digest")) {
            ack.set<JsonNode>(field, receipt.path(field))
        }
        call("ack", ack)
        val result = mapper.readTree(json) as ObjectNode
        phone.removeAll()
        phone.setAll<ObjectNode>(result)
        return result
    }

    @Test
    fun `editing independent progress and pool order rolls back exact prior values`() {
        phone.withArray("events").add(live.deepCopy().put("event_id", "f").put("sort_order", 2).put("pull_span", 9))
        upload()
        val original = row()
        live.put("note", "新备注").put("up_status", "up").put("sort_order", 2)
        (phone.path("events")[1] as ObjectNode).put("sort_order", 1)
        pool.put("progress", 0)
        val edited = upload()
        val latest = batches().first()
        assertEquals("available", latest.path("status").asText())
        for (action in listOf("edit", "order", "progress")) assertEquals(1, latest.path("actions").path(action).asInt())
        assertEquals("新备注", row().note)
        assertEquals(2L, row().sortOrder)
        assertEquals(0L, archive().pools.single().progress)
        reverse(edited)
        assertEquals(original, row())
        assertEquals(2L, store.event("u", "a", "f")!!.sortOrder)
        assertEquals(3L, archive().pools.single().progress)
        assertEquals(2L, sync.pair(pairId)!!.baseGeneration)
    }

    @Test
    fun `independent calibration is reversible and disabling it prevents selection`() {
        upload()
        pool.put("progress", 9)
        val limited = service(enabled, "edit,delete,restore,batch,order,conflict")
        val principal = enabled.validateAuthorization("Bearer $bearer", OpenApiPermission.RECRUITMENT_SYNC_READ)
        val req = request()
        val first = limited.preview(principal, mapper.writeValueAsBytes(req))
        req.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        req.putArray("selection_ids").add(first.path("groups").single().path("options")[0].path("option_id").asText())
        assertFalse(limited.preview(principal, mapper.writeValueAsBytes(req)).path("can_commit").asBoolean())
        val changed = upload()
        assertEquals(9L, archive().pools.single().progress)
        reverse(changed)
        assertEquals(3L, archive().pools.single().progress)
    }

    @Test
    fun `same tombstone can be restored after unrelated revisions and undo restores that tombstone`() {
        upload()
        markDeleted()
        upload()
        val deleted = row()
        assertNotNull(deleted.deletedAt)
        advance()
        restore()
        val restored = upload()
        assertNull(row().deletedAt)
        assertNull(row().deletedRevision)
        reverse(restored)
        assertEquals(deleted, row())
    }

    @Test
    fun `replacement tombstone and missing row are never treated as approved restore or deletion`() {
        upload()
        markDeleted()
        upload()
        val original = row()
        val changed = checkNotNull(original.deletedAt).plusMillis(1)
        store.saveEvent(original.copy(deletedAt = changed, updatedAt = changed))
        advance()
        restore()
        select(expect = false)
        phone.putArray("events")
        val missing = call("preview", request())
        assertTrue(missing.path("groups").any { it.path("status").asText() == "blocked" })
        assertEquals(changed, row().deletedAt)
    }

    @Test
    fun `batch member deduction and restore use the stored deduction once`() {
        val local = createBatch()
        upload()
        assertEquals(40L, batch().totalPullCount)
        markDeleted()
        local.put("total_pull_count", 15)
        upload()
        assertEquals(15L, batch().totalPullCount)
        assertTrue(row().batchCountDeducted)
        restore()
        local.put("total_pull_count", 40)
        val receipt = upload()
        assertFalse(row().batchCountDeducted)
        assertEquals(40L, batch().totalPullCount)
        reverse(receipt)
        assertEquals(15L, batch().totalPullCount)
        assertTrue(row().batchCountDeducted)
    }

    @Test
    fun `restore rejects changed batch member even when total still balances`() {
        val local = createBatch()
        phone.withArray("events").add(live.deepCopy().put("event_id", "f").put("sort_order", 2).put("pull_span", 8))
        upload()
        markDeleted()
        local.put("total_pull_count", 15)
        upload()
        val other = store.event("u", "a", "f")!!
        store.saveEvent(other.copy(pullSpan = 7))
        advance()
        restore()
        local.put("total_pull_count", 40)
        select(expect = false)
        assertNotNull(row().deletedAt)
        assertEquals(15L, batch().totalPullCount)
        assertEquals(7L, store.event("u", "a", "f")!!.pullSpan)
    }

    @Test
    fun `inconsistent deduction blocks the whole group and batch deletion undoes atomically`() {
        val local = createBatch()
        upload()
        markDeleted()
        local.put("total_pull_count", 14)
        select(expect = false)
        assertNull(row().deletedAt)
        local.put("total_pull_count", 40)
        markDeleted(local)
        val receipt = upload()
        assertNotNull(batch().deletedAt)
        assertEquals(batch().deletedRevision, row().deletedRevision)
        assertFalse(row().batchCountDeducted)
        reverse(receipt)
        assertNull(batch().deletedAt)
        assertNull(row().deletedAt)
        assertEquals(40L, batch().totalPullCount)
    }

    @Test
    fun `download tombstone and restore use local revision and preserve hub version`() {
        upload()
        val old = row()
        val stamp = old.createdAt.plusSeconds(1)
        store.saveEvent(old.copy(deletedAt = stamp, updatedAt = stamp, deletedRevision = 2))
        advance()
        val deleted = download()
        assertEquals(4, deleted.path("events")[0].path("deleted_revision").asInt())
        assertEquals(2L, archive().archiveRevision)
        store.saveEvent(old)
        advance()
        val restored = download()
        assertTrue(restored.path("events")[0].path("deleted_at").isNull)
        assertEquals(3L, archive().archiveRevision)
        assertEquals(3L, sync.pair(pairId)!!.baseGeneration)
    }

    @Test
    fun `download combines batch adjustment order and tail without touching web data`() {
        createBatch()
        phone.withArray("events").add(live.deepCopy().put("event_id", "f").put("sort_order", 2).put("pull_span", 8))
        upload()
        store.saveEvent(row().copy(note = "网页", sortOrder = 2))
        store.saveEvent(store.event("u", "a", "f")!!.copy(sortOrder = 1))
        store.saveBatch(batch().copy(totalPullCount = 50))
        val old = archive()
        store.saveArchive(old.copy(archiveRevision = 2, pools = listOf(old.pools.single().copy(progress = 6))), true)
        val result = download()
        assertEquals(50, result.path("batches")[0].path("total_pull_count").asInt())
        assertEquals(2, live.path("sort_order").asInt())
        assertEquals("网页", live.path("note").asText())
        assertEquals(6, pool.path("progress").asInt())
        assertEquals(2L, archive().archiveRevision)
        assertEquals(2L, sync.pair(pairId)!!.baseGeneration)
    }

    @Test
    fun `whole batch restores exactly the members deleted with it`() {
        val local = createBatch()
        upload()
        markDeleted()
        markDeleted(local)
        upload()
        restore()
        restore(local)
        upload()
        assertNull(batch().deletedAt)
        assertNull(row().deletedAt)
        assertEquals(40L, batch().totalPullCount)
    }

    @Test
    fun `same confirms one to one alias without inserting and next upload edits mapped id`() {
        upload()
        val replica = input(raw.replace("\"event_id\":\"e\"", "\"event_id\":\"other\""))
        val newPair = call("pair", replica)
        val firstRequest = preview(replica, newPair)
        val first = call("preview", firstRequest)
        val same = first.path("groups").single().path("options").single { it.path("action").asText() == "same" }
        firstRequest.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        firstRequest.putArray("selection_ids").add(same.path("option_id").asText())
        val result = call("commit", confirm(call("preview", firstRequest)))
        assertEquals(1L, result.path("hub_revision").asLong())
        assertEquals(1, store.exchangeEvents("u", "a", 10).size)
        val alias = sync.bases(newPair.path("pair_id").asText(), 10).use { it.toList() }.single()
        assertEquals("other", alias.localKey)
        assertEquals("e", alias.objectKey)
        val changed = mapper.readTree(replica.path("document").asText()) as ObjectNode
        (changed.path("events")[0] as ObjectNode).put("note", "别名修改")
        replica.put("local_revision", 10).put("document", changed.toString()).put("local_digest", syncDigest(changed.toString()))
        val next = preview(replica, newPair)
        val plan = call("preview", next)
        next.put("request_id", uuid()).put("preview_id", plan.path("preview_id").asText())
        next.putArray("selection_ids").add(plan.path("groups").single().path("options")[0].path("option_id").asText())
        call("commit", confirm(call("preview", next)))
        assertEquals("别名修改", row().note)
        assertNull(store.event("u", "a", "other"))
    }

    @Test
    fun `both gold explicit target last preserves both and undo preserves the private original`() {
        upload()
        val original = row()
        val other = input(raw.replace("\"event_id\":\"e\"", "\"event_id\":\"other\"").replace("\"progress\":3", "\"progress\":6"))
        val second = call("pair", other)
        val request = preview(other, second)
        val initial = call("preview", request)
        val group = initial.path("groups").single()
        assertEquals("conflict", group.path("status").asText())
        val option = group.path("options").single { it.path("action").asText() == "keep_target_last" }
        request.put("request_id", uuid()).put("preview_id", initial.path("preview_id").asText())
        request.putArray("selection_ids").add(option.path("option_id").asText())
        val plan = call("preview", request)
        assertEquals(listOf("other", "e"), plan.path("groups").single().path("result_order").map { it.asText() })
        assertEquals(3, plan.path("groups").single().path("result_progress").asInt())
        val receipt = call("commit", confirm(plan))
        assertEquals(listOf("other", "e"), store.exchangeEvents("u", "a", 10).map { it.eventId })
        reverse(receipt)
        assertEquals(original, row())
        assertNotNull(store.event("u", "a", "other")!!.deletedAt)
    }

    @Test
    fun `defer keeps original base and delete versus edit needs explicit choice again`() {
        upload()
        store.saveEvent(row().copy(note = "网页修改"))
        advance()
        markDeleted()
        val skipped = select(choice = "defer", expect = false)
        assertTrue(skipped.path("groups").single().path("risks").any { it.asText() == "delete_conflict" })
        assertEquals(1L, sync.pair(pairId)!!.baseGeneration)
        assertNull(row().deletedAt)
        val receipt = upload("use_local")
        assertNotNull(row().deletedAt)
        reverse(receipt)
        assertEquals("网页修改", row().note)
        assertNull(row().deletedAt)
    }

    @Test
    fun `undo then upload requires a fresh explicit restoration`() {
        val added = upload()
        reverse(added)
        val first = call("preview", request())
        assertEquals("conflict", first.path("groups").single().path("status").asText())
        assertNotNull(row().deletedAt)
        upload("use_local")
        assertNull(row().deletedAt)
        assertEquals(1, store.exchangeEvents("u", "a", 10).size)
    }
}

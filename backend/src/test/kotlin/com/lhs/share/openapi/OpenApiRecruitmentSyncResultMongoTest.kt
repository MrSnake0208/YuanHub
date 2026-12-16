package com.lhs.share.openapi

import com.lhs.share.controller.request.openapi.OpenApiTokenScopesUpdateRequest
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.entity.RecruitmentAgentSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentPoolSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.RecruitmentSyncResult
import com.lhs.share.hub.service.recruitment.SYNC_PROTOCOL
import com.lhs.share.hub.service.recruitment.syncDigest
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.query.Query
import org.springframework.http.MediaType
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import java.time.Instant

class OpenApiRecruitmentSyncResultMongoTest : RecruitmentSyncContractFixture() {
    private val pool = RecruitmentPoolSnapshot("池", "如鸢", "c")
    private val archive = RecruitmentArchive(
        "u:a", "u", "a", "如鸢", archiveRevision = 4, baseline = 5,
        pools = listOf(RecruitmentPool("web", pool, 7)), updatedAt = Instant.EPOCH,
    )
    private val event = RecruitmentEvent(
        "row", "u", "a", "web-event", "web", pool, RecruitmentAgentSnapshot("slot", "甲"),
        20, 1, note = "网页", createdAt = Instant.EPOCH,
    )

    private fun seed() {
        mongo.insert(archive)
        mongo.insert(event)
    }

    private fun choose(frozen: ObjectNode, direction: String = "download"): ObjectNode {
        val pair = call("pair", frozen)
        val request = preview(frozen, pair).put("direction", direction)
        val first = call("preview", request)
        assertFalse(first.path("can_commit").asBoolean())
        val group = first.path("groups").single { it.path("catalog_pool_id").asText() == "c" || direction == "normalize" }
        val option = group.path("options").single { it.path("action").asText() in setOf("use_hub", "normalize", "apply") }
        request.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        request.putArray("selection_ids").add(option.path("option_id").asText())
        val selected = call("preview", request)
        assertTrue(selected.path("can_commit").asBoolean(), selected.toString())
        return commit(selected)
    }

    private fun commit(plan: JsonNode) = mapper.createObjectNode().apply {
        put("protocol", SYNC_PROTOCOL)
        put("request_id", uuid())
        for (key in listOf("pair_id", "binding_epoch", "preview_id", "plan_hash", "local_digest", "local_revision")) {
            set<JsonNode>(key, plan.path(key))
        }
        put("expected_base_generation", plan.path("base_generation").asLong())
        put("expected_hub_revision", plan.path("hub_revision").asLong())
    }

    private fun ack(receipt: JsonNode, applied: Boolean = true) = mapper.createObjectNode().apply {
        put("protocol", SYNC_PROTOCOL)
        for (key in listOf("pair_id", "binding_epoch", "request_id", "result_id", "result_digest")) {
            set<JsonNode>(key, receipt.path(key))
        }
        if (applied) put("outcome", "applied").put("applied_local_revision", 10)
        else put("outcome", "stale").putNull("applied_local_revision")
    }

    private fun fetch(receipt: JsonNode, document: Boolean = false, token: String = bearer, expected: Int = 200): String {
        val path = "/open-api/recruitment/sync/requests/" + receipt.path("request_id").asText()
        val request = get(if (document) "$path/document" else path).header("Authorization", "Bearer $token")
            .param("pair_id", receipt.path("pair_id").asText()).param("binding_epoch", receipt.path("binding_epoch").asText())
        if (document) request.param("result_id", receipt.path("result_id").asText())
        val response = mvc.perform(request).andReturn().response
        val json = response.contentAsByteArray.toString(Charsets.UTF_8)
        assertEquals(expected, response.status, json)
        return json
    }

    @Test
    fun `download preserves private rows and unselected baseline and ack advances only frozen common facts once`() {
        val before = fenceAfterIssuance()
        seed()
        val frozen = input(raw.replace("\"source\":\"manual\"", "\"note\":\"本机独有\",\"source\":\"manual\""))
        val request = choose(frozen)
        val receipt = call("commit", request)
        assertEquals("WAITING_LOCAL", receipt.path("status").asText())
        assertEquals(receipt, mapper.readTree(fetch(receipt)).path("data"))
        assertEquals(receipt, call("commit", request))
        val pairId = receipt.path("pair_id").asText()
        assertEquals(receipt.path("request_id").asText(), sync.pair(pairId)!!.pendingRequestId)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncBase::class.java))
        val result = fetch(receipt, true)
        assertEquals(receipt.path("result_digest").asText(), syncDigest(result))
        val doc = mapper.readTree(result)
        assertEquals(mapper.readTree(frozen.path("document").asText()).path("events")[0], doc.path("events")[0])
        assertEquals(2, doc.path("events").size())
        assertEquals("web-event", doc.path("events")[1].path("event_id").asText())
        assertEquals("mine", doc.path("events")[1].path("pool_id").asText())
        assertEquals(7, doc.path("pools")[0].path("progress").asInt())
        assertEquals(0, doc.path("baseline").asInt())
        assertEquals(4, doc.path("archive_revision").asInt())
        assertEquals(archive, mongo.findById("u:a", RecruitmentArchive::class.java))
        assertEquals(event, mongo.findById("row", RecruitmentEvent::class.java))
        assertEquals(before, accounts.findByUserIdAndAccountId("u", "a")!!.recruitmentFence)
        val retryPreview = preview(frozen, receipt).put("direction", "download")
        assertEquals("sync_pending", call("preview", retryPreview, expected = 409).path("code").asText())
        mongo.save(event.copy(note = "后来又改了"))
        mongo.save(archive.copy(archiveRevision = 5))
        val confirm = ack(receipt)
        call("ack", confirm.deepCopy().put("applied_local_revision", 9), expected = 422)
        call("ack", confirm.deepCopy().put("result_digest", "bad"), expected = 409)
        assertEquals(0L, sync.pair(pairId)!!.baseGeneration)
        val done = call("ack", confirm)
        assertEquals("ACKNOWLEDGED", done.path("status").asText())
        assertEquals(done, call("ack", confirm))
        call("ack", ack(receipt, false), expected = 409)
        assertEquals(1L, sync.pair(pairId)!!.baseGeneration)
        assertNull(sync.pair(pairId)!!.pendingRequestId)
        val bases = sync.bases(pairId, 10).use { it.toList() }
        assertEquals(setOf("event", "progress"), bases.map { it.objectType }.toSet())
        val common = mapper.readTree(bases.single { it.objectType == "event" }.commonJson)
        assertEquals("网页", common.path("note").asText())
        assertEquals("ACKNOWLEDGED", mapper.readTree(fetch(receipt)).path("data").path("status").asText())
        fetch(receipt, true, expected = 410)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncResult::class.java))
        val next = retryPreview.put("local_revision", 10).put("document", result).put("local_digest", syncDigest(result))
        assertTrue(call("preview", next).path("groups").any { group ->
            group.path("rows").any { it.path("status").asText() == "hub_changed" && it.path("key").asText() == "web-event" }
        })
    }

    @Test
    fun `choosing a note conflict keeps the unselected progress tombstone and personal pool metadata`() {
        mongo.insert(archive)
        mongo.insert(event.copy(eventId = "e", pullSpan = 25))
        val phone = mapper.readTree(raw) as ObjectNode
        val events = phone.withArray("events")
        val live = events[0] as ObjectNode
        live.put("note", "手机").put("source", "private")
        val dead = live.deepCopy().put("event_id", "deleted").put("sort_order", 2)
            .put("deleted_at", "2026-01-01T00:00:00Z").put("deleted_revision", 2)
        events.add(dead)
        val frozen = input(phone.toString())
        val pair = call("pair", frozen)
        val request = preview(frozen, pair).put("direction", "download")
        val first = call("preview", request)
        val group = first.path("groups").single { it.path("rows").any { row -> row.path("key").asText() == "e" } }
        val option = group.path("options").single { it.path("action").asText() == "use_hub" }
        request.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        request.putArray("selection_ids").add(option.path("option_id").asText())
        val receipt = call("commit", commit(call("preview", request)))
        val result = mapper.readTree(fetch(receipt, true))
        assertEquals(phone.path("pools"), result.path("pools"))
        assertEquals("网页", result.path("events")[0].path("note").asText())
        assertEquals("private", result.path("events")[0].path("source").asText())
        assertEquals(dead, result.path("events")[1])
        call("ack", ack(receipt))
        val common = sync.bases(pair.path("pair_id").asText(), 10).use { it.toList() }
        assertEquals("e", common.single().objectKey)
    }

    @Test
    fun `commit claims one preview survives expiry and rejects changed body and stale ack never advances`() {
        seed()
        val request = choose(input())
        call("commit", request.deepCopy().put("plan_hash", "wrong"), expected = 409)
        val receipt = call("commit", request)
        val reused = call("commit", request.deepCopy().put("request_id", uuid()), expected = 409)
        assertEquals("sync_preview_claimed", reused.path("code").asText())
        val changed = call("commit", request.deepCopy().put("local_revision", 10), expected = 409)
        assertEquals("sync_request_conflict", changed.path("code").asText())
        mongo.remove(Query(), RecruitmentSyncPreview::class.java)
        assertEquals(receipt, call("commit", request))
        val stale = ack(receipt, false)
        val response = call("ack", stale)
        assertEquals("STALE", response.path("status").asText())
        assertEquals(response, call("ack", stale))
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncBase::class.java))
        val pair = sync.pair(receipt.path("pair_id").asText())!!
        assertNull(pair.pendingRequestId)
        assertEquals(0L, pair.baseGeneration)
        assertNull(pair.confirmedRevision)
        assertEquals("STALE", call("commit", request).path("status").asText())
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
    }

    @Test
    fun `receipt and document are connection bound and late ack after epoch change fails`() {
        seed()
        val receipt = call("commit", choose(input()))
        val other = tokens.generatePreset("a", base).token
        fetch(receipt, token = other, expected = 409)
        fetch(receipt, true, other, 409)
        call("ack", ack(receipt), other, 409)
        val wrong = (receipt as ObjectNode).deepCopy().put("result_id", uuid())
        fetch(wrong, true, expected = 404)
        val pair = sync.pair(receipt.path("pair_id").asText())!!
        mongo.save(pair.copy(bindingEpoch = uuid()))
        call("ack", ack(receipt), expected = 409)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncBase::class.java))
    }

    @Test
    fun `expired result releases pair but keeps idempotency key`() {
        seed()
        val request = choose(input())
        val receipt = call("commit", request)
        val pair = sync.pair(receipt.path("pair_id").asText())!!
        val record = sync.receipt(pair, receipt.path("request_id").asText())!!
        mongo.save(record.copy(resultExpiresAt = Instant.EPOCH))
        assertEquals("EXPIRED", mapper.readTree(fetch(receipt)).path("data").path("status").asText())
        fetch(receipt, true, expected = 410)
        call("ack", ack(receipt), expected = 410)
        assertNull(sync.pair(pair.pairId)!!.pendingRequestId)
        assertEquals(0L, sync.pair(pair.pairId)!!.baseGeneration)
        assertEquals("EXPIRED", call("commit", request).path("status").asText())
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
        assertTrue(mongo.indexOps(RecruitmentSyncResult::class.java).indexInfo.any { it.name == "sync_result_expiry" })
    }

    @Test
    fun `new personal pool and order use one stable id and hub drift invalidates confirmation`() {
        seed()
        val empty = mapper.readTree(raw) as ObjectNode
        empty.putArray("pools")
        empty.putArray("events")
        val request = choose(input(empty.toString()))
        mongo.save(archive.copy(archiveRevision = 5))
        call("commit", request, expected = 409)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
        val receipt = call("commit", choose(input(empty.toString())))
        val result = mapper.readTree(fetch(receipt, true))
        val localId = result.path("pools").single().path("pool_id").asText()
        assertNotEquals("web", localId)
        assertEquals(localId, result.path("events").single().path("pool_id").asText())
        assertEquals(7, result.path("pools").single().path("progress").asInt())
        call("ack", ack(receipt))
        assertEquals(3L, mongo.count(Query(), RecruitmentSyncBase::class.java))
    }

    @Test
    fun `legacy conversion applies once without marking web events as shared`() {
        seed()
        val legacy = """{"version":1,"exported_at":"2026-01-01T00:00:00Z","baseline":0,"current_pool_id":"old",
            "pools":[{"pool_id":"old","name":"池","catalog_pool_id":"c","progress":0,"summary_only_count":0,
            "downloaded_indices":[],"rows":[{"agent_id":"slot","name":"甲","rarity":5,"pull_span":null,
            "up_status":"unknown","uncertain_span":false}]}]}"""
        val frozen = input(legacy).put("format", "legacy").put("legacy_payload", legacy)
        frozen.remove("document")
        val receipt = call("commit", choose(frozen, "normalize"))
        val result = fetch(receipt, true)
        assertEquals(result, fetch(receipt, true))
        assertEquals("yuanhub.recruitment.v1", mapper.readTree(result).path("schema").asText())
        assertEquals(0, call("ack", ack(receipt)).path("base_generation").asInt())
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncBase::class.java))
        assertEquals(syncDigest(result), sync.pair(receipt.path("pair_id").asText())!!.confirmedDigest)
        call("preview", preview(frozen, receipt).put("direction", "normalize"), expected = 409)
    }

    @Test
    fun `preset switch grants write only automatically and cannot authorize an unselected plan`() {
        val enabled = tokenService(true)
        val created = enabled.generatePreset("a", base)
        assertTrue("recruitment:sync:write" in created.scopes)
        assertFalse("recruitment:sync:write" in tokens.list("u").single().scopes)
        enabled.validateAuthorization("Bearer " + created.token, OpenApiPermission.RECRUITMENT_SYNC_WRITE)
        assertThrows(ApiResultException::class.java) { enabled.updateScopes("u", created.tokenId, created.version, OpenApiTokenScopesUpdateRequest(base + "recruitment:sync:write")) }
        val frozen = input()
        val pair = call("pair", frozen, created.token)
        val plan = call("preview", preview(frozen, pair), created.token)
        val request = commit(plan)
        assertEquals("sync_upload_disabled", call("commit", request, created.token, 403).path("code").asText())
        val response = controller(enabled).perform(
            post("/open-api/recruitment/sync/commit").header("Authorization", "Bearer " + created.token)
                .contentType(MediaType.APPLICATION_JSON).content(mapper.writeValueAsBytes(request)),
        ).andReturn().response
        assertEquals(403, response.status)
        assertEquals("sync_upload_unsupported", mapper.readTree(response.contentAsByteArray).path("error").path("code").asText())
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
    }
}

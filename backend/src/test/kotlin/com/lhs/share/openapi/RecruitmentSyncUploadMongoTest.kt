package com.lhs.share.openapi

import com.lhs.share.hub.service.account.checkedGameChange
import com.lhs.share.hub.service.account.shareGamePolicy
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.request.openapi.OpenApiTokenScopesUpdateRequest
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.handler.RecruitmentExceptionHandler
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentPoolSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.RecruitmentSyncResult
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.recruitment.SYNC_PROTOCOL
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.query.Query
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.web.server.ResponseStatusException
import java.time.Instant

abstract class RecruitmentSyncWriteFixture : RecruitmentSyncContractFixture() {
    protected val enabled = tokenService(true)
    override val mvc = controller(enabled)
    protected val store = RecruitmentRepository(mongo)
    protected val helper = mockk<AuthenticationHelper> { every { requireUserId() } returns "u" }
    private val web = MockMvcBuilders.standaloneSetup(
        RecruitmentSyncUndoController(helper, service(enabled), RecruitmentExceptionHandler()),
    ).setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()
    protected val prior = RecruitmentArchive(
        "u:a", "u", "a", "如鸢", archiveRevision = 6, pools = listOf(
            RecruitmentPool("existing", RecruitmentPoolSnapshot("池", "如鸢", "c"), progress = 10),
        ), updatedAt = Instant.EPOCH,
    )

    protected fun selected(frozen: ObjectNode = input(), direction: String = "upload"): JsonNode {
        val pair = call("pair", frozen)
        val request = preview(frozen, pair).put("direction", direction)
        val first = call("preview", request)
        val group = first.path("groups").first { it.path("catalog_pool_id").asText() == "c" }
        val actions = if (direction == "upload") setOf("apply", "use_local") else setOf("apply", "use_hub")
        val option = group.path("options").single { it.path("action").asText() in actions }
        request.put("request_id", uuid()).put("preview_id", first.path("preview_id").asText())
        request.putArray("selection_ids").add(option.path("option_id").asText())
        return call("preview", request)
    }

    protected fun confirm(plan: JsonNode) = mapper.createObjectNode().apply {
        put("protocol", SYNC_PROTOCOL)
        put("request_id", uuid())
        for (field in listOf("pair_id", "binding_epoch", "preview_id", "plan_hash", "local_revision", "local_digest")) {
            set<JsonNode>(field, plan.path(field))
        }
        put("expected_base_generation", plan.path("base_generation").asLong())
        put("expected_hub_revision", plan.path("hub_revision").asLong())
    }

    protected fun undoInput(receipt: JsonNode) = mapper.createObjectNode().apply {
        put("protocol", SYNC_PROTOCOL)
        put("account_id", "a")
        put("game", "如鸢")
        put("request_id", uuid())
        put("sync_batch_id", receipt.path("sync_batch_id").asText())
        put("expected_hub_revision", receipt.path("hub_revision").asLong())
    }

    protected fun batches(account: String = "a", limit: Int = 20, expected: Int = 200): JsonNode {
        val result = web.perform(
            get("/v1/recruitment/sync/batches").param("account_id", account).param("limit", limit.toString()),
        ).andReturn().response
        val json = mapper.readTree(result.contentAsByteArray)
        assertEquals(expected, result.status, json.toString())
        return json.path("data").path("items")
    }

    protected fun undo(route: String, body: ObjectNode, expected: Int = 200): JsonNode {
        val result = web.perform(
            post("/v1/recruitment/sync/undo/$route").contentType(MediaType.APPLICATION_JSON)
                .content(mapper.writeValueAsBytes(body)),
        ).andReturn().response
        val json = mapper.readTree(result.contentAsByteArray)
        assertEquals(expected, result.status, json.toString())
        return if (expected == 200) json.path("data") else json.path("error")
    }
}

class RecruitmentSyncUploadMongoTest : RecruitmentSyncWriteFixture() {
    // Exercise the B4 rollback path even when the deployment default includes the new actions.
    override val syncActions: String get() = "none"

    @Test
    fun `legacy pairing continues on original binding only and a removed grant stays removed`() {
        val request = confirm(selected())
        val committed = call("commit", request)
        val token = mongo.findAll(OpenApiToken::class.java).single()
        val old = token.copy(
            scope = listOf(10001, 10002, 20004, 20001, 20007, 30004, 30005),
            grantedScopes = null, authorizationVersion = null, grantEvidence = null, presetRevision = null,
        )
        mongo.save(old)
        assertEquals(committed, call("commit", request))
        call("pair", input(), expected = 409)
        val before = enabled.list("u").single()
        assertTrue("recruitment:sync:write" in before.scopes)
        assertFalse("recruitment:sync:write" in tokens.list("u").single().scopes)
        mongo.save(old.copy(presetKind = null))
        call("commit", request, expected = 403)
        mongo.save(old.copy(accountId = "b"))
        call("commit", request, expected = 403)
        mongo.save(old)
        enabled.updateScopes(
            "u", before.tokenId, before.version, OpenApiTokenScopesUpdateRequest(revokeScopes = listOf("recruitment:sync:write")),
        )
        call("commit", request, expected = 403)
        assertFalse("recruitment:sync:write" in enabled.list("u").single().grantedScopes)
    }

    @Test
    fun `history is owner scoped bounded and excludes secrets and reverse audits`() {
        val receipt = call("commit", confirm(selected()))
        val row = batches().single()
        assertEquals(receipt.path("sync_batch_id"), row.path("batch_id"))
        assertEquals("available", row.path("status").asText())
        assertEquals("YuanAssist", row.path("connection_name").asText())
        assertEquals(1, row.path("actions").path("append").asInt())
        assertFalse(row.toString().contains(bearer))
        assertFalse(row.has("connection_id") || row.has("before_json") || row.has("token"))
        assertEquals(0, batches("b").size())
        batches(limit = 51, expected = 422)
        batches(limit = 0, expected = 422)
        val batch = sync.batch("u", "a", row.path("batch_id").asText())!!
        mongo.save(batch.copy(undoExpiresAt = Instant.EPOCH))
        assertEquals("expired", batches().single().path("status").asText())
        mongo.save(batch)
        undo("commit", reverse(receipt))
        assertEquals("undone", batches().single().path("status").asText())
        every { helper.requireUserId() } returns "other"
        batches(expected = 404)
        every { helper.requireUserId() } throws ResponseStatusException(HttpStatus.UNAUTHORIZED)
        batches(expected = 401)
    }

    private fun reverse(receipt: JsonNode): ObjectNode {
        val input = undoInput(receipt)
        val plan = undo("preview", input)
        assertEquals(plan, undo("preview", input))
        assertTrue(plan.path("can_commit").asBoolean())
        assertEquals("delete", plan.path("groups").single().path("risks").single().asText())
        return input.put("request_id", uuid()).put("preview_id", plan.path("preview_id").asText())
            .put("plan_hash", plan.path("plan_hash").asText())
    }

    @Test
    fun `first upload appends two gold events to one managed pool and replays before expiry and revision checks`() {
        val doc = mapper.readTree(raw) as ObjectNode
        val rows = doc.withArray("events")
        val another = (rows[0] as ObjectNode).deepCopy().put("event_id", "f").put("sort_order", 2).put("pull_span", 8)
        rows.add(another)
        val plan = selected(input(doc.toString()))
        assertTrue(plan.path("can_commit").asBoolean())
        val request = confirm(plan)
        val receipt = call("commit", request)
        assertEquals("COMMITTED", receipt.path("status").asText())
        assertTrue(receipt.path("result_id").isNull && receipt.path("result_expires_at").isNull && receipt.path("result_digest").isNull)
        assertFalse(receipt.path("requires_local_apply").asBoolean())
        assertEquals(1, receipt.path("applied_ids").size())
        val archive = store.archive("u", "a")!!
        assertEquals(1L, archive.archiveRevision)
        assertEquals(3L, archive.nextEventOrder)
        val pool = archive.pools.single()
        assertEquals(3L, pool.progress)
        assertNotEquals("mine", pool.poolId)
        assertEquals(plan.path("groups").single().path("hub_pool_id").asText(), pool.poolId)
        val events = store.exchangeEvents("u", "a", 10)
        assertEquals(listOf("e", "f"), events.map { it.eventId })
        assertTrue(events.all { it.poolId == pool.poolId && it.importBatchId == receipt.path("sync_batch_id").asText() })
        val pair = sync.pair(receipt.path("pair_id").asText())!!
        assertEquals(1L, pair.baseGeneration)
        assertNull(pair.pendingRequestId)
        assertEquals(4L, mongo.count(Query(), RecruitmentSyncBase::class.java))
        val audit = sync.batch("u", "a", receipt.path("sync_batch_id").asText())!!
        assertEquals(pair.connectionId, audit.connectionId)
        assertEquals(36L, audit.after)
        assertNotEquals(audit.beforeDigest, audit.afterDigest)
        assertTrue(audit.changes.single().createdPool)
        mongo.remove(Query(), RecruitmentSyncPreview::class.java)
        assertEquals(receipt, call("commit", request))
        assertEquals("sync_request_conflict", call("commit", request.deepCopy().put("local_revision", 12), expected = 409).path("code").asText())
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncBatch::class.java))
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
        val path = "/open-api/recruitment/sync/requests/" + receipt.path("request_id").asText()
        fun getReceipt() = get(path).header("Authorization", "Bearer $bearer")
            .param("pair_id", pair.pairId).param("binding_epoch", pair.bindingEpoch)
        assertEquals(403, controller(tokens).perform(getReceipt()).andReturn().response.status)
        assertEquals(receipt, mapper.readTree(mvc.perform(getReceipt()).andReturn().response.contentAsByteArray).path("data"))
    }

    @Test
    fun `existing pool nets eighteen and undo restores ten without rolling back the pair baseline`() {
        mongo.insert(prior)
        val plan = selected()
        assertEquals(10, plan.path("before").asInt())
        assertEquals(28, plan.path("after").asInt())
        val receipt = call("commit", confirm(plan))
        assertEquals(7, receipt.path("hub_revision").asInt())
        assertEquals("existing", store.event("u", "a", "e")!!.poolId)
        val request = reverse(receipt)
        undo("commit", request.deepCopy().put("plan_hash", "changed"), 409)
        val result = undo("commit", request)
        assertEquals("UNDONE", result.path("status").asText())
        assertEquals(10, result.path("after").asInt())
        assertEquals(8L, store.archive("u", "a")!!.archiveRevision)
        assertEquals(10L, store.archive("u", "a")!!.pools.single().progress)
        assertEquals(8L, store.event("u", "a", "e")!!.deletedRevision)
        assertNotNull(store.event("u", "a", "e")!!.deletedAt)
        assertEquals(1L, sync.pair(receipt.path("pair_id").asText())!!.baseGeneration)
        val original = sync.batch("u", "a", receipt.path("sync_batch_id").asText())!!
        assertEquals(result.path("undo_batch_id").asText(), original.undoBatchId)
        assertEquals(original.syncBatchId, sync.batch("u", "a", original.undoBatchId!!)!!.originalBatchId)
        assertEquals(result, undo("commit", request))
        undo("commit", request.deepCopy().put("request_id", uuid()), 409)
        assertEquals(2L, mongo.count(Query(), RecruitmentSyncBatch::class.java))
    }

    @Test
    fun `second upload on same pair invalidates old undo and only latest batch can be reversed`() {
        val frozen = input()
        val initial = selected(frozen)
        val first = call("commit", confirm(initial))
        val oldUndo = reverse(first)
        val doc = mapper.readTree(raw) as ObjectNode
        val rows = doc.withArray("events")
        rows.add((rows[0] as ObjectNode).deepCopy().put("event_id", "f").put("sort_order", 2).put("pull_span", 9))
        (doc.path("pools")[0] as ObjectNode).put("progress", 2)
        val next = input(doc.toString()).put("replica_id", frozen.path("replica_id").asText()).put("local_revision", 10)
        val request = preview(next, first)
        val plan = call("preview", request)
        val group = plan.path("groups").single()
        val option = group.path("options").single { it.path("action").asText() == "apply" }
        request.put("request_id", uuid()).put("preview_id", plan.path("preview_id").asText())
        request.putArray("selection_ids").add(option.path("option_id").asText())
        val second = call("commit", confirm(call("preview", request)))
        assertEquals(2L, second.path("base_generation").asLong())
        assertEquals(second.path("sync_batch_id"), batches(limit = 1).single().path("batch_id"))
        assertEquals("changed", batches()[1].path("status").asText())
        assertEquals("sync_undo_conflict", undo("commit", oldUndo, 409).path("code").asText())
        undo("commit", reverse(second))
        assertNull(store.event("u", "a", "e")!!.deletedAt)
        assertNotNull(store.event("u", "a", "f")!!.deletedAt)
        assertEquals(3L, store.archive("u", "a")!!.pools.single().progress)
        assertEquals(2L, sync.pair(first.path("pair_id").asText())!!.baseGeneration)
        assertEquals(3L, mongo.count(Query(), RecruitmentSyncBatch::class.java))
    }

    @Test
    fun `upload detects competing webpage edits catalog drift and other connections`() {
        val request = confirm(selected())
        val other = enabled.generatePreset("a", base).token
        call("commit", request, other, 409)
        mongo.insert(prior)
        call("commit", request, expected = 409)
        val next = confirm(selected())
        val definition = sync.catalog("如鸢", setOf("c")).single()
        mongo.save(definition.copy(enabled = false, revision = definition.revision + 1))
        call("commit", next, expected = 409)
        assertEquals(prior, store.archive("u", "a"))
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncReceipt::class.java))
        assertEquals(0L, mongo.count(Query(), RecruitmentEvent::class.java))
    }

    @Test
    fun `standalone progress and existing event edits cannot be committed as additions`() {
        mongo.insert(prior)
        val doc = mapper.readTree(raw) as ObjectNode
        doc.putArray("events")
        val progress = selected(input(doc.toString()))
        assertFalse(progress.path("can_commit").asBoolean())
        assertEquals("sync_upload_unsupported", call("commit", confirm(progress), expected = 403).path("code").asText())
        val receipt = call("commit", confirm(selected()))
        val edit = selected(input(raw.replace("\"pull_span\":25", "\"pull_span\":30")))
        assertFalse(edit.path("can_commit").asBoolean())
        call("commit", confirm(edit), expected = 403)
        assertEquals(receipt.path("hub_revision").asLong(), store.archive("u", "a")!!.archiveRevision)
        assertEquals(25L, store.event("u", "a", "e")!!.pullSpan)
    }

    @Test
    fun `error at end of transaction rolls back events archive audit receipt and baseline together`() {
        val before = fenceAfterIssuance()
        val request = confirm(selected())
        every { publisher.publishChange(any(), any(), any(), any()) } throws IllegalStateException("injected failure")
        call("commit", request, expected = 500)
        assertNull(store.archive("u", "a"))
        assertEquals(0L, sync.pair(request.path("pair_id").asText())!!.baseGeneration)
        assertEquals(before, accounts.findByUserIdAndAccountId("u", "a")!!.recruitmentFence)
        listOf(RecruitmentEvent::class.java, RecruitmentSyncBatch::class.java, RecruitmentSyncReceipt::class.java,
            RecruitmentSyncBase::class.java).forEach { assertEquals(0L, mongo.count(Query(), it)) }
    }

    @Test
    fun `undo requires owner rejects late edits even without revision bump and rejects later versions`() {
        val receipt = call("commit", confirm(selected()))
        val request = reverse(receipt)
        every { helper.requireUserId() } throws ResponseStatusException(HttpStatus.UNAUTHORIZED)
        undo("preview", undoInput(receipt), 401)
        every { helper.requireUserId() } returns "other"
        undo("preview", undoInput(receipt), 404)
        every { helper.requireUserId() } returns "u"
        val row = store.event("u", "a", "e")!!
        store.saveEvent(row.copy(note = "后来修改"))
        assertEquals("sync_undo_conflict", batches().single().path("reason_code").asText())
        assertEquals("sync_undo_conflict", undo("commit", request, 409).path("code").asText())
        val current = store.archive("u", "a")!!
        mongo.save(current.copy(archiveRevision = current.archiveRevision + 1))
        undo("preview", undoInput(receipt), 409)
        assertNull(store.event("u", "a", "e")!!.deletedAt)
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncBatch::class.java))
    }

    private fun lifecycle() = SubAccountService(
        accounts, mockk(relaxed = true), mockk(relaxed = true), mockk(relaxed = true), mockk(relaxed = true),
        mockk(relaxed = true), mockk(relaxed = true), mockk(relaxed = true), mockk(relaxed = true), mockk(relaxed = true),
        enabled, transactions, recruitmentRepository = store, recruitmentSync = sync, sharePolicy = shareGamePolicy(accounts),
    )

    @Test
    fun `account deletion clears all six collections while preserving another account`() {
        call("commit", confirm(selected()))
        val phone = mapper.readTree(raw) as ObjectNode
        phone.putArray("events")
        val download = selected(input(phone.toString()), "download")
        call("commit", confirm(download))
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncResult::class.java))
        val other = enabled.generatePreset("b", base)
        val keep = call("pair", input().put("expected_account_id", "b"), other.token)
        lifecycle().delete("u", "a")
        assertNotNull(sync.pair(keep.path("pair_id").asText()))
        assertEquals(1L, mongo.count(Query(), RecruitmentSyncPair::class.java))
        listOf(RecruitmentSyncBase::class.java, RecruitmentSyncBatch::class.java, RecruitmentSyncPreview::class.java,
            RecruitmentSyncReceipt::class.java, RecruitmentSyncResult::class.java).forEach {
            assertEquals(0L, mongo.count(Query(), it))
        }
    }

    @Test
    fun `changing game for empty account invalidates old pairs and previews`() {
        val pending = selected()
        val blocked = org.junit.jupiter.api.assertThrows<com.lhs.share.hub.service.inventory.InventoryApiException> {
            lifecycle().checkGameChange("u", "a", null, "代号鸢")
        }
        assertEquals("account_connections_active", blocked.code)
        enabled.revokeByAccount("u", "a")
        lifecycle().checkedGameChange("u", "a", "代号鸢")
        assertNull(sync.pair(pending.path("pair_id").asText()))
        assertNull(sync.preview(pending.path("preview_id").asText()))
        call("commit", confirm(pending), expected = 401)
        val fresh = enabled.generatePreset("a", base)
        call("commit", confirm(pending), fresh.token, expected = 409)
    }
}

package com.lhs.share.openapi

import com.lhs.share.controller.request.openapi.OpenApiTokenScopesUpdateRequest
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.SerializationFeature
import com.fasterxml.jackson.databind.node.ObjectNode
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.handler.RecruitmentExceptionHandler
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.RecruitmentCatalogRepository
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.RecruitmentSyncPairRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentBatch
import com.lhs.share.hub.repository.entity.RecruitmentCatalogPool
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentRequestRecord
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.RecruitmentSyncResult
import com.lhs.share.hub.repository.entity.RecruitmentUpAgent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.recruitment.RecruitmentCatalog
import com.lhs.share.hub.service.recruitment.RecruitmentSyncService
import com.lhs.share.hub.service.recruitment.SYNC_PROTOCOL
import com.lhs.share.hub.service.recruitment.SYNC_ACTIONS
import com.lhs.share.hub.service.recruitment.syncDigest
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.core.index.MongoPersistentEntityIndexResolver
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.http.MediaType
import org.springframework.http.converter.ByteArrayHttpMessageConverter
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.util.Base64
import java.util.UUID

@Tag("integration")
abstract class RecruitmentSyncContractFixture {
    private val database = TestMongo.database("recruit_sync")
    private val client = TestMongo.client()
    protected val mongo = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val repositories = MongoRepositoryFactory(mongo)
    protected val accounts = repositories.getRepository(
        SubAccountRepository::class.java, RepositoryFragments.just(SubAccountRepositoryImpl(mongo)),
    )
    protected val mapper = jacksonObjectMapper().registerModule(JavaTimeModule())
        .disable(SerializationFeature.WRITE_DATES_AS_TIMESTAMPS).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    protected fun tokenService(write: Boolean) = OpenApiTokenService(
        repositories.getRepository(OpenApiTokenRepository::class.java), accounts,
        OpenApiTokenCipher(Base64.getEncoder().encodeToString(ByteArray(32))), mockk(relaxUnitFun = true), mockk(),
        mockk(relaxUnitFun = true),
        yuanAssistRecruitmentSyncWrite = write,
        legacy = LegacyRecruitmentAccess(mongo, accounts, mapper),
    )
    protected val tokens = tokenService(false)
    protected val sync = RecruitmentSyncPairRepository(mongo)
    private val operators = mockk<OperatorCatalogRepository> { every { findAllByOperatorIdIn(any()) } returns emptyList() }
    protected val transactions = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    protected val publisher = mockk<AccountEventService>(relaxUnitFun = true)
    protected open val syncActions: String get() = SYNC_ACTIONS
    protected fun service(auth: OpenApiTokenService, actions: String = syncActions) = RecruitmentSyncService(
        accounts, RecruitmentRepository(mongo), sync, operators, mapper,
        transactions, auth, RecruitmentCatalog(mapper, RecruitmentCatalogRepository(mongo), operators), publisher, actions,
    )
    protected fun controller(auth: OpenApiTokenService) = MockMvcBuilders.standaloneSetup(
        OpenApiRecruitmentSyncController(auth, service(auth), RecruitmentExceptionHandler(), BetaExceptionHandler()),
    ).setMessageConverters(ByteArrayHttpMessageConverter(), MappingJackson2HttpMessageConverter(mapper)).build()
    protected open val mvc = controller(tokens)
    protected val base = listOf("inventory:read", "inventory:write", "operator:scan:write")
    protected val bearer by lazy { tokens.generatePreset("a", base).token }
    // 首次发码本身要锁定档案。只比较本次同步操作前后的写栅栏。
    protected fun fenceAfterIssuance(): Long {
        check(bearer.isNotBlank())
        return accounts.findByUserIdAndAccountId("u", "a")!!.recruitmentFence
    }
    protected val raw = """{"schema":"yuanhub.recruitment.v1","game":"如鸢","exported_at":"2026-01-01T00:00:00Z",
        "archive_revision":3,"baseline":0,"current_pool_id":null,"temporary_agents":[],"batches":[],
        "pools":[{"pool_id":"mine","snapshot":{"game":"如鸢","name":"池","catalog_pool_id":"c"},"progress":3}],
        "events":[{"event_id":"e","pool_id":"mine","pool_snapshot":{"game":"如鸢","name":"池","catalog_pool_id":"c"},
        "agent_snapshot":{"agent_id":"slot","name":"甲","rarity":5},"pull_span":25,"sort_order":1,"source":"manual",
        "up_status":"unknown","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}]}"""

    @BeforeEach
    fun setup() {
        listOf(
            RecruitmentSyncPair::class.java, RecruitmentSyncBase::class.java, RecruitmentSyncPreview::class.java,
            RecruitmentSyncReceipt::class.java, RecruitmentSyncResult::class.java,
            RecruitmentSyncBatch::class.java,
            RecruitmentArchive::class.java, RecruitmentEvent::class.java, RecruitmentBatch::class.java,
            RecruitmentRequestRecord::class.java, RecruitmentCatalogPool::class.java, SubAccount::class.java,
        ).forEach { type ->
            mongo.createCollection(type)
            MongoPersistentEntityIndexResolver(mongo.converter.mappingContext).resolveIndexFor(type).forEach {
                mongo.indexOps(type).ensureIndex(it)
            }
        }
        accounts.insert(SubAccount(userId = "u", accountId = "a", name = "大号", game = "如鸢"))
        accounts.insert(SubAccount(userId = "u", accountId = "b", name = "小号", game = "如鸢"))
        mongo.insert(RecruitmentCatalogPool("c", "如鸢", "池", upAgents = listOf(RecruitmentUpAgent("slot", "甲"))))
    }

    @AfterEach
    fun cleanup() {
        try {
            TestMongo.dropDatabase(client, database)
        } finally {
            client.close()
        }
    }

    protected fun uuid() = UUID.randomUUID().toString()
    protected fun input(doc: String = raw) = mapper.createObjectNode()
        .put("protocol", SYNC_PROTOCOL).put("expected_account_id", "a").put("game", "如鸢")
        .put("request_id", uuid()).put("replica_id", uuid()).put("local_archive_id", "local")
        .put("local_revision", 9).put("local_digest", syncDigest(doc)).put("format", "yuanhub.recruitment.v1").put("document", doc)

    protected fun call(route: String, node: JsonNode, token: String = bearer, expected: Int = 200): JsonNode {
        val response = mvc.perform(
            post("/open-api/recruitment/sync/$route").header("Authorization", "Bearer $token")
                .contentType(MediaType.APPLICATION_JSON).content(mapper.writeValueAsBytes(node)),
        ).andReturn().response
        val result = mapper.readTree(response.contentAsByteArray)
        assertEquals(expected, response.status, result.toString())
        return if (expected == 200) result.path("data") else result.path("error")
    }

    protected fun preview(node: ObjectNode, pair: JsonNode) = node.deepCopy().put("request_id", uuid())
        .put("pair_id", pair.path("pair_id").asText()).put("binding_epoch", pair.path("binding_epoch").asText())
        .put("direction", "upload")
}

class OpenApiRecruitmentSyncControllerContractTest : RecruitmentSyncContractFixture() {
    private val scopes = base

    @Test
    fun `preset expands automatically and cannot manually grant sync or bypass B1`() {
        val generic = tokens.generate("u", "a", listOf("recruitment:write"), null)
        call("pair", input(), generic.token, 403)
        assertThrows(ApiResultException::class.java) { tokens.generate("u", "a", scopes + "recruitment:sync:read", "custom") }
        assertThrows(ApiResultException::class.java) { tokens.generate("u", "a", scopes + "recruitment:sync:write", "YuanAssist") }
        assertThrows(ApiResultException::class.java) { tokens.updateScopes("u", generic.tokenId, generic.version, OpenApiTokenScopesUpdateRequest(scopes + "recruitment:sync:read")) }
        assertEquals("recruitment_sync_paused", assertThrows(InventoryApiException::class.java) {
            tokens.validateAuthorization("Bearer $bearer", OpenApiPermission.RECRUITMENT_WRITE)
        }.code)
        assertThrows(InventoryApiException::class.java) {
            tokens.validateAuthorization("Bearer $bearer", OpenApiPermission.RECRUITMENT_SYNC_WRITE)
        }
        val preset = tokens.generatePreset("a", base)
        assertTrue("recruitment:sync:read" in preset.scopes)
        assertFalse("recruitment:sync:write" in preset.scopes)
        call("pair", input(), preset.token)
        assertThrows(ApiResultException::class.java) { tokens.updateScopes("u", preset.tokenId, preset.version, OpenApiTokenScopesUpdateRequest(scopes + "recruitment:sync:read")) }
        tokens.updateScopes("u", preset.tokenId, preset.version, OpenApiTokenScopesUpdateRequest(revokeScopes = base.takeLast(1)))
        call("pair", input(), preset.token, 403)
    }

    @Test
    fun `preview replays deterministically selects only groups and never writes business data`() {
        val before = fenceAfterIssuance()
        val frozen = input()
        val pair = call("pair", frozen)
        assertEquals(pair, call("pair", frozen))
        val request = preview(frozen, pair)
        val plan = call("preview", request)
        assertFalse(plan.path("can_commit").asBoolean(true))
        assertEquals(plan, call("preview", request))
        val repeated = call("preview", request.deepCopy().put("request_id", uuid()))
        assertEquals(plan.path("plan_hash"), repeated.path("plan_hash"))
        val group = plan.path("groups").single()
        assertNotEquals("mine", group.path("hub_pool_id").asText())
        assertEquals(28, group.path("delta").asInt())
        assertEquals(0, plan.path("after").asInt())
        val selection = request.deepCopy().put("request_id", uuid()).put("preview_id", plan.path("preview_id").asText())
        selection.putArray("selection_ids").add(group.path("options")[0].path("option_id").asText())
        val selected = call("preview", selection)
        assertEquals(28, selected.path("after").asInt())
        assertNotEquals(plan.path("plan_hash"), selected.path("plan_hash"))
        call("preview", request.deepCopy().put("direction", "download"), expected = 409)
        val download = call("preview", request.deepCopy().put("request_id", uuid()).put("direction", "download"))
        assertEquals(28, download.path("after").asInt())
        assertFalse(download.hasNonNull("normalized_document"))
        val page = mapper.createObjectNode().put("protocol", SYNC_PROTOCOL).put("pair_id", pair.path("pair_id").asText())
            .put("binding_epoch", pair.path("binding_epoch").asText()).put("preview_id", plan.path("preview_id").asText()).put("page", 0)
        assertEquals(plan, call("preview/page", page))
        val record = sync.preview(plan.path("preview_id").asText())!!
        mongo.save(record.copy(expiresAt = Instant.EPOCH))
        assertEquals("sync_preview_expired", call("preview/page", page, expected = 409).path("code").asText())
        assertTrue(mongo.indexOps(RecruitmentSyncPreview::class.java).indexInfo.any { it.name == "sync_preview_expiry" })
        listOf(RecruitmentArchive::class.java, RecruitmentEvent::class.java, RecruitmentBatch::class.java,
            RecruitmentRequestRecord::class.java, RecruitmentSyncBase::class.java).forEach {
            assertEquals(0L, mongo.count(Query(), it))
        }
        assertEquals(before, accounts.findByUserIdAndAccountId("u", "a")!!.recruitmentFence)
    }

    @Test
    fun `same connection different replicas and cross account or connection cannot share pair`() {
        val a = input()
        val pair = call("pair", a)
        val b = input()
        val second = call("pair", b)
        assertNotEquals(pair.path("pair_id"), second.path("pair_id"))
        call("preview", preview(a, second), expected = 409)
        call("preview", preview(a, pair).put("binding_epoch", uuid()), expected = 409)
        call("preview", preview(a, pair), tokens.generatePreset("a", scopes).token, 409)
        call("preview", preview(a, pair).put("expected_account_id", "b"), tokens.generatePreset("b", scopes).token, 409)
        call("preview", preview(a, pair).put("local_archive_id", "other"), expected = 409)
        call("pair", a.deepCopy().put("expected_account_id", "b"), expected = 409)
    }

    @Test
    fun `normalization replays frozen ids without creating a baseline or business document`() {
        val legacy = """{"version":1,"exported_at":"2026-01-01T00:00:00Z","baseline":0,"current_pool_id":"old",
            "pools":[{"pool_id":"old","name":"池","catalog_pool_id":"c","progress":0,"summary_only_count":0,
            "downloaded_indices":[],"rows":[{"agent_id":"slot","name":"甲","rarity":5,"pull_span":null,
            "up_status":"unknown","uncertain_span":false}]}]}"""
        val frozen = input(legacy).put("format", "legacy").put("legacy_payload", legacy)
        frozen.remove("document")
        val pair = call("pair", frozen)
        val request = preview(frozen, pair).put("direction", "normalize")
        val first = call("preview", request)
        assertEquals(first, call("preview", request))
        val event = first.path("normalized_document").path("events").single()
        assertEquals(first.path("legacy_hints").single().path("event_id"), event.path("event_id"))
        assertTrue(event.path("pull_span").isNull)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncBase::class.java))
        assertEquals(0L, mongo.count(Query(), RecruitmentArchive::class.java))
        call("preview", request.deepCopy().put("direction", "upload"), expected = 422)
    }

    @Test
    fun `preview slots bound storage and original requests still replay at capacity`() {
        val frozen = input()
        val pair = call("pair", frozen)
        val request = preview(frozen, pair)
        val first = call("preview", request)
        repeat(7) { call("preview", preview(frozen, pair)) }
        assertEquals("sync_quota", call("preview", preview(frozen, pair), expected = 429).path("code").asText())
        assertEquals(first, call("preview", request))
        assertEquals(8L, mongo.count(Query(), RecruitmentSyncPreview::class.java))
    }

    @Test
    fun `digest source duplicate event and unknown fields fail closed`() {
        call("pair", input().put("local_digest", "wrong"), expected = 409)
        val doc = mapper.readTree(raw) as ObjectNode
        doc.putObject("source_account").put("account_id", "b")
        call("pair", input(doc.toString()), expected = 409)
        doc.remove("source_account")
        doc.put("unknown", true)
        call("pair", input(doc.toString()), expected = 422)
        doc.remove("unknown")
        doc.withArray("events").add(doc.path("events")[0])
        call("pair", input(doc.toString()), expected = 422)
        assertEquals(0L, mongo.count(Query(), RecruitmentSyncPair::class.java))
    }
}


internal fun OpenApiTokenService.generatePreset(account: String, scopes: List<String>): OpenApiTokenCreatedResponse {
    val preset = OpenApiTokenPreset.YUANASSIST
    val confirmed = (scopes + OpenApiPermission.entries.filter { it.code in preset.additionalCodes }.map { it.key }).distinct()
    return generate("u", account, scopes, "YuanAssist", preset.name, confirmed)
}

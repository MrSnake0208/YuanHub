package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.SerializationFeature
import com.fasterxml.jackson.databind.node.ObjectNode
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.handler.RecruitmentExceptionHandler
import com.lhs.share.hub.controller.recruitment.request.RecruitmentCommandRequest
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.RecruitmentCatalogRepository
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentBatch
import com.lhs.share.hub.repository.entity.RecruitmentCatalogPool
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentRequestRecord
import com.lhs.share.hub.repository.entity.RecruitmentUpAgent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.beta.BetaService
import com.lhs.share.hub.service.recruitment.RecruitmentCatalog
import com.lhs.share.hub.service.recruitment.RecruitmentExchangeService
import com.lhs.share.hub.service.recruitment.RecruitmentMutation
import com.lhs.share.hub.service.recruitment.RecruitmentService
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.core.index.MongoPersistentEntityIndexResolver
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.ResultActions
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate
import java.util.Base64

@Tag("integration")
class OpenApiRecruitmentControllerContractTest {
    private val path = "/open-api/recruitment"
    private val database = TestMongo.database("recruit_api")
    private val client = TestMongo.client()
    private val template = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val repositories = MongoRepositoryFactory(template)
    private val accounts = repositories.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(template)),
    )
    private val beta = mockk<BetaService>(relaxUnitFun = true)
    private val tokens = OpenApiTokenService(
        repositories.getRepository(OpenApiTokenRepository::class.java),
        accounts,
        OpenApiTokenCipher(Base64.getEncoder().encodeToString(ByteArray(32))),
        beta,
        mockk(),
    )
    private val store = RecruitmentRepository(template)
    private val mapper = jacksonObjectMapper().registerModule(JavaTimeModule())
        .disable(SerializationFeature.WRITE_DATES_AS_TIMESTAMPS).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val transactions = TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory))
    private val publisher = mockk<AccountEventService>(relaxed = true)
    private val accountService = SubAccountService(
        accounts, mockk(), mockk(), mockk(), mockk(), mockk(), mockk(), mockk(), mockk(), mockk(), tokens, transactions,
    )
    private val operators = mockk<OperatorCatalogRepository> {
        every { findByOperatorId(any()) } returns null
        every { count() } returns 0
        every { findAllByOrderByOperatorIdAsc() } returns emptyList()
    }
    private val catalog = RecruitmentCatalog(mapper, RecruitmentCatalogRepository(template), operators)
    private val recruitment = RecruitmentService(
        store,
        accountService,
        accounts,
        RecruitmentMutation(store, catalog, mapper),
        publisher,
        mapper,
        transactions,
    )
    private val exchange =
        RecruitmentExchangeService(store, accountService, accounts, recruitment, catalog, publisher, mapper, transactions)
    private val betaErrors = BetaExceptionHandler()
    private val mvc = MockMvcBuilders.standaloneSetup(OpenApiRecruitmentController(tokens, recruitment, exchange, betaErrors, mapper))
        .setControllerAdvice(RecruitmentExceptionHandler(), betaErrors)
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()

    @BeforeEach
    fun setup() {
        listOf(
            SubAccount::class.java,
            RecruitmentArchive::class.java,
            RecruitmentEvent::class.java,
            RecruitmentBatch::class.java,
            RecruitmentRequestRecord::class.java,
            RecruitmentCatalogPool::class.java,
        ).forEach { type ->
            template.createCollection(type)
            MongoPersistentEntityIndexResolver(template.converter.mappingContext).resolveIndexFor(type).forEach {
                template.indexOps(type).ensureIndex(it)
            }
        }
        listOf("a", "b").forEach { accounts.insert(SubAccount(userId = "u", accountId = it, name = it, game = "如鸢")) }
        val upAgent = RecruitmentUpAgent("catalog_p:up:A", "A")
        template.insert(RecruitmentCatalogPool("catalog_p", "如鸢", "招募测试池", upAgents = listOf(upAgent)))
    }

    @AfterEach
    fun cleanup() {
        try {
            TestMongo.dropDatabase(client, database)
        } finally {
            client.close()
        }
    }

    @Test
    fun `missing credential or scope cannot access the archive`() {
        mvc.perform(get("$path/archive")).andExpect(status().isUnauthorized)
            .andExpect(jsonPath("$.error.code").value("unauthorized"))
        val bearer = token("a", "inventory:read")
        mvc.perform(get("$path/archive").header("Authorization", bearer)).andExpect(status().isForbidden)
            .andExpect(jsonPath("$.error.code").value("forbidden"))
    }

    @Test
    fun `read scope cannot execute commands or import an archive`() {
        val reader = token("a", "recruitment:read")
        listOf("/commands", "/import/preview", "/import/commit").forEach {
            write(it, reader, "{}").andExpect(status().isForbidden).andExpect(jsonPath("$.error.code").value("forbidden"))
        }
    }

    @Test
    fun `read uses the bound account and commands cannot write to another sub-account`() {
        val reader = token("a", "recruitment:read")
        val writer = token("a", "recruitment:write")
        createPool("b")
        mvc.perform(get("$path/archive").header("Authorization", reader).param("account_id", "b"))
            .andExpect(status().isOk).andExpect(jsonPath("$.data.account_id").value("a"))
            .andExpect(jsonPath("$.data.archive_revision").value(0))
        mvc.perform(get("$path/archive").header("Authorization", writer)).andExpect(status().isForbidden)

        val poolCreate = """{"expected_revision":0,"request_id":"pool","operation":"pool_create","data":$poolData}"""
        write("/commands", writer, poolCreate).andExpect(status().isOk)
        val event = mapper.createObjectNode()
            .put("account_id", "b").put("expected_revision", 1).put("request_id", "event").put("operation", "event_create")
        event.set<JsonNode>(
            "data",
            mapper.readTree(
                """{"pool_id":"p","mode":"historical","entries":[{"event_id":"E","agent_id":"catalog_p:up:A","pull_span":7}]}""",
            ),
        )
        write("/commands", writer, event.toString()).andExpect(status().isOk)
            .andExpect(jsonPath("$.data.archive_revision").value(2)).andExpect(jsonPath("$.data.event_ids[0]").value("E"))

        mvc.perform(get("$path/events").header("Authorization", reader).param("account_id", "b").param("pool_id", "p"))
            .andExpect(status().isOk).andExpect(jsonPath("$.data.items[0].event_id").value("E"))
        assertEquals(0L, recruitment.archive("u", "b").summary.eventCount)
        assertEquals(1L, recruitment.archive("u", "b").archiveRevision)
    }

    @Test
    fun `import preview and commit both use the bound account`() {
        createPool("a")
        val a = token("a", "recruitment:read", "recruitment:write")
        val b = token("b", "recruitment:write")
        val export = data(
            mvc.perform(get("$path/export").header("Authorization", a).param("account_id", "b"))
                .andExpect(jsonPath("$.data.schema").value("yuanhub.recruitment.v1"))
                .andExpect(jsonPath("$.data.archive_revision").value(1)),
        )
        val request = mapper.createObjectNode().put("account_id", "b")
        request.set<JsonNode>("document", export)
        val wrongPreview = data(write("/import/preview", b, request.toString()))
        write("/import/commit", a, commitBody(request, wrongPreview)).andExpect(status().isConflict)
            .andExpect(jsonPath("$.error.code").value("recruitment_preview_mismatch"))
        val preview = data(
            write("/import/preview", a, request.toString())
                .andExpect(jsonPath("$.data.target_revision").value(1)).andExpect(jsonPath("$.data.can_commit").value(true)),
        )
        write("/import/commit", a, commitBody(request, preview)).andExpect(status().isOk)
            .andExpect(jsonPath("$.data.archive_revision").value(2))
        assertEquals(0L, recruitment.archive("u", "b").archiveRevision)
    }

    @Test
    fun `valid token still requires current Beta access`() {
        val bearer = token("a", "recruitment:read")
        every { beta.requireAccess("u") } throws BetaApiException(HttpStatus.FORBIDDEN, "beta_access_required", "需要内测资格")
        mvc.perform(get("$path/archive").header("Authorization", bearer)).andExpect(status().isForbidden)
            .andExpect(jsonPath("$.error.code").value("beta_access_required"))
    }

    private val poolData = """{"pool_id":"p","catalog_pool_id":"catalog_p","progress":0}"""

    private fun createPool(accountId: String) =
        recruitment.command("u", RecruitmentCommandRequest(accountId, 0, "pool", "pool_create", mapper.readTree(poolData)))

    private fun token(accountId: String, vararg scopes: String): String =
        "Bearer " + tokens.generate("u", accountId, scopes.toList(), null).token

    private fun write(endpoint: String, bearer: String, body: String) = mvc.perform(
        post(path + endpoint).header("Authorization", bearer).param("account_id", "b")
            .contentType(MediaType.APPLICATION_JSON).content(body),
    )

    private fun data(response: ResultActions): JsonNode =
        mapper.readTree(response.andExpect(status().isOk).andReturn().response.contentAsByteArray).path("data")

    private fun commitBody(request: ObjectNode, preview: JsonNode): String = request.deepCopy()
        .put("preview_token", preview.path("preview_token").asText())
        .put("document_hash", preview.path("document_hash").asText())
        .put("expected_revision", preview.path("target_revision").asLong())
        .put("request_id", "import")
        .toString()
}

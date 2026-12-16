package com.lhs.share.openapi

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.node.IntNode
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.handler.InventoryExceptionHandler
import com.lhs.share.hub.controller.star.request.StarInventoryEntryRequest
import com.lhs.share.hub.controller.star.request.StarStatePatchRequest
import com.lhs.share.hub.controller.star.request.StarWorkspaceBagRequest
import com.lhs.share.hub.controller.star.request.StarWorkspaceExperienceRequest
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepositoryImpl
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.StarStateCurrentRepositoryImpl
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.OperatorCurrent
import com.lhs.share.hub.repository.entity.OperatorEntry
import com.lhs.share.hub.repository.entity.StarLoadoutCurrent
import com.lhs.share.hub.repository.entity.StarLoadoutSlots
import com.lhs.share.hub.repository.entity.StarOperatorLoadout
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.beta.BetaApiException
import com.lhs.share.hub.service.beta.BetaService
import com.lhs.share.hub.service.star.StarStateService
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
import java.util.UUID

@Tag("integration")
class OpenApiStarInventoryControllerContractTest {
    private val path = "/open-api/star/inventory"
    private val database = TestMongo.database("star_api")
    private val client = TestMongo.client()
    private val template = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val repositories = MongoRepositoryFactory(template)
    private val accounts = repositories.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(template)),
    )
    private val states = repositories.getRepository(
        StarStateCurrentRepository::class.java,
        RepositoryFragments.just(StarStateCurrentRepositoryImpl(template)),
    )
    private val loadouts = repositories.getRepository(
        StarLoadoutCurrentRepository::class.java,
        RepositoryFragments.just(StarLoadoutCurrentRepositoryImpl(template)),
    )
    private val beta = mockk<BetaService>(relaxUnitFun = true)
    private val tokens = OpenApiTokenService(
        repositories.getRepository(OpenApiTokenRepository::class.java),
        accounts,
        OpenApiTokenCipher(Base64.getEncoder().encodeToString(ByteArray(32))),
        beta,
        mockk(),
        mockk(relaxUnitFun = true),
    )
    private val transactions = TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory))
    private val operators = mockk<OperatorCurrentRepository>()
    private val accountService = SubAccountService(
        accounts, mockk(), mockk(), mockk(), mockk(), operators, mockk(), mockk(), mockk(), mockk(), tokens, transactions,
    )
    private val stars = StarStateService(states, mockk(), mockk(), loadouts, operators, accountService, transactions, mockk())
    private val mapper = jacksonObjectMapper()
        .registerModule(JavaTimeModule())
        .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val betaErrors = BetaExceptionHandler()
    private val mvc = MockMvcBuilders.standaloneSetup(OpenApiStarInventoryController(tokens, stars, betaErrors))
        .setControllerAdvice(InventoryExceptionHandler(), betaErrors)
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()
    private val add = """{"op":"add","kind":"support","name":"天钺","quality":"orange","level":10,"breakthrough_stage":1}"""

    @BeforeEach
    fun setup() {
        template.createCollection(StarStateCurrent::class.java)
        template.createCollection(StarLoadoutCurrent::class.java)
        listOf("a", "b").forEach { accounts.insert(SubAccount(userId = "u", accountId = it, name = it, game = "如鸢")) }
        every { operators.findByUserIdAndAccountIdOrderByUpdatedAtDesc("u", "a") } returns listOf(
            OperatorCurrent(
                userId = "u",
                accountId = "a",
                game = "如鸢",
                entries = mapOf("operator.1" to OperatorEntry(elite = 0, starLevel = 0, level = 1)),
            ),
        )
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
    fun `requires the endpoint scope independently and enforces Beta access`() {
        mvc.perform(get(path)).andExpect(status().isUnauthorized).andExpect(jsonPath("$.error.code").value("unauthorized"))
        postOps(null, body(add)).andExpect(status().isUnauthorized).andExpect(jsonPath("$.error.code").value("unauthorized"))
        val unrelated = token("a", "star:sync:write")
        read(unrelated).andExpect(status().isForbidden).andExpect(jsonPath("$.error.code").value("forbidden"))
        val reader = token("a", "star:inventory:read")
        postOps(reader, body(add)).andExpect(status().isForbidden).andExpect(jsonPath("$.error.code").value("forbidden"))
        read(token("a", "star:inventory:write")).andExpect(status().isForbidden)
        every { beta.requireAccess("u") } throws BetaApiException(HttpStatus.FORBIDDEN, "beta_access_required", "需要内测资格")
        read(reader).andExpect(status().isForbidden).andExpect(jsonPath("$.error.code").value("beta_access_required"))
        every { beta.requireAccess("u") } throws ApiResultException(401, "账号不可用")
        read(reader).andExpect(status().isUnauthorized).andExpect(jsonPath("$.error.code").value("unauthorized"))
    }

    @Test
    fun `both reads and writes stay in the bound sub-account`() {
        seed("a", "a.star")
        seed("b", "b.star")
        for ((own, other) in listOf("a" to "b", "b" to "a")) {
            val untouched = stars.current("u", other)
            val bearer = token(own, "star:inventory:read", "star:inventory:write")
            mvc.perform(get(path).header("Authorization", bearer).param("account_id", other))
                .andExpect(status().isOk)
                .andExpect(jsonPath("$.data.account_id").value(own))
                .andExpect(jsonPath("$.data.inventory[0].instance_id").value("$own.star"))
            postOps(bearer, body(add, revision = 1).replaceFirst("{", """{"account_id":"$other","""))
                .andExpect(status().isUnprocessableEntity)
            postOps(bearer, body("""{"op":"remove","instance_id":"$other.star"}""", revision = 1))
                .andExpect(status().isUnprocessableEntity)
            val write = post("$path/ops").header("Authorization", bearer).param("account_id", other)
                .contentType(MediaType.APPLICATION_JSON).content(body(add, revision = 1))
            mvc.perform(write).andExpect(status().isOk).andExpect(jsonPath("$.data.revision").value(2))
            assertEquals(2L, stars.current("u", own).revision)
            assertEquals(untouched, stars.current("u", other))
        }
    }

    @Test
    fun `adds updates and removes atomically while keeping other stars and resources`() {
        val before = seed("a", "drop", "keep")
        loadouts.insert(
            StarLoadoutCurrent(
                id = "u:a",
                userId = "u",
                accountId = "a",
                loadouts = listOf(StarOperatorLoadout("operator.1", StarLoadoutSlots(main1 = "drop", main2 = "keep"))),
            ),
        )
        val bearer = token("a", "star:inventory:read", "star:inventory:write")
        val added = data(postOps(bearer, body(add, revision = 1)).andExpect(status().isOk))
        val id = added["added_instance_ids"].single().asText()
        assertEquals(id, UUID.fromString(id).toString())
        val addedStar = data(read(bearer).andExpect(status().isOk))["inventory"].first { it["instance_id"].asText() == id }
        assertEquals(1, addedStar["breakthrough_stage"].intValue())

        postOps(
            bearer,
            body(
                """{"op":"update","instance_id":"$id","level":15}""",
                """{"op":"remove","instance_id":"drop"}""",
                revision = 2,
            ),
        ).andExpect(status().isOk)
        val changed = data(read(bearer).andExpect(status().isOk))
        assertEquals(0L, changed["generation"].longValue())
        assertEquals(3L, changed["revision"].longValue())
        val inventory = changed["inventory"].associateBy { it["instance_id"].asText() }
        assertEquals(setOf("keep", id), inventory.keys)
        assertEquals(mapper.valueToTree<JsonNode>(before.inventory.single { it.instanceId == "keep" }), inventory["keep"])
        assertEquals(
            mapper.readTree("""{"instance_id":"$id","kind":"support","name":"天钺","quality":"orange","level":15,"breakthrough_stage":1}"""),
            inventory[id],
        )
        assertEquals(mapper.readTree("""{"keep":60}"""), changed["plan_targets"])
        assertEquals(mapper.valueToTree<JsonNode>(before.experience), changed["experience"])
        assertEquals(mapper.valueToTree<JsonNode>(before.bag), changed["bag"])
        val slots = loadouts.findByUserIdAndAccountId("u", "a")!!.loadouts.single().slots
        assertEquals(StarLoadoutSlots(main2 = "keep"), slots)
    }

    @Test
    fun `editing level and quality clamps or completes the affected plan as in the web editor`() {
        seed("a", "planned", "keep")
        val bearer = token("a", "star:inventory:read", "star:inventory:write")
        val clamp = """{"op":"update","instance_id":"planned","quality":"blue"}"""
        postOps(bearer, body(clamp, revision = 1)).andExpect(status().isOk)
            .andExpect(jsonPath("$.data.plan_targets").doesNotExist())
        read(bearer).andExpect(jsonPath("$.data.plan_targets.planned").value(50))
        val complete = """{"op":"update","instance_id":"planned","level":50,"breakthrough_stage":4}"""
        postOps(bearer, body(complete, revision = 2)).andExpect(status().isOk)
        read(bearer).andExpect(jsonPath("$.data.plan_targets.planned").doesNotExist())
            .andExpect(jsonPath("$.data.plan_targets.keep").value(60))
    }

    @Test
    fun `failed operation rolls back prior operations and stale versions return conflict`() {
        val before = seed("a", "keep")
        val writer = token("a", "star:inventory:write")
        val invalid = """{"op":"update","instance_id":"keep","level":61}"""
        val valid = """{"op":"update","instance_id":"keep","level":20,"name":"天机"}"""
        postOps(writer, body(add, invalid, valid, revision = 1)).andExpect(status().isUnprocessableEntity)
            .andExpect(jsonPath("$.error.code").value("star_state_invalid_snapshot"))
        postOps(writer, body(add)).andExpect(status().isConflict)
            .andExpect(jsonPath("$.error.code").value("star_state_revision_conflict"))
        postOps(writer, body(add, generation = 1, revision = 1)).andExpect(status().isConflict)
            .andExpect(jsonPath("$.error.code").value("star_generation_changed"))
        assertEquals(before, stars.current("u", "a"))
    }

    private fun seed(account: String, vararg ids: String) = stars.patch(
        "u",
        account,
        StarStatePatchRequest(
            0,
            0,
            ids.map { StarInventoryEntryRequest(it, "main", "天府", "orange", 20, IntNode(1)) },
            ids.associateWith { 60 },
            StarWorkspaceExperienceRequest(0, null, 1),
            StarWorkspaceBagRequest(8, 50),
        ),
    ).state

    private fun token(account: String, vararg scopes: String) = "Bearer " + tokens.generate("u", account, scopes.toList(), null).token

    private fun body(vararg ops: String, generation: Long = 0, revision: Long = 0) =
        """{"expected_generation":$generation,"expected_revision":$revision,"ops":[${ops.joinToString(",")}]}"""

    private fun read(bearer: String) = mvc.perform(get(path).header("Authorization", bearer))

    private fun postOps(bearer: String?, body: String): ResultActions {
        val request = post("$path/ops").contentType(MediaType.APPLICATION_JSON).content(body)
        if (bearer != null) request.header("Authorization", bearer)
        return mvc.perform(request)
    }

    private fun data(result: ResultActions) = mapper.readTree(result.andReturn().response.contentAsString)["data"]
}

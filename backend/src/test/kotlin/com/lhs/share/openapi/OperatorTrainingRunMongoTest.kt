package com.lhs.share.openapi

import com.lhs.share.controller.request.openapi.OpenApiTokenScopesUpdateRequest
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.config.security.RestrictedFeatureInterceptor
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.operator.OperatorTrainingRunController
import com.lhs.share.hub.controller.operator.TrainingRunExceptionHandler
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.OperatorReserveWorkspaceRepository
import com.lhs.share.hub.repository.OperatorReserveWorkspaceRepositoryImpl
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.TrainingRunReceiptRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.repository.entity.OperatorReserveWorkspace
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.TrainingRunReceipt
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.consent.ChoiceStatus
import com.lhs.share.hub.service.consent.ConsentService
import com.lhs.share.hub.service.operator.OperatorReserveWorkspaceFixtures
import com.lhs.share.hub.service.operator.OperatorTrainingRunService
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.http.MediaType
import org.springframework.test.web.servlet.request.MockHttpServletRequestBuilder
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.put
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.util.UUID
import java.util.concurrent.Callable
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.Executors

@Tag("integration")
class OperatorTrainingRunMongoTest {
    private val database = TestMongo.database("training_run")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val factory = MongoRepositoryFactory(mongo)
    private val workspaces = factory.getRepository(
        OperatorReserveWorkspaceRepository::class.java,
        RepositoryFragments.just(OperatorReserveWorkspaceRepositoryImpl(mongo)),
    )
    private val accounts = factory.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(mongo)),
    )
    private val receipts = factory.getRepository(TrainingRunReceiptRepository::class.java)
    private val tokens = factory.getRepository(OpenApiTokenRepository::class.java)
    private val transactions = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    private val mapper = jacksonObjectMapper()
    private val authorization = mockk<AdminAuthorizationService> {
        every { hasPermission(any(), AdminPermission.OPERATOR_TRAINING_RUN_USE) } returns true
    }
    private val helper = mockk<AuthenticationHelper> {
        every { obtainUserId() } returns "owner"
        every { requireUserId() } returns "owner"
    }
    private val tokenService = OpenApiTokenService(tokens, accounts, mockk(), mockk(relaxed = true), authorization, mockk(relaxUnitFun = true))
    private val service = OperatorTrainingRunService(
        OperatorReserveWorkspaceFixtures.accounts(accounts, workspaces, transactions),
        workspaces,
        receipts,
        mapper,
        mongo,
        transactions,
        tokenService,
    )
    private val consent = mockk<ConsentService> { every { status("owner") } returns ChoiceStatus(false, false) }
    private val mvc = MockMvcBuilders.standaloneSetup(
        OperatorTrainingRunController(service, helper, consent),
        OpenApiTrainingRunController(tokenService, service),
    ).addInterceptors(RestrictedFeatureInterceptor(authorization, helper))
        .setControllerAdvice(TrainingRunExceptionHandler()).build()

    private val web = "/v1/operator/training-run"
    private val api = "/open-api/operator/training-run"
    private val plan = """{"reserve_plan_id":"p","reserve_revision":1,"entries":[{"group_id":"experience","stage_level":8,"runs":4}]}"""

    @BeforeEach
    fun setup() {
        mongo.createCollection(TrainingRunReceipt::class.java)
        for (account in listOf("a", "b")) {
            accounts.insert(SubAccount(userId = "owner", accountId = account, name = account, game = "如鸢"))
            workspaces.insert(
                OperatorReserveWorkspace(
                    "owner:$account",
                    "owner",
                    account,
                    "如鸢",
                    """{"plans":[{"id":"p","name":"目标"}]}""",
                    1,
                    Instant.now(),
                ),
            )
        }
        for ((secret, account, scope) in listOf(Triple("own", "a", 20006), Triple("other", "b", 20006), Triple("missing", "a", 20005))) {
            tokens.insert(
                OpenApiToken(
                    userId = "owner",
                    accountId = account,
                    token = OpenApiTokenCipher.digest(secret),
                    scope = listOf(scope),
                    remark = null,
                ),
            )
        }
    }

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    private fun call(
        request: MockHttpServletRequestBuilder,
        body: String? = null,
        token: String? = null,
        expected: Int = 200,
    ): com.fasterxml.jackson.databind.JsonNode {
        if (body != null) request.contentType(MediaType.APPLICATION_JSON).content(body)
        if (token != null) request.header("Authorization", "Bearer $token")
        val response = mvc.perform(request).andReturn().response
        val json = mapper.readTree(response.contentAsByteArray)
        assertEquals(expected, response.status, json.toString())
        return if (expected == 200) json.path("data") else json.path("error")
    }

    private fun version(id: String) = tokenService.list("owner").single { it.tokenId == id }.version

    private fun start() = call(put(web).param("account_id", "a"), plan).path("run").path("run_id").asText()

    private fun claim(run: String, id: String) =
        """{"run_id":"$run","execution_id":"$id","instance_id":"phone","group_id":"experience","stage_level":8,"runs":4}"""

    @Test
    fun `only admins can grant and use the training preview while existing ordinary scopes stay usable`() {
        val run = start()
        val execution = UUID.randomUUID().toString()
        val claim = claim(run, execution)
        val result = """{"status":"completed","actual_runs":4}"""
        val training = OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE
        val daily = OpenApiPermission.OPERATOR_DAILY_TASKS_WRITE
        val ordinaryId = checkNotNull(tokens.findByToken(OpenApiTokenCipher.digest("missing"))?.id)
        val previewId = checkNotNull(tokens.findByToken(OpenApiTokenCipher.digest("own"))?.id)

        every { authorization.hasPermission("owner", AdminPermission.OPERATOR_TRAINING_RUN_USE) } returns false
        call(get(web).param("account_id", "a"), expected = 403)
        call(put(web).param("account_id", "a"), plan, expected = 403)
        call(delete(web).param("account_id", "a"), expected = 403)
        call(post("$web/batches/$execution/resolve").param("account_id", "a"), """{"actual_runs":0}""", expected = 403)
        call(get(api), token = "own", expected = 403)
        call(post("$api/batches"), claim, "own", 403)
        call(put("$api/batches/$execution/result"), result, "own", 403)
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                tokenService.generate("owner", "a", listOf(training.key), null)
            }.statusCode,
        )
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                tokenService.updateScopes("owner", ordinaryId, version(ordinaryId), OpenApiTokenScopesUpdateRequest(listOf(training.key)))
            }.statusCode,
        )
        assertEquals(listOf(training.key, daily.key), tokenService.updateScopes("owner", previewId, version(previewId), OpenApiTokenScopesUpdateRequest(listOf(daily.key))).scopes)
        assertEquals("a", tokenService.validateAuthorization("Bearer own", daily).accountId)
        call(get(api), token = "own", expected = 403)

        every { authorization.hasPermission("owner", AdminPermission.OPERATOR_TRAINING_RUN_USE) } returns true
        assertEquals(
            listOf(daily.key, training.key),
            tokenService.updateScopes("owner", ordinaryId, version(ordinaryId), OpenApiTokenScopesUpdateRequest(listOf(training.key))).scopes,
        )
        assertEquals(run, call(get(api), token = "missing").path("run").path("run_id").asText())
        call(post("$api/batches"), claim, "own")
        call(put("$api/batches/$execution/result"), result, "own")
    }

    @Test
    fun `review exposes only the active owned account and settlement information during suspension`() {
        val run = start()
        val id = UUID.randomUUID().toString()
        call(post("$api/batches"), claim(run, id), "own")
        every { consent.status("owner") } returns ChoiceStatus(true, true)
        val options = call(get("$web/review-accounts"))
        assertEquals(listOf("a"), options.map { it.path("id").asText() })
        val view = call(get(web).param("account_id", "a")).path("run")
        assertEquals(false, view.has("entries"))
        assertEquals(false, view.has("plan_name"))
        assertEquals(false, view.path("open_batch").has("instance_id"))
        assertEquals(4, view.path("open_batch").path("runs").asInt())
        every { authorization.hasPermission("owner", AdminPermission.OPERATOR_TRAINING_RUN_USE) } returns false
        call(get("$web/review-accounts"), expected = 403)
    }

    @Test
    fun `token is scoped to its bound account including guessed execution ids`() {
        val run = start()
        val id = UUID.randomUUID().toString()
        val payload = claim(run, id)
        call(get(api), expected = 401)
        call(get(api), token = "missing", expected = 403)
        call(post("$api/batches"), payload, "missing", 403)
        assertEquals(true, call(get(api).param("account_id", "a"), token = "other").get("run").isNull)
        call(post("$api/batches").param("account_id", "a"), payload, "other", 409)
        call(post("$api/batches").param("account_id", "b"), payload, "own")
        val result = """{"status":"completed","actual_runs":4}"""
        val resultPath = "$api/batches/$id/result"
        call(put(resultPath), result, "missing", 403)
        call(put(resultPath).param("account_id", "a"), result, "other", 409)
        assertEquals("completed", call(put(resultPath), result, "own").path("run").path("status").asText())
        every { helper.obtainUserId() } returns "stranger"
        every { helper.requireUserId() } returns "stranger"
        call(get(web).param("account_id", "a"), expected = 404)
    }

    @Test
    fun `racing claims and retries count once and uncertain requires player resolution`() {
        val run = start()
        val barrier = CyclicBarrier(2)
        val pool = Executors.newFixedThreadPool(2)
        val results = try {
            pool.invokeAll(
                (1..2).map {
                    Callable {
                        val id = UUID.randomUUID().toString()
                        barrier.await()
                        val response = mvc.perform(
                            post(
                                "$api/batches",
                            ).header("Authorization", "Bearer own").contentType(MediaType.APPLICATION_JSON).content(claim(run, id)),
                        ).andReturn().response
                        Triple(id, response.status, mapper.readTree(response.contentAsByteArray))
                    }
                },
            ).map { it.get() }
        } finally {
            pool.shutdownNow()
        }
        val (id, _, winner) = results.single { it.second == 200 }
        assertEquals("batch_in_progress", results.single { it.second == 409 }.third.path("error").path("code").asText())
        assertEquals(winner.path("data"), call(post("$api/batches"), claim(run, id), "own"))
        call(post("$api/batches"), claim(run, id).replace("phone", "tablet"), "own", 409)
        val resultPath = "$api/batches/$id/result"
        val uncertain = """{"status":"uncertain","actual_runs":0}"""
        val completed = """{"status":"completed","actual_runs":2}"""
        call(put(resultPath), uncertain, "own")
        call(put(resultPath), uncertain, "own")
        call(put(resultPath), completed, "own", 409)
        call(post("$api/batches"), claim(run, UUID.randomUUID().toString()), "own", 409)
        call(delete(web).param("account_id", "a"), expected = 409)
        call(put(web).param("account_id", "a"), plan, expected = 409)
        call(post("$web/batches/$id/resolve").param("account_id", "a"), """{"actual_runs":2}""")
        call(put(resultPath), completed, "own", 409)
        val resolved = call(get(web).param("account_id", "a")).path("run")
        assertEquals(2, resolved.path("entries")[0].path("completed_runs").asInt())
        assertEquals(true, resolved.get("open_batch").isNull)
        assertEquals("cancelled", resolved.path("status").asText())
        call(put(resultPath), uncertain, "own", 409)
        call(post("$api/batches"), claim(run, id), "own", 409)
        val next = UUID.randomUUID().toString()
        call(post("$api/batches"), claim(run, next), "own", 409)
        val restarted = start()
        call(post("$api/batches"), claim(restarted, next), "own")
        repeat(2) {
            val done = call(put("$api/batches/$next/result"), completed.replace(":2}", ":4}"), "own").path("run")
            assertEquals("completed", done.path("status").asText())
            assertEquals(4, done.path("entries")[0].path("completed_runs").asInt())
        }
        start()
        call(put(resultPath), completed, "own", 409)
    }

    @Test
    fun `minimal dispatch is single use and an already claimed result survives execution shutdown`() {
        fun restricted(execution: Boolean) = OpenApiTokenService(
            tokens, accounts, mockk(), mockk(relaxed = true), authorization, mockk(relaxUnitFun = true),
            FeatureSettings.resolve(mapOf(Feature.SYNC_DOWNLOAD.envName to "false", Feature.TASK_EXECUTION.envName to execution.toString())),
        )
        val allowed = restricted(true)
        val principal = allowed.training("Bearer own")
        val input = mapper.readTree(plan) as com.fasterxml.jackson.databind.node.ObjectNode
        input.put("connection_id", principal.connectionId)
        service.replace("owner", "a", input)
        assertThrows(FeatureDisabledException::class.java) {
            allowed.validateAuthorization("Bearer own", OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE)
        }
        val dispatch = service.dispatch(principal, "request-1")
        assertEquals(setOf("group_id", "stage_level", "ticket"), dispatch.keys)
        val disabled = restricted(false)
        val paused = OperatorTrainingRunService(
            OperatorReserveWorkspaceFixtures.accounts(accounts, workspaces, transactions), workspaces, receipts,
            mapper, mongo, transactions, disabled,
        )
        assertThrows(FeatureDisabledException::class.java) { paused.dispatch(principal, "request-2") }
        val result = mapper.createObjectNode().put("ticket", dispatch["ticket"] as String).put("status", "completed").put("actual_runs", 1)
        repeat(2) { paused.submit(disabled.training("Bearer own"), result) }
        assertEquals(1, service.get("owner", "a")!!.entries.single().completedRuns)
        assertThrows(com.lhs.share.hub.service.operator.OperatorApiException::class.java) { service.dispatch(principal, "request-1") }
    }
}

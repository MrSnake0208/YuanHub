package com.lhs.share.hub.service.consent

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.beta.BetaService
import com.lhs.share.repository.UserRepository
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.EmailCodePurpose
import com.lhs.share.service.EmailService
import com.lhs.share.service.jwt.JwtService
import com.lhs.share.service.jwt.LoginSessions
import com.lhs.share.testinfra.TestMongo
import com.lhs.share.testinfra.TestRedis
import org.junit.jupiter.api.AfterAll
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestInstance
import org.junit.jupiter.api.assertThrows
import org.mockito.Mockito
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.test.context.TestConfiguration
import org.springframework.boot.test.web.server.LocalServerPort
import org.springframework.context.annotation.Bean
import org.springframework.context.annotation.Primary
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.test.context.ActiveProfiles
import org.springframework.test.context.DynamicPropertyRegistry
import org.springframework.test.context.DynamicPropertySource
import org.springframework.test.context.bean.override.mockito.MockitoBean
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import java.time.Instant
import java.util.UUID

@Tag("integration")
@ActiveProfiles("test")
@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@TestInstance(TestInstance.Lifecycle.PER_CLASS)
class ConsentMongoTest {
    companion object {
        private val identity = TestMongo.database("choice_user")
        private val business = TestMongo.database("choice_hub")

        @DynamicPropertySource
        @JvmStatic
        fun resources(registry: DynamicPropertyRegistry) {
            registry.add("spring.data.mongodb.uri") { TestMongo.uri(identity) }
            registry.add("share.mongo.hub-uri") { TestMongo.uri(business) }
            registry.add("spring.data.redis.host") { TestRedis.host }
            registry.add("spring.data.redis.port") { TestRedis.port }
            registry.add("spring.data.redis.url") { TestRedis.uri }
        }
    }

    @TestConfiguration
    class Fixture {
        @Bean
        @Primary
        fun approved() = DocumentCatalog.parse(documents())
    }

    @Autowired lateinit var mapper: ObjectMapper
    @Autowired lateinit var service: ConsentService
    @Autowired lateinit var sessions: LoginSessions
    @Autowired lateinit var jwt: JwtService
    @Autowired lateinit var properties: ShareProperties
    @Autowired lateinit var users: UserRepository
    @Autowired @Qualifier("hubMongoTemplate") lateinit var hub: MongoTemplate
    @MockitoBean lateinit var mail: EmailService
    @MockitoBean lateinit var beta: BetaService
    @LocalServerPort private var port: Int = 0
    private val http = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.NEVER).build()

    @AfterAll
    fun cleanup() {
        TestMongo.client().use {
            TestMongo.dropDatabase(it, identity)
            TestMongo.dropDatabase(it, business)
        }
    }

    private fun id() = UUID.randomUUID().toString()
    private fun token(user: String): String {
        users.insert(MaaUser(user, user, "$user@example.invalid", "unused", 1, Instant.EPOCH))
        val session = sessions.start(user, Instant.now())
        return jwt.issueAuthToken(user, session.jwtId, emptyList(), session.issuedAt).value
    }

    private fun call(
        path: String,
        token: String? = null,
        body: Any? = null,
        version: String? = null,
        expected: Int = 200,
    ): JsonNode {
        val request = HttpRequest.newBuilder(URI("http://127.0.0.1:$port$path")).timeout(Duration.ofSeconds(10))
        if (body != null) request.header("Content-Type", "application/json").POST(HttpRequest.BodyPublishers.ofByteArray(mapper.writeValueAsBytes(body)))
        if (token != null) request.header("Authorization", "Bearer $token")
        if (version != null) request.header("If-Match", version)
        val result = http.send(request.build(), HttpResponse.BodyHandlers.ofString())
        val tree = mapper.readTree(result.body())
        val status = if (result.statusCode() >= 400) result.statusCode() else tree.path("status_code").asInt()
        assertEquals(expected, status, "$path ${tree.path("error").path("code").asText()}")
        if (path.contains("choices") || path.contains("/notice/") || path.contains("/registration/") || path.contains("documents")) {
            assertTrue(result.headers().allValues("cache-control").any { it.contains("no-store") })
        }
        return if (expected == 200) tree.path("data") else tree.path("error")
    }

    @Test
    fun `document pages stay anonymous and never interpret the text as markup`() {
        val docs = call("/v1/public/documents", "invalid")
        assertEquals("fixed", docs["terms"]["id"].asText())
        assertTrue(docs["enforcement_active"].asBoolean())
        assertEquals("privacy", call("/v1/public/documents/P/versions/privacy")["version"]["id"].asText())
        call("/v1/public/documents/P/versions/private", expected = 404)
        call("/user/choices", expected = 401)
        val request = HttpRequest.newBuilder(URI("http://127.0.0.1:$port/documents/P")).GET().build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofString())
        assertEquals(200, response.statusCode())
        assertTrue(response.body().contains("&lt;script&gt;"))
        assertFalse(response.body().contains("<script"))
        assertTrue(response.headers().firstValue("Content-Security-Policy").orElse("").contains("default-src 'none'"))
    }

    private fun consent(token: String, upcoming: Boolean = false): Map<String, Any> {
        val notice = call("/user/notice/start", token, mapOf("upcoming" to upcoming))
        val displayed = call("/user/notice/display", token, notice)
        return mapOf("request_id" to id(), "action" to if (upcoming) "accept_upcoming" else "confirm",
            "notice" to displayed, "accept_terms" to true) + if (upcoming) emptyMap() else mapOf("adult" to true)
    }

    @Test
    fun `migration preserves old sessions and grants without recording a choice while explicit withdrawal still wins`() {
        val user = id()
        val session = token(user)
        val other = token(id())
        val code = id()
        hub.insert(SubAccount(userId = user, accountId = id(), name = "profile", shareToken = code))
        val link = "/v1/operator/share/view/$code"
        // No migration click, user confirmation, account rewrite or link rotation.
        call(link)
        assertEquals(1, call("/v1/accounts", session).size())
        service.requireTools(user)
        val before = call("/user/choices", session)
        assertTrue(before["continuing"].asBoolean())
        assertFalse(before["accepted"].asBoolean())
        assertFalse(before["adult"].asBoolean())
        assertFalse(before["restricted"].asBoolean())
        assertEquals(0, before["revision"].asInt())
        assertTrue(before["review"].isEmpty)
        assertEquals(null, service.mongo.findById(service.owner(user), AccountChoice::class.java))
        assertEquals(0L, service.mongo.getCollection("yuanhub_choice_events").countDocuments(org.bson.Document("owner", service.owner(user))))
        val correction = mapOf("action" to "underage", "request_id" to id())
        call("/user/choices/decisions", session, correction, before["version"].asText())
        call(link, expected = 404)
        assertEquals("account_confirmation_required", call("/v1/accounts", session, expected = 409)["code"].asText())
        assertThrows<ConsentException> { service.requireTools(user) }
        val state = call("/user/choices", session)
        val original = state["version"].asText()
        assertTrue(state["restricted"].asBoolean())
        val action = consent(session)
        val decide = "/user/choices/decisions"
        call(decide, other, action, original, 409)
        call(decide, other, action, call("/user/choices", other)["version"].asText(), 422)
        call(decide, session, action - "adult", original, 422)
        call(decide, session, action - "accept_terms", original, 422)
        assertTrue(call("/user/choices", session)["restricted"].asBoolean())
        val confirmed = call(decide, session, action, original)
        assertFalse(confirmed["restricted"].asBoolean())
        assertEquals(confirmed, call(decide, session, action, original))
        call(decide, session, action + ("notice" to mapOf("privacy" to "other", "terms" to "fixed",
            "receipt" to (action["notice"] as JsonNode).get("receipt").asText())), original, 409)
        assertEquals(1, call("/v1/accounts", session).size())
        service.requireTools(user)
        call(link)
        val updated = call(decide, session, consent(session, true), confirmed["version"].asText())
        assertTrue(updated["upcoming_accepted"].asBoolean())
        val withdrawal = mapOf("action" to "withdraw", "request_id" to id())
        call(decide, session, withdrawal + ("adult" to true), updated["version"].asText(), 422)
        call(decide, session, withdrawal, confirmed["version"].asText(), 409)
        assertTrue(call(decide, session, withdrawal, updated["version"].asText())["restricted"].asBoolean())
        call(link, expected = 404)
        call("/v1/accounts", session, expected = 409)
        call("/user/open-api/tokens", session)
        assertThrows<ConsentException> { service.requireTools(user) }
    }

    @Test
    fun `a prior confirmation cannot keep a disabled account connected`() {
        val user = id()
        val session = token(user)
        val initial = call("/user/choices", session)
        call("/user/choices/decisions", session, consent(session), initial["version"].asText())
        service.requireTools(user)
        users.save(checkNotNull(users.findByUserId(user)).apply { status = 0 })
        assertEquals("state_unavailable", assertThrows<ConsentException> { service.requireTools(user) }.code)
    }

    @Test
    fun `showing a changed purpose does not grant anything or create an age or terms acceptance`() {
        val user = id()
        val actor = jwt.verifyAndParseAuthToken(token(user))
        val revised = ConsentService(
            DocumentCatalog.parse(documents(future = "2025-01-01T00:00:00Z")), service.mongo, sessions, properties,
        )
        val before = revised.choices(actor)
        assertEquals(listOf("tools"), before.review)
        val proof = revised.display(actor, revised.start(actor, false))
        val display = ChoiceCommand("notice_displayed", id(), proof)
        assertThrows<ConsentException> { revised.decide(actor, before.version, display.copy(acceptTerms = true)) }
        assertThrows<ConsentException> { revised.decide(actor, before.version, display.copy(adult = true)) }
        val shown = revised.decide(actor, before.version, display)
        assertEquals(shown, revised.decide(actor, before.version, display))
        assertEquals("tools", shown.noticeVersion)
        assertTrue(shown.review.isEmpty() && shown.continuing)
        assertFalse(shown.accepted || shown.adult || shown.restricted)
        assertEquals(null, shown.acceptedVersion)
        val event = checkNotNull(revised.mongo.findById(revised.sign("decision", user, display.requestId), ChoiceEvent::class.java))
        assertEquals("notice_displayed", event.action)
        assertEquals(null, event.terms)
        assertEquals(null, event.declaredAdult)
        revised.requireTools(user)
        val paused = revised.decide(actor, shown.version, ChoiceCommand("underage", id()))
        assertThrows<ConsentException> { revised.decide(actor, paused.version, display.copy(requestId = id())) }
        assertTrue(revised.status(user).restricted)
    }

    @Test
    fun `a changed tool notice only restricts that purpose and a missing consent summary never clears an explicit stop`() {
        val user = id()
        val session = token(user)
        val revised = ConsentService(
            DocumentCatalog.parse(documents(future = "2025-01-01T00:00:00Z")), service.mongo, sessions, properties,
        )
        assertEquals(listOf("tools"), revised.status(user).review)
        revised.requireAccount(user)
        assertTrue(revised.mayShare(user))
        assertEquals("purpose_review_required", assertThrows<ConsentException> { revised.requireTools(user) }.code)
        val original = call("/user/choices", session)
        call("/user/choices/decisions", session, mapOf("action" to "withdraw", "request_id" to id()), original["version"].asText())
        service.mongo.remove(checkNotNull(service.mongo.findById(service.owner(user), AccountChoice::class.java)))
        assertEquals("state_unavailable", assertThrows<ConsentException> { service.requireTools(user) }.code)
    }

    @Test
    fun `registration requires a bound notice and an adult declaration before email and acceptance before creation`() {
        val address = id() + "@example.invalid"
        val name = "name" + id().take(8)
        val send = "/user/sendRegistrationToken"
        val form = mapOf("email" to address, "password" to "fixture-password", "user_name" to name, "registration_token" to "ABC123")
        call(send, body = mapOf("email" to address), expected = 422)
        call("/user/register", body = form, expected = 422)
        val start = call("/user/registration/start", body = emptyMap<String, String>())
        val flow = start["flow"].asText()
        val receipt = call("/user/registration/display", body = mapOf("flow" to flow, "notice" to start["notice"]))
        val request = mapOf("flow" to flow, "notice" to receipt, "request_id" to id(), "generation" to 0, "adult" to true)
        fun delivery(input: Map<String, Any>, status: Int) = call(send, body = mapOf("email" to address, "confirmation" to input), expected = status)
        delivery(request + ("adult" to false), 422)
        delivery(request, 200)
        delivery(request, 200)
        val key = service.sign("flow", flow) + ":1"
        Mockito.verify(mail, Mockito.timeout(3000).times(1)).sendVCode(address, EmailCodePurpose.REGISTER, key)
        val create = request + mapOf("request_id" to id(), "generation" to 1)
        call("/user/register", body = form + ("confirmation" to create), expected = 422)
        val input = form + ("confirmation" to create + ("accept_terms" to true))
        call("/user/register", body = input + ("email" to "else@example.invalid"), expected = 409)
        Mockito.doThrow(ApiResultException(401, "invalid")).`when`(mail).verifyVCode(address, EmailCodePurpose.REGISTER, "WRONG", key)
        call("/user/register", body = input + ("registration_token" to "WRONG"), expected = 401)
        assertEquals(null, users.findByEmail(address))
        val info = call("/user/register", body = input)
        assertTrue(service.status(info["id"].asText()).accepted)
        call("/user/register", body = input, expected = 409)
        val result = call("/user/registration/result", body = mapOf("lookup" to start["lookup"]))
        assertEquals("completed", result["status"].asText())
        assertEquals(1, result.size())
        assertEquals("unknown", call("/user/registration/result", body = mapOf("lookup" to flow))["status"].asText())
    }
}

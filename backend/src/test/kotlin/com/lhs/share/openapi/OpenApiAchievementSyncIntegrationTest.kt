package com.lhs.share.openapi

import com.lhs.share.handler.InventoryExceptionHandler
import com.lhs.share.hub.repository.AchievementRepository
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.AchievementArchive
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.achievement.AchievementCatalogService
import com.lhs.share.hub.service.achievement.AchievementImportPreviews
import com.lhs.share.hub.service.achievement.AchievementService
import com.lhs.share.hub.service.achievement.achievementMapper
import com.lhs.share.hub.service.achievement.fixtureCatalog
import com.lhs.share.hub.service.achievement.fixturePatch
import com.lhs.share.hub.service.beta.BetaService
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
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate
import java.util.Base64

@Tag("integration")
class OpenApiAchievementSyncIntegrationTest {
    private val database = TestMongo.database("achsync")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val repositories = MongoRepositoryFactory(mongo)
    private val accounts = repositories.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(mongo)),
    )
    private val tokens = OpenApiTokenService(
        repositories.getRepository(OpenApiTokenRepository::class.java),
        accounts,
        OpenApiTokenCipher(Base64.getEncoder().encodeToString(ByteArray(32))),
        mockk<BetaService>(relaxUnitFun = true),
        mockk(),
        mockk(relaxUnitFun = true),
    )
    private val mapper = achievementMapper()
    private val catalog = mockk<AchievementCatalogService>()
    private val transactions = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    private val service = AchievementService(
        AchievementRepository(mongo),
        accounts,
        catalog,
        mapper,
        AchievementImportPreviews(),
        transactions,
    )
    private val mvc = MockMvcBuilders.standaloneSetup(OpenApiAchievementSyncController(tokens, service))
        .setControllerAdvice(InventoryExceptionHandler())
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()

    @BeforeEach
    fun setup() {
        mongo.createCollection(AchievementArchive::class.java)
        for (id in listOf("account-a", "account-b")) {
            accounts.insert(SubAccount(userId = "user", accountId = id, name = id, game = "如鸢"))
        }
        every { catalog.catalog("如鸢") } returns fixtureCatalog("如鸢")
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
    fun scopedScanPreservesPersonalDataAndIsIdempotent() {
        val batch = """{"account_id":"account-a","game":"如鸢","records":[
            {"achievement_id":"yh_fixture_ry_1","status":"completed","progress":10},
            {"achievement_id":"yh_fixture_ry_2","status":"incomplete"},
            {"achievement_id":"yh_fixture_ry_3","status":"pending"}]}"""
        fun token(scope: String) = tokens.generate("user", "account-a", listOf(scope), null).token
        fun submit(secret: String, payload: String) = mvc.perform(
            post("/open-api/achievements/sync").header("Authorization", "Bearer $secret")
                .contentType(MediaType.APPLICATION_JSON).content(payload),
        ).andReturn().response
        val secret = token("achievement:sync:write")
        assertEquals(401, submit("invalid", batch).status)
        assertEquals(422, submit(secret, batch.replace("\"progress\":10", "\"favorite\":true")).status)
        assertEquals(403, submit(token("star:sync:write"), batch).status)
        assertEquals(422, submit(secret, batch.replace("account-a", "account-b")).status)
        assertEquals(422, submit(secret, batch.replace("如鸢", "代号鸢")).status)
        service.update(
            "user",
            "account-a",
            0,
            listOf(
                fixturePatch("""{"achievement_id":"yh_fixture_ry_1","status":"abandoned","favorite":true,"note":"保留"}"""),
                fixturePatch("""{"achievement_id":"yh_fixture_ry_2","status":"completed","completed_on":"2025-01-02"}"""),
            ),
        )
        val result = submit(secret, batch)
        assertEquals(200, result.status)
        val data = mapper.readTree(result.contentAsByteArray)["data"]
        assertEquals("account-a", data["account_id"].asText())
        assertEquals(1, data["updated"].asInt())
        assertEquals("completed", data["conflicts"]["yh_fixture_ry_2"].asText())
        val archive = service.archive("user", "account-a")
        val first = archive.records.first { it.achievementId == "yh_fixture_ry_1" }
        assertEquals("completed", first.status)
        assertEquals(10.0, first.progress)
        assertEquals(true, first.favorite)
        assertEquals("保留", first.note)
        val second = archive.records.first { it.achievementId == "yh_fixture_ry_2" }
        assertEquals("2025-01-02", second.completedOn.toString())
        assertEquals(200, submit(secret, batch).status)
        assertEquals(archive, service.archive("user", "account-a"))
        assertEquals(0, service.archive("user", "account-b").records.size)
    }
}

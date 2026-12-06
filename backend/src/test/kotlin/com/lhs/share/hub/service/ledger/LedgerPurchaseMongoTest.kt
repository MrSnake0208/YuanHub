package com.lhs.share.hub.service.ledger

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.handler.GlobalExceptionHandler
import com.lhs.share.hub.controller.ledger.LedgerPurchaseController
import com.lhs.share.hub.repository.LedgerCatalogRepository
import com.lhs.share.hub.repository.LedgerPurchaseRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.LedgerCatalogPackage
import com.lhs.share.hub.repository.entity.LedgerPurchase
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.put
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate

@Tag("integration")
class LedgerPurchaseMongoTest {
    private val database = TestMongo.database("ledger_buy")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(client, database)
    private val repository = LedgerPurchaseRepository(mongo)
    private val catalog = LedgerCatalogRepository(mongo)
    private val accounts = MongoRepositoryFactory(mongo).getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(mongo)),
    )
    private val transaction = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    private val lifecycle = SubAccountService(
        accountRepository = accounts,
        inventoryCurrentRepository = mockk(relaxed = true),
        inventoryRecordRepository = mockk(relaxed = true),
        inventoryDeletedRecordRepository = mockk(relaxed = true),
        favoriteRepository = mockk(relaxed = true),
        operatorCurrentRepository = mockk(relaxed = true),
        operatorRecordRepository = mockk(relaxed = true),
        operatorCorrectionRecordRepository = mockk(relaxed = true),
        operatorV3ImportRecordRepository = mockk(relaxed = true),
        operatorScanReviewRepository = mockk(relaxed = true),
        tokenService = mockk(relaxed = true),
        transactionTemplate = transaction,
        ledgerPurchases = repository,
    )
    private val mapper = jacksonObjectMapper().findAndRegisterModules().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val authentication = mockk<AuthenticationHelper>()
    private val service = LedgerPurchaseService(repository, catalog, accounts, transaction)
    private val mvc = MockMvcBuilders.standaloneSetup(LedgerPurchaseController(service, authentication, mapper))
        .setControllerAdvice(GlobalExceptionHandler())
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper))
        .build()
    private val path = "/hub/ledger/purchases"

    @BeforeEach
    fun setup() {
        every { authentication.requireUserId() } returns "owner"
        repository.createIndexes()
        mongo.insert(SubAccount(userId = "owner", accountId = "shared-id", name = "大号", game = "如鸢"))
        mongo.insert(SubAccount(userId = "owner", accountId = "private-id", name = "小号", game = "如鸢"))
        mongo.insert(SubAccount(userId = "other", accountId = "shared-id", name = "别人", game = "如鸢"))
        catalog.insert(LedgerCatalogPackage("ru:1", "ru", 1, "礼包", 60, 1.0, 3, priceCny = 6.0, category = "其他", quotaBatch = "batch-1"))
    }

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `reads and writes are isolated by principal and sub-account`() {
        write(2)
        write(1, account = "private-id")
        assertEquals(2, read().single()["purchased_qty"].asInt())
        assertEquals(1, read(account = "private-id").single()["purchased_qty"].asInt())

        every { authentication.requireUserId() } returns "other"
        assertTrue(read().isEmpty)
        read(account = "private-id", status = 404)
        write(0, account = "private-id", status = 404)
        write(3)
        assertEquals(3, read().single()["purchased_qty"].asInt())

        every { authentication.requireUserId() } returns "owner"
        assertEquals(2, read().single()["purchased_qty"].asInt())
        assertEquals(1, read(account = "private-id").single()["purchased_qty"].asInt())
        read(game = "daihao", status = 400)
        write(1, game = "daihao", status = 400)
        write(1, id = 2, status = 404)
    }

    @Test
    fun `absolute writes are idempotent bounded and clear with zero`() {
        val first = write(2)
        assertEquals(first, write(2))
        val record = repository.list("owner", "shared-id", "ru").single()
        assertThrows(DuplicateKeyException::class.java) { mongo.insert(record) }
        write(4, status = 400)
        write(-1, status = 400)
        write(1.5, status = 422)
        write(null, status = 422)
        assertEquals(2, read().single()["purchased_qty"].asInt())
        assertEquals(0, write(0)["purchased_qty"].asInt())
        write(0)
        assertTrue(read().isEmpty)
    }

    @Test
    fun `only current batch is returned and changing batches never rewrites existing records`() {
        write(2)
        val pkg = catalog.findPackage("ru:1")!!
        catalog.save(pkg.copy(quotaBatch = null))
        assertTrue(read().isEmpty)
        write(1, status = 409)
        write(1, key = "")
        assertEquals("", read().single()["quota_key"].asText())
        catalog.save(catalog.findPackage("ru:1")!!.copy(quotaBatch = "batch-2"))
        assertTrue(read().isEmpty)
        write(1, key = "batch-2")
        assertEquals("batch-2", read().single()["quota_key"].asText())
        assertEquals(3, repository.list("owner", "shared-id", "ru").size)
    }

    @Test
    fun `records lock account game changes and are removed with the owned account`() {
        write(2)
        write(1, account = "private-id")
        every { authentication.requireUserId() } returns "other"
        write(1)
        catalog.save(catalog.findPackage("ru:1")!!.copy(quotaBatch = "batch-2"))
        assertThrows(InventoryApiException::class.java) { lifecycle.update("owner", "shared-id", null, "代号鸢") }
        assertEquals("如鸢", accounts.findByUserIdAndAccountId("owner", "shared-id")!!.game)

        lifecycle.delete("owner", "shared-id")
        assertFalse(repository.existsByUserIdAndAccountId("owner", "shared-id"))
        assertTrue(repository.existsByUserIdAndAccountId("owner", "private-id"))
        assertTrue(repository.existsByUserIdAndAccountId("other", "shared-id"))
        every { authentication.requireUserId() } returns "owner"
        read(status = 404)
        write(1, key = "batch-2", status = 404)
        assertEquals(2L, mongo.count(Query(), LedgerPurchase::class.java))
    }

    private fun read(account: String = "shared-id", game: String = "ru", status: Int = 200) =
        data(mvc.perform(get(path).param("account_id", account).param("game", game)).andReturn().response.contentAsString, status)

    private fun write(
        qty: Number?,
        account: String = "shared-id",
        game: String = "ru",
        id: Long = 1,
        key: String = "batch-1",
        status: Int = 200,
    ) = data(
        mvc.perform(
            put(path).contentType(MediaType.APPLICATION_JSON)
                .content("""{"account_id":"$account","game":"$game","content_id":$id,"quota_key":"$key","purchased_qty":$qty}"""),
        ).andReturn().response.contentAsString,
        status,
    )

    private fun data(response: String, status: Int): JsonNode {
        val json = mapper.readTree(response)
        assertEquals(status, json.path("status_code").asInt(), response)
        return json.path("data")
    }
}

package com.lhs.share.hub.service.redeem

import com.lhs.share.hub.controller.redeem.CreateRedeemCodeRequest
import com.lhs.share.hub.repository.RedeemCodeRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.RedeemCodeRecord
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.calendar.ActivityCalendarService
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.testinfra.TestMongo
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.transaction.support.TransactionTemplate
import java.time.Clock
import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset

@Tag("integration")
class RedeemCodeServiceTest {
    private val database = TestMongo.database("redeem")
    private val client = TestMongo.client()
    private val factory = SimpleMongoClientDatabaseFactory(client, database)
    private val mongo = MongoTemplate(factory)
    private val transaction = TransactionTemplate(MongoTransactionManager(factory))
    private val repository = RedeemCodeRepository(mongo)
    private val accounts = MongoRepositoryFactory(mongo).getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(mongo)),
    )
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
        redeemCodes = repository,
    )
    private val calendar = mockk<ActivityCalendarService>()
    private val now = Instant.parse("2026-12-02T04:00:00Z")
    private val clock = Clock.fixed(now, ZoneOffset.UTC)
    private val service = RedeemCodeService(repository, lifecycle, accounts, calendar, transaction, clock)

    @BeforeEach
    fun setup() {
        repository.createIndexes()
        accounts.save(SubAccount(userId = "a", accountId = "a-main", name = "大号", game = "如鸢"))
        accounts.save(SubAccount(userId = "a", accountId = "a-alt", name = "小号", game = "如鸢"))
        accounts.save(SubAccount(userId = "b", accountId = "b-main", name = "大号", game = "如鸢"))
    }

    @AfterEach
    fun cleanup() {
        try {
            TestMongo.dropDatabase(client, database)
        } finally {
            client.close()
        }
    }

    private fun create(request: CreateRedeemCodeRequest = CreateRedeemCodeRequest("如鸢", "VALID")): String =
        service.create("editor", request).item.id

    @Test
    fun `foreign account cannot be marked or unmarked`() {
        val codeId = create()
        val markError = assertThrows(InventoryApiException::class.java) { service.setRedeemed("a", "b-main", codeId, true) }
        assertEquals("account_not_found", markError.code)
        assertEquals(404, markError.status.value())
        assertTrue(mongo.findAll(RedeemCodeRecord::class.java).isEmpty())

        service.setRedeemed("b", "b-main", codeId, true)
        val ownerRecord = mongo.findAll(RedeemCodeRecord::class.java).single()
        val unmarkError = assertThrows(InventoryApiException::class.java) { service.setRedeemed("a", "b-main", codeId, false) }
        assertEquals("account_not_found", unmarkError.code)
        assertEquals(404, unmarkError.status.value())
        assertEquals(listOf(ownerRecord), mongo.findAll(RedeemCodeRecord::class.java))
    }

    @Test
    fun `list resolves redeemed only for the requested owned account`() {
        val codeId = create()
        service.setRedeemed("a", "a-main", codeId, true)

        assertEquals(true, service.list("如鸢", "a", "a-main").single().redeemed)
        assertEquals(false, service.list("如鸢", "a", "a-alt").single().redeemed)
        assertEquals(false, service.list("如鸢", "b", "b-main").single().redeemed)
        assertNull(service.list("如鸢", "a", null).single().redeemed)
        assertNull(service.list("如鸢", null, "a-main").single().redeemed)
        val error = assertThrows(InventoryApiException::class.java) { service.list("如鸢", "b", "a-main") }
        assertEquals("account_not_found", error.code)
        assertEquals(404, error.status.value())
    }

    @Test
    fun `unavailable or wrong game codes cannot be marked`() {
        val requests = listOf(
            CreateRedeemCodeRequest("如鸢", "DISABLED", enabled = false),
            CreateRedeemCodeRequest("如鸢", "UPCOMING", startAt = now.plusSeconds(1)),
            CreateRedeemCodeRequest("如鸢", "EXPIRED", expireAt = now),
            CreateRedeemCodeRequest("代号鸢", "WRONG_GAME"),
        )
        for (request in requests) {
            val codeId = create(request)
            val error = assertThrows(InventoryApiException::class.java, { service.setRedeemed("a", "a-main", codeId, true) }, request.code)
            assertEquals("redeem_code_unavailable", error.code, request.code)
            assertEquals(404, error.status.value(), request.code)
        }
        assertTrue(mongo.findAll(RedeemCodeRecord::class.java).isEmpty())
    }

    @Test
    fun `account deletion removes only the deleted account redemption records`() {
        val codeId = create()
        service.setRedeemed("a", "a-main", codeId, true)
        service.setRedeemed("a", "a-alt", codeId, true)
        service.setRedeemed("b", "b-main", codeId, true)
        val remaining = mongo.findAll(RedeemCodeRecord::class.java).filterNot { it.accountId == "a-main" }.toSet()

        lifecycle.delete("a", "a-main")

        assertNull(accounts.findByUserIdAndAccountId("a", "a-main"))
        assertEquals(remaining, mongo.findAll(RedeemCodeRecord::class.java).toSet())
        assertEquals(true, service.list("如鸢", "a", "a-alt").single().redeemed)
    }

    @Test
    fun `mark retry preserves a single record and original redemption time`() {
        val codeId = create()
        val first = service.setRedeemed("a", "a-main", codeId, true)
        val record = mongo.findAll(RedeemCodeRecord::class.java).single()
        assertTrue(first.redeemed)
        assertEquals(now, record.redeemedAt)

        val later = Clock.offset(clock, Duration.ofMinutes(1))
        val retry = RedeemCodeService(repository, lifecycle, accounts, calendar, transaction, later)
        assertEquals(first, retry.setRedeemed("a", "a-main", codeId, true))
        assertEquals(listOf(record), mongo.findAll(RedeemCodeRecord::class.java))
    }
}

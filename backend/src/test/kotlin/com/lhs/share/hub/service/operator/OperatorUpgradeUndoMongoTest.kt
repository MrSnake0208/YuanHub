package com.lhs.share.hub.service.operator

import com.lhs.share.hub.controller.operator.request.OperatorUpgradeExecuteRequest
import com.lhs.share.hub.controller.operator.request.OperatorUpgradeRequest
import com.lhs.share.hub.repository.InventoryCurrentRepository
import com.lhs.share.hub.repository.InventoryRecordRepository
import com.lhs.share.hub.repository.InventoryRevisionRepository
import com.lhs.share.hub.repository.InventoryRevisionRepositoryImpl
import com.lhs.share.hub.repository.OperatorCorrectionRecordRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.OperatorCurrentRepositoryImpl
import com.lhs.share.hub.repository.OperatorMilestoneRepository
import com.lhs.share.hub.repository.OperatorUpgradeTransactionRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.InventoryCurrent
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.OperatorCurrent
import com.lhs.share.hub.repository.entity.OperatorEntry
import com.lhs.share.hub.repository.entity.OperatorHuaji
import com.lhs.share.hub.repository.entity.StockEntry
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotNull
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
import java.time.Instant

@Tag("integration")
class OperatorUpgradeUndoMongoTest {
    private val database = TestMongo.database("upgrade_undo")
    private val client = TestMongo.client()
    private val template = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val factory = MongoRepositoryFactory(template)
    private val accounts = factory.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(template)),
    )
    private val operators = factory.getRepository(
        OperatorCurrentRepository::class.java,
        RepositoryFragments.just(OperatorCurrentRepositoryImpl(template)),
    )
    private val stock = factory.getRepository(InventoryCurrentRepository::class.java)
    private val records = factory.getRepository(InventoryRecordRepository::class.java)
    private val corrections = factory.getRepository(OperatorCorrectionRecordRepository::class.java)
    private val receipts = factory.getRepository(OperatorUpgradeTransactionRepository::class.java)
    private val revisions = factory.getRepository(
        InventoryRevisionRepository::class.java,
        RepositoryFragments.just(InventoryRevisionRepositoryImpl(template)),
    )
    private val tx = TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory))
    private val catalog = mockk<OperatorCatalogService>()
    private val events = mockk<AccountEventService>(relaxed = true)
    private val base =
        OperatorCatalogEntity(
            operatorId = "op", name = "密探", rarity = 5,
            prof = listOf(
                "火",
            ),
            subProf = listOf("pojun"), games = listOf("如鸢"), discs = emptyList(), starStones = emptyList(), catalogVersion = "test",
        )
    private val milestones = OperatorMilestoneRepository(template)
    private val upgrade =
        OperatorUpgradeService(accounts, catalog, operators, stock, records, revisions, receipts, events, tx, corrections, milestones)
    private val undo =
        OperatorUpgradeUndoService(accounts, catalog, operators, stock, records, revisions, receipts, corrections, milestones, events, tx)
    private val entry = OperatorEntry(elite = 1, level = 10, starLevel = 6, revision = 7, huaji = OperatorHuaji(true, 6, false))

    @BeforeEach
    fun seed() {
        accounts.save(SubAccount(userId = "owner", accountId = "main", name = "主账号", game = "如鸢"))
        every { catalog.getOperator("op") } returns base
        every { catalog.spFormsOf("op") } returns listOf("sp")
        operators.save(OperatorCurrent("current", "owner", "main", "如鸢", entries = mapOf("op" to entry)))
        stock.save(InventoryCurrent("stock", "owner", "main", "agent", entries = mapOf("op" to StockEntry(count = 200))))
        milestones.save("owner", "main", "如鸢", "op", mapOf("star_1" to "2025-01-01"), 1)
    }

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    private fun execute(): String {
        val preview = upgrade.preview("owner", OperatorUpgradeRequest("main", "如鸢", "op", "huaji", 7, 7))
        return upgrade.execute(
            "owner",
            "key",
            OperatorUpgradeExecuteRequest("main", "如鸢", "op", "huaji", 7, 7, 0, preview.previewToken),
        ).transactionId
    }

    private fun current() = operators.findByUserIdAndAccountIdAndGame("owner", "main", "如鸢")!!
    private fun heart() = stock.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")!!.entries.getValue("op").count
    private fun dates() = milestones.find("owner", "main", "如鸢", "op")!!.dates
    private fun code(expected: String, action: () -> Unit) =
        assertEquals(expected, assertThrows(OperatorApiException::class.java, action).code)

    @Test
    fun `undo restores prior state and removes only its own milestone and generated SP member once`() {
        val id = execute()
        assertTrue(heart() < 200)
        assertTrue("star_2" in dates())
        assertTrue("sp" in current().entries)
        assertNull(undo.preview("owner", "main", id).undoneAt)
        val result = undo.undo("owner", "main", id)
        assertNotNull(result.undoneAt)
        assertEquals(result, undo.undo("owner", "main", id))
        assertEquals(result, undo.preview("owner", "main", id))
        val restored = current().entries
        assertEquals(setOf("op"), restored.keys)
        val op = restored.getValue("op")
        assertEquals(entry.copy(revision = 9, updatedAt = op.updatedAt), op)
        assertEquals(200L, heart())
        assertEquals(0L, corrections.count())
        assertEquals(mapOf("star_1" to "2025-01-01"), dates())
        val history = records.findByUserIdAndAccountIdOrderByEffectiveAtAsc("owner", "main")
        assertEquals(setOf("consumption_delta", "resource_delta"), history.map { it.recordType }.toSet())
        assertTrue(history.all { it.transactionId == id })
        assertEquals(history.first().entries, history.last().entries)
        assertEquals(2L, revisions.findByUserIdAndAccountId("owner", "main")!!.revision)
    }

    @Test
    fun `shared member changes between preview and undo reject all writes`() {
        val id = execute()
        undo.preview("owner", "main", id)
        val current = current()
        operators.save(current.copy(entries = current.entries + ("sp" to current.entries.getValue("sp").copy(revision = 2))))
        val balance = heart()
        code("upgrade_undo_conflict") { undo.undo("owner", "main", id) }
        assertEquals(balance, heart())
        assertEquals(1L, corrections.count())
        assertNull(receipts.findById(id).get().undoneAt)
    }

    @Test
    fun `inventory writes after upgrade prevent preview and undo`() {
        val id = execute()
        revisions.compareAndIncrement("owner", "main", 1, Instant.now())
        code("upgrade_undo_conflict") { undo.preview("owner", "main", id) }
        code("upgrade_undo_conflict") { undo.undo("owner", "main", id) }
        assertEquals(1L, records.count())
    }

    @Test
    fun `another user and another subaccount cannot read or undo a known receipt`() {
        val id = execute()
        accounts.save(SubAccount(userId = "other", accountId = "main", name = "他人", game = "如鸢"))
        accounts.save(SubAccount(userId = "owner", accountId = "second", name = "小号", game = "如鸢"))
        for ((user, account) in listOf("other" to "main", "owner" to "second")) {
            code("upgrade_not_found") { undo.preview(user, account, id) }
            code("upgrade_not_found") { undo.undo(user, account, id) }
        }
        assertEquals(1L, records.count())
        assertNull(receipts.findById(id).get().undoneAt)
    }
}

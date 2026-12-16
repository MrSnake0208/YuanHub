package com.lhs.share.hub.service.inventory

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.hub.controller.inventory.request.InventoryEntryRequest
import com.lhs.share.hub.controller.inventory.request.InventoryImportRequest
import com.lhs.share.hub.controller.inventory.request.InventoryRecordRequest
import com.lhs.share.hub.controller.inventory.request.ProducerDto
import com.lhs.share.hub.controller.inventory.response.InventoryCatalogResponse
import com.lhs.share.hub.repository.InventoryCurrentRepository
import com.lhs.share.hub.repository.InventoryDeletedRecordRepository
import com.lhs.share.hub.repository.InventoryRecordRepository
import com.lhs.share.hub.repository.InventoryRevisionRepository
import com.lhs.share.hub.repository.InventoryRevisionRepositoryImpl
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.entity.InventoryCurrent
import com.lhs.share.hub.repository.entity.InventoryDeletedRecord
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.ProducerInfo
import com.lhs.share.hub.repository.entity.RecordEntry
import com.lhs.share.hub.repository.entity.StockEntry
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.openapi.OneWayUploadController
import com.lhs.share.openapi.OpenApiTokenCipher
import com.lhs.share.openapi.OpenApiTokenService
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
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
import java.time.Instant

/** Uses only an owned disposable Mongo replica set and database. */
@Tag("integration")
class InventoryRestoreMongoTest {
    private val database = TestMongo.database("inventory")
    private val client = TestMongo.client()
    private val template = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val factory = MongoRepositoryFactory(template)
    private val accounts = factory.getRepository(
        SubAccountRepository::class.java,
        RepositoryFragments.just(SubAccountRepositoryImpl(template)),
    )
    private val current = factory.getRepository(InventoryCurrentRepository::class.java)
    private val records = factory.getRepository(InventoryRecordRepository::class.java)
    private val deleted = factory.getRepository(InventoryDeletedRecordRepository::class.java)
    private val revisions = factory.getRepository(
        InventoryRevisionRepository::class.java,
        RepositoryFragments.just(InventoryRevisionRepositoryImpl(template)),
    )
    private val catalog = mockk<EntityCatalogService>()
    private val service = InventoryService(
        accounts,
        current,
        records,
        deleted,
        catalog,
        template,
        TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory)),
        revisions,
    )

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `one way upload requires explicit grant and rechecks both switches before any replay`() {
        prepare()
        every { catalog.exists(any(), any()) } returns true
        val tokens = factory.getRepository(OpenApiTokenRepository::class.java)
        tokens.insert(OpenApiToken("id", "owner", "main", token = OpenApiTokenCipher.digest("code"), scope = listOf(10002), remark = null))
        val events = mockk<AccountEventService>(relaxUnitFun = true)
        val mapper = jacksonObjectMapper().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
            .setSerializationInclusion(com.fasterxml.jackson.annotation.JsonInclude.Include.NON_NULL)
        val document = InventoryImportRequest(
            format = "myshare-inventory-exchange", version = 2, exportedAt = "2026-10-08T00:00:00Z", producer = ProducerDto("test"),
            records = listOf(
                InventoryRecordRequest(
                    recordId = "test:upload", accountId = "main", recordType = "reward_delta", entityType = "item",
                    effectiveAt = "2026-10-08T00:00:00Z", entries = listOf(InventoryEntryRequest("baijinbi", count = 5)),
                ),
            ),
        )
        val explicit = mapOf(Feature.DATA_SYNC.envName to "true", Feature.SYNC_DOWNLOAD.envName to "false")
        fun send(config: Map<String, String>, expected: Int, body: InventoryImportRequest = document) {
            val auth = OpenApiTokenService(
                tokens, accounts, mockk(), mockk(relaxUnitFun = true), mockk(), mockk(relaxUnitFun = true), FeatureSettings.resolve(config),
            )
            val controller = OneWayUploadController(
                auth, service, mockk(), events, mapper, template, TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory)),
            )
            val mvc = MockMvcBuilders.standaloneSetup(controller)
                .setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()
            val response = mvc.perform(
                post("/open-api/v2/inventory/upload").header("Authorization", "Bearer code").header("Idempotency-Key", "request")
                    .contentType(MediaType.APPLICATION_JSON).content(mapper.writeValueAsBytes(body)),
            ).andReturn().response
            assertEquals(expected, response.status)
            assertEquals(0, response.contentAsByteArray.size)
        }
        send(emptyMap(), 404)
        assertEquals(0L, records.count())
        repeat(2) { send(explicit, 204) }
        send(explicit, 422, document.copy(exportedAt = "2026-10-09T00:00:00Z"))
        send(explicit + (Feature.DATA_SYNC.envName to "false"), 404)
        send(explicit + (Feature.THIRD_PARTY_CONNECTIONS.envName to "false"), 404)
        assertEquals(1L, records.count())
        assertEquals("test:upload", service.firstConnectionSync("owner", "main", "id")?.recordId)
        verify(exactly = 1) { events.publishChange("owner", "main", "inventory_changed", any()) }
    }

    @Test
    fun `first connection receipt survives fresh reads and isolates owner account source and effect`() {
        prepare()
        every { catalog.exists(any(), any()) } returns true
        val request = InventoryImportRequest(
            format = "myshare-inventory-exchange",
            version = 2,
            exportedAt = "2026-10-08T00:00:00Z",
            producer = ProducerDto("maayuan"),
            records = listOf(
                InventoryRecordRequest(
                    recordId = "connection:inventory",
                    accountId = "main",
                    recordType = "reward_delta",
                    entityType = "item",
                    effectiveAt = "2026-10-08T00:00:00Z",
                    entries = listOf(InventoryEntryRequest("baijinbi", count = 5)),
                ),
            ),
        )
        service.importFromConnection("owner", "main", "connection", request)
        val receipt = checkNotNull(service.firstConnectionSync("owner", "main", "connection"))
        assertEquals("connection:inventory", receipt.recordId)
        assertNotNull(receipt.receivedAt)
        assertNull(service.firstConnectionSync("other", "main", "connection"))
        assertNull(service.firstConnectionSync("owner", "other", "connection"))
        assertNull(service.firstConnectionSync("owner", "main", "other"))
        assertEquals(1, service.importFromConnection("owner", "main", "other", request).duplicates)
        assertNull(service.firstConnectionSync("owner", "main", "other"))
        records.save(receipt.copy(stockEffect = "history_only"))
        assertNull(service.firstConnectionSync("owner", "main", "connection"))
        records.save(receipt.copy(stockEffect = "superseded"))
        assertNull(service.firstConnectionSync("owner", "main", "connection"))
    }

    @Test
    fun `delete and restore persist original record and rebuilt current atomically`() {
        prepare()
        records.save(reward("reward", 5).copy(sourceConnectionId = "connection"))
        val original = checkNotNull(records.findByUserIdAndAccountIdAndRecordId("owner", "main", "reward"))
        current.save(
            InventoryCurrent(
                userId = "owner",
                accountId = "main",
                entityType = "item",
                entries = mapOf("baijinbi" to StockEntry(5)),
            ),
        )

        service.deleteRecord("owner", "main", "reward")
        assertNull(records.findByUserIdAndAccountIdAndRecordId("owner", "main", "reward"))
        assertNull(current.findByUserIdAndAccountIdAndEntityType("owner", "main", "item"))
        assertEquals(original, deleted.findByUserIdAndAccountIdAndRecordId("owner", "main", "reward")?.record)

        service.restoreRecord("owner", "main", "reward")
        assertEquals(original, records.findByUserIdAndAccountIdAndRecordId("owner", "main", "reward"))
        assertEquals(5, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "item")?.entries?.get("baijinbi")?.count)
        assertNull(deleted.findByUserIdAndAccountIdAndRecordId("owner", "main", "reward"))
    }

    @Test
    fun `failed replay rolls back archived record deletion and current stock`() {
        prepare()
        records.save(reward("remove", 1))
        records.save(reward("remaining", 1))
        records.save(reward("consume", 3).copy(recordType = "consumption_delta"))
        current.save(
            InventoryCurrent(
                userId = "owner",
                accountId = "main",
                entityType = "item",
                entries = mapOf("baijinbi" to StockEntry(7)),
            ),
        )

        assertThrows(IllegalStateException::class.java) { service.deleteRecord("owner", "main", "remove") }
        assertNotNull(records.findByUserIdAndAccountIdAndRecordId("owner", "main", "remove"))
        assertNull(deleted.findByUserIdAndAccountIdAndRecordId("owner", "main", "remove"))
        assertEquals(7, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "item")?.entries?.get("baijinbi")?.count)
    }

    @Test
    fun `failed restore leaves record archived and current stock untouched`() {
        prepare()
        deleted.save(
            InventoryDeletedRecord(
                userId = "owner",
                accountId = "main",
                recordId = "restore",
                record = reward("restore", 1),
            ),
        )
        records.save(reward("consume", 3).copy(recordType = "consumption_delta"))
        current.save(
            InventoryCurrent(
                userId = "owner",
                accountId = "main",
                entityType = "item",
                entries = mapOf("baijinbi" to StockEntry(7)),
            ),
        )

        assertThrows(IllegalStateException::class.java) { service.restoreRecord("owner", "main", "restore") }
        assertNull(records.findByUserIdAndAccountIdAndRecordId("owner", "main", "restore"))
        assertNotNull(deleted.findByUserIdAndAccountIdAndRecordId("owner", "main", "restore"))
        assertEquals(7, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "item")?.entries?.get("baijinbi")?.count)
    }

    @Test
    fun `zero padding persists only in original records and remains filtered after restore`() {
        prepare()
        accounts.save(checkNotNull(accounts.findByUserIdAndAccountId("owner", "main")).copy(game = "如鸢"))
        every { catalog.exists(any(), any()) } returns true
        every { catalog.agentMatchesGame(any(), "如鸢") } answers { firstArg<String>() != "char_100_zhouzhong" }
        val snapshot = InventoryRecordRequest(
            accountId = "main",
            recordId = "padded",
            recordType = "stock_snapshot",
            entityType = "agent",
            snapshotScope = "full",
            effectiveAt = "2026-09-27T10:00:00Z",
            entries = listOf(
                InventoryEntryRequest("char_038_luxun", count = 4),
                InventoryEntryRequest("char_100_zhouzhong", "周忠", 0),
            ),
        )
        val request = InventoryImportRequest(
            format = "myshare-inventory-exchange",
            version = 2,
            exportedAt = "2026-09-27T11:00:00Z",
            producer = ProducerDto("test"),
            records = listOf(snapshot),
        )

        assertEquals(listOf("已忽略如鸢不支持的零值密探：周忠"), service.import("owner", "main", request).warnings)
        val original = checkNotNull(records.findByUserIdAndAccountIdAndRecordId("owner", "main", "padded"))
        assertEquals(snapshot.entries.map { RecordEntry(it.id, it.name, it.count) }, original.entries)
        assertEquals(setOf("char_038_luxun"), current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.keys)
        assertEquals(1, service.import("owner", request).duplicates)

        val invalid = snapshot.copy(recordId = "nonzero", entries = snapshot.entries.map { it.copy(count = 1) })
        val validFirst = snapshot.copy(recordId = "valid-first", entries = listOf(InventoryEntryRequest("char_038_luxun", count = 9)))
        val error = assertThrows(InventoryApiException::class.java) {
            service.import("owner", request.copy(records = listOf(validFirst, invalid)))
        }
        assertEquals("agent_game_mismatch", error.code)
        assertEquals(1L, records.count())
        assertEquals(4, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.get("char_038_luxun")?.count)

        service.deleteRecord("owner", "main", "padded")
        assertNull(current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent"))
        assertEquals(original, deleted.findByUserIdAndAccountIdAndRecordId("owner", "main", "padded")?.record)
        service.restoreRecord("owner", "main", "padded")
        assertEquals(original, records.findByUserIdAndAccountIdAndRecordId("owner", "main", "padded"))
        assertEquals(setOf("char_038_luxun"), current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.keys)
        assertEquals(4, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.get("char_038_luxun")?.count)
    }

    @Test
    fun `correction replays absolute stock but retries compare the first scanned count`() {
        prepare()
        every { catalog.exists(any(), any()) } returns true
        every { catalog.agentMatchesGame(any(), any()) } returns true
        val id = "char_038_luxun"
        val scan = InventoryRecordRequest(
            accountId = "main",
            recordId = "scan",
            recordType = "stock_snapshot",
            entityType = "agent",
            snapshotScope = "listed",
            effectiveAt = "2026-09-27T10:00:00Z",
            entries = listOf(InventoryEntryRequest(id, count = 0)),
        )
        val request = InventoryImportRequest(
            "myshare-inventory-exchange",
            2,
            scan.effectiveAt,
            ProducerDto("maayuan"),
            records = listOf(scan),
        )
        fun send(document: InventoryImportRequest) = service.importFromConnection("owner", "main", "connection", document)
        fun correct(expected: Long, value: Long?) = service.correctEntry("owner", "main", "scan", id, expected, value)
        fun held() = current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.get(id)?.count
        send(request)
        val initial = checkNotNull(revisions.findByUserIdAndAccountId("owner", "main")).revision
        val corrected = correct(0, 185)
        assertEquals(initial + 1, corrected.inventoryRevision)
        assertEquals(0L, corrected.entry.originalCount)
        assertEquals(185L, held())
        assertEquals(1, send(request).duplicates)
        val changed = scan.copy(entries = listOf(InventoryEntryRequest(id, count = 185)))
        val conflict = assertThrows(InventoryApiException::class.java) { send(request.copy(records = listOf(changed))) }
        assertEquals("record_conflict", conflict.code)
        assertEquals("entry_count_changed", assertThrows(InventoryApiException::class.java) { correct(0, null) }.code)
        assertEquals(
            "account_not_found",
            assertThrows(InventoryApiException::class.java) {
                service.correctEntry("other", "main", "scan", id, 185, 20)
            }.code,
        )
        assertEquals(0L, correct(185, 190).entry.originalCount)
        assertNull(correct(190, null).entry.originalCount)
        assertEquals(0L, held())
        correct(0, 185)
        assertEquals(false, correct(185, 0).entry.corrected)
        assertEquals(1, send(request).duplicates)
    }

    @Test
    fun `correction that cannot cover a later consumption rolls back stock scan and revision`() {
        prepare()
        every { catalog.agentMatchesGame(any(), any()) } returns true
        val scan = reward("scan", 10).copy(entityType = "agent", recordType = "stock_snapshot", snapshotScope = "full")
        records.save(scan)
        records.save(scan.copy(recordId = "consume", recordType = "consumption_delta", effectiveAt = scan.effectiveAt.plusSeconds(1)))
        current.save(
            InventoryCurrent(userId = "owner", accountId = "main", entityType = "agent", entries = mapOf("baijinbi" to StockEntry(0))),
        )
        assertEquals(
            "entry_replay_conflict",
            assertThrows(InventoryApiException::class.java) {
                service.correctEntry("owner", "main", "scan", "baijinbi", 10, 2)
            }.code,
        )
        assertEquals(scan.entries, records.findByUserIdAndAccountIdAndRecordId("owner", "main", "scan")?.entries)
        assertEquals(0L, current.findByUserIdAndAccountIdAndEntityType("owner", "main", "agent")?.entries?.get("baijinbi")?.count)
        assertNull(revisions.findByUserIdAndAccountId("owner", "main"))
    }

    @Test
    fun `export filters rewards by owner account type and optional time range`() {
        prepare()
        every { catalog.catalog() } returns InventoryCatalogResponse(catalogVersion = "test", entities = emptyList())
        val first = reward("first", 1)
        val at = first.effectiveAt
        records.saveAll(
            listOf(
                first.copy(recordId = "next", effectiveAt = at.plusMillis(1)),
                first,
                first.copy(recordId = "other-account", accountId = "alt"),
                first.copy(recordId = "other-owner", userId = "other"),
                first.copy(recordId = "snapshot", recordType = "stock_snapshot"),
            ),
        )
        fun ids(from: Instant?, to: Instant?) = service.export("owner", "main", null, true, from, to)
            .records.filter { it.recordType == "reward_delta" }.map { it.recordId }
        assertEquals(listOf("first", "next"), ids(null, null))
        assertEquals(listOf("next"), ids(at.plusNanos(1), null))
        assertEquals(listOf("first"), ids(null, at.plusNanos(1)))
        assertEquals(listOf("first"), ids(at, at.plusMillis(1)))
        assertEquals(emptyList<String>(), ids(at.plusNanos(1), at.plusMillis(1)))
    }

    private fun prepare() {
        listOf("sub_accounts", "inventory_current", "inventory_records", "inventory_deleted_records", "inventory_revision").forEach {
            template.createCollection(it)
        }
        accounts.insert(SubAccount(userId = "owner", accountId = "main", name = "owned"))
    }

    private fun reward(id: String, count: Long) = InventoryRecord(
        recordId = id,
        userId = "owner",
        accountId = "main",
        recordType = "reward_delta",
        entityType = "item",
        effectiveAt = Instant.parse("2026-09-27T10:00:00Z"),
        producer = ProducerInfo("test"),
        entries = listOf(RecordEntry("baijinbi", count = count)),
    )
}

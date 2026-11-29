package com.lhs.share.hub.service.operator

import com.lhs.share.hub.repository.OperatorRecordPageRepositoryImpl
import com.lhs.share.hub.repository.OperatorRecordRepository
import com.lhs.share.hub.repository.entity.OperatorRecord
import com.lhs.share.hub.repository.entity.OperatorRecordEntry
import com.lhs.share.hub.repository.entity.ProducerInfo
import com.lhs.share.testinfra.TestMongo
import com.mongodb.ConnectionString
import com.mongodb.MongoClientSettings
import com.mongodb.client.MongoClients
import com.mongodb.event.CommandListener
import com.mongodb.event.CommandStartedEvent
import io.mockk.mockk
import org.bson.BsonDocument
import org.bson.BsonString
import org.bson.Document
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.index.MongoPersistentEntityIndexResolver
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import java.time.Instant
import java.util.Base64

@Tag("integration")
class OperatorRecordPageMongoTest {
    private val database = TestMongo.database("op_page")
    private lateinit var lastFind: BsonDocument
    private val client = MongoClients.create(
        MongoClientSettings.builder().applyConnectionString(ConnectionString(TestMongo.uri(database)))
            .addCommandListener(object : CommandListener {
                override fun commandStarted(event: CommandStartedEvent) {
                    if (event.databaseName == database && event.commandName == "find") {
                        // The driver can reuse the command's BSON buffer after this callback.
                        lastFind = BsonDocument.parse(event.command.toJson()).apply {
                            keys.retainAll(setOf("find", "filter", "sort", "limit"))
                        }
                    }
                }
            }).build(),
    )
    private val mongo = MongoTemplate(client, database)
    private val repo = MongoRepositoryFactory(mongo).getRepository(
        OperatorRecordRepository::class.java,
        RepositoryFragments.just(OperatorRecordPageRepositoryImpl(mongo)),
    )
    private val service = OperatorService(mockk(), mockk(), repo, mockk(), mockk(), mockk(), mockk(), mockk())
    private val time = Instant.parse("2026-01-01T01:02:03.100Z")
    private val base = OperatorRecord(
        userId = "owner", accountId = "account", recordId = "initial", recordType = "operator_snapshot", game = "如鸢",
        snapshotScope = "listed", effectiveAt = time, receivedAt = time, producer = ProducerInfo("test"),
        entries = listOf(OperatorRecordEntry(id = "test-agent", elite = 1, starLevel = 2, level = 3, discs = emptyList())),
    )

    @AfterEach
    fun close() {
        try {
            TestMongo.dropDatabase(client, database)
        } finally {
            client.close()
        }
    }

    private fun page(cursor: String? = null, game: String? = null, from: Instant? = null, to: Instant? = null, limit: Int = 10) =
        service.listRecords("owner", "account", game, from, to, cursor, limit)

    private fun legacyCursor(at: Instant, id: String): String =
        Base64.getUrlEncoder().withoutPadding().encodeToString("$at|$id".toByteArray(Charsets.UTF_8))

    @Test
    fun `tied pages preserve every record payload and account boundary across a newer insert`() {
        val ids = (1..25).map { "条目|${it.toString().padStart(2, '0')}" }
        mongo.insert(
            ids.reversed().map { base.copy(recordId = it) } + listOf(
                base.copy(userId = "foreign-user", recordId = "foreign"),
                base.copy(accountId = "foreign-account", recordId = "foreign"),
            ),
            OperatorRecord::class.java,
        )
        val first = page()
        val cursor = checkNotNull(first.nextCursor)
        assertEquals(legacyCursor(time, ids[15]), cursor)
        mongo.insert(base.copy(recordId = "new", effectiveAt = time.plusMillis(1)))
        val second = page(legacyCursor(time, ids[15]))
        val third = page(checkNotNull(second.nextCursor))
        assertEquals(listOf(10, 10, 5), listOf(first, second, third).map { it.items.size })
        val combined = first.items + second.items + third.items
        assertEquals(ids.reversed(), combined.map { it.recordId })
        assertEquals(base.entries, combined.first().entries)
        assertNull(third.nextCursor)
        assertNull(page(to = time.plusNanos(1), limit = 25).nextCursor)
    }

    @Test
    fun `filters preserve half open dates nullable games and cursor validation`() {
        mongo.insert(
            listOf(
                base,
                base.copy(recordId = "legacy", game = null),
                base.copy(recordId = "other", game = "代号鸢", effectiveAt = time.plusMillis(1)),
            ),
            OperatorRecord::class.java,
        )
        assertEquals(setOf("initial", "legacy"), page(from = time, to = time.plusMillis(1)).items.map { it.recordId }.toSet())
        assertEquals(listOf("other"), page(from = time.plusNanos(1)).items.map { it.recordId })
        assertEquals(listOf("initial"), page(game = "如鸢", to = time.plusNanos(1)).items.map { it.recordId })
        assertNull(page(from = time, to = time).nextCursor)
        assertEquals(emptyList<Any>(), page(to = time).items)
        for (bad in listOf("!", legacyCursor(time, ""), "dW5wYXJzYWJsZQ")) {
            assertEquals(422, assertThrows(OperatorApiException::class.java) { page(bad) }.status.value())
        }
    }

    @Test
    fun `compare actual first and deep page execution plans with and without game`() {
        fun id(i: Int) = "r${i.toString().padStart(5, '0')}"
        fun at(i: Int) = time.plusMillis((i / 25).toLong())
        mongo.insert(
            (1..5000).map { base.copy(recordId = id(it), effectiveAt = at(it), game = if (it % 8 == 0) "如鸢" else "代号鸢") },
            OperatorRecord::class.java,
        )
        val declared = MongoPersistentEntityIndexResolver(mongo.converter.mappingContext).resolveIndexFor(OperatorRecord::class.java)
            .associateBy { it.indexOptions.getString("name") }
        val indexOps = mongo.indexOps(OperatorRecord::class.java)
        val pageIndexes = setOf("idx_op_record_page", "idx_op_game_record_page")
        declared.filterKeys { it !in pageIndexes }.values.forEach { indexOps.createIndex(it) }

        fun measure(label: String) {
            for (game in listOf(null, "如鸢")) {
                val lastBoundary = if (game == null) 51 else 408
                for ((position, boundary) in listOf("first" to null, "deep" to 800, "last" to lastBoundary)) {
                    val cursor = boundary?.let { legacyCursor(at(it), id(it)) }
                    val result = page(cursor, game, limit = 50)
                    assertEquals(50, result.items.size)
                    assertEquals(position == "last", result.nextCursor == null)
                    assertEquals(51, lastFind.getNumber("limit").intValue())
                    val explain = BsonDocument("explain", lastFind).append("verbosity", BsonString("executionStats"))
                    val report = client.getDatabase(database).runCommand(explain)
                    val stats = report.get("executionStats", Document::class.java)
                    val stages = stats.get("executionStages", Document::class.java).toJson()
                    val blockingSort = Regex("\"stage\"\\s*:\\s*\"SORT\"").containsMatchIn(stages)
                    val docs = (stats["totalDocsExamined"] as Number).toInt()
                    println(
                        "$label game=$game page=$position: returned=${stats["nReturned"]} keys=${stats["totalKeysExamined"]} docs=$docs sort=$blockingSort",
                    )
                    if (label == "both-pagination-indexes") assertTrue(docs <= 100, "scanned $docs documents for one page")
                }
            }
        }
        measure("existing-indexes")
        indexOps.createIndex(declared.getValue("idx_op_record_page"))
        measure("account-pagination-index")
        indexOps.createIndex(declared.getValue("idx_op_game_record_page"))
        measure("both-pagination-indexes")
    }
}

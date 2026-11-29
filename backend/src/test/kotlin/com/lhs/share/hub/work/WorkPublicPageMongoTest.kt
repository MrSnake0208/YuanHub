package com.lhs.share.hub.work

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.hub.repository.WorkRecordRepository
import com.lhs.share.hub.repository.WorkRecordRepositoryImpl
import com.lhs.share.hub.repository.level.LevelCatalogRepository
import com.lhs.share.hub.work.adapter.MaaYuanWorkAdapter
import com.lhs.share.hub.work.adapter.YuanAssistWorkAdapter
import com.lhs.share.hub.work.parser.MaaYuanLegacyParser
import com.lhs.share.hub.work.repository.MaaCopilotWorkSourceRepository
import com.lhs.share.hub.work.service.WorkDocumentValidator
import com.lhs.share.hub.work.service.WorkIdResolver
import com.lhs.share.hub.work.service.WorkService
import com.lhs.share.testinfra.TestMongo
import com.mongodb.ConnectionString
import com.mongodb.MongoClientSettings
import com.mongodb.client.MongoClients
import com.mongodb.event.CommandListener
import com.mongodb.event.CommandSucceededEvent
import io.mockk.every
import io.mockk.mockk
import org.bson.Document
import org.bson.types.ObjectId
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import java.time.Instant
import java.util.Date

@Tag("integration")
class WorkPublicPageMongoTest {
    @Test
    fun `merged pages retain ties totals and visibility with bounded body reads`() {
        val legacyDb = TestMongo.database("work_legacy")
        val nativeDb = TestMongo.database("work_native")
        val bodies = mutableListOf<Int>()
        val listener = object : CommandListener {
            override fun commandSucceeded(event: CommandSucceededEvent) {
                val cursor = event.response["cursor"]?.asDocument() ?: return
                val batch = cursor["firstBatch"] ?: cursor["nextBatch"] ?: return
                for (entry in batch.asArray()) {
                    val row = entry.asDocument()
                    val details = row["document"]?.asDocument()?.get("doc")?.asDocument()?.get("details")
                    val text = row["content"] ?: details ?: continue
                    bodies.add(text.asString().value.length)
                }
            }
        }
        val settings = MongoClientSettings.builder().applyConnectionString(ConnectionString(TestMongo.uri(nativeDb)))
            .addCommandListener(listener).build()
        MongoClients.create(settings).use { client ->
            try {
                val legacy = MongoTemplate(client, legacyDb)
                val native = MongoTemplate(client, nativeDb)
                val padding = "x".repeat(2048)
                val ids = (1..510).toList()
                val legacyRows = ids.map { id ->
                    Document("_id", if (id % 2 == 0) objectId(id).toHexString() else objectId(id))
                        .append("copilotId", id.toLong()).append("uploadTime", time(id))
                        .append("status", "PUBLIC").append("delete", false)
                        .append("content", """{"doc":{"title":"legacy-$id","details":"$padding"}}""")
                }
                val nativeRows = ids.map { id ->
                    val work = Document.parse(
                        """{"format":"yuanhub","version":1,"game":"如鸢","stageName":"stage",
                        "doc":{"title":"native-$id","details":"$padding"},"operators":[],"rounds":[]}""",
                    )
                    Document("_id", objectId(id)).append("ownerId", "owner").append("status", "PUBLIC")
                        .append("publishedAt", time(id)).append("document", work)
                }
                val privateLegacy = Document(legacyRows.last()).append("_id", "private").append("status", "PRIVATE")
                val deletedLegacy = Document(legacyRows.last()).append("_id", "deleted").append("delete", true)
                legacy.getCollection("maa_copilot").insertMany(legacyRows + listOf(privateLegacy, deletedLegacy))
                val draftNative = Document(nativeRows.last()).append("_id", objectId(9000)).append("status", "DRAFT")
                val deletedNative = Document(nativeRows.last()).append("_id", objectId(9001)).append("deletedAt", time(1))
                native.getCollection("hub_works").insertMany(nativeRows + listOf(draftNative, deletedNative))
                val records = MongoRepositoryFactory(native).getRepository(
                    WorkRecordRepository::class.java,
                    RepositoryFragments.just(WorkRecordRepositoryImpl(native)),
                )
                val levels = mockk<LevelCatalogRepository>()
                every { levels.findAllByOrderBySortOrderAscLevelKeyAsc() } returns emptyList()
                val service = WorkService(
                    MaaCopilotWorkSourceRepository(legacy),
                    levels,
                    MaaYuanLegacyParser(jacksonObjectMapper()),
                    MaaYuanWorkAdapter(),
                    YuanAssistWorkAdapter(),
                    records,
                    WorkDocumentValidator(levels),
                    WorkIdResolver(),
                )
                val expected = ids.reversed().flatMap { listOf("w_${objectId(it).toHexString()}", it.toString()) }
                for (page in listOf(1, 10, 50)) {
                    bodies.clear()
                    val result = service.list(page, 20)
                    assertEquals(expected.drop((page - 1) * 20).take(20), result.items.map { it.id })
                    assertEquals(expected.size.toLong(), result.total)
                    assertEquals(true, result.hasNext)
                    assertEquals(if (page == 1) 40 else 20, bodies.size)
                    println("work-page page=$page bodies=${bodies.size} bodyChars=${bodies.sum()}")
                }
            } finally {
                TestMongo.dropDatabase(client, legacyDb)
                TestMongo.dropDatabase(client, nativeDb)
            }
        }
    }

    private fun objectId(id: Int) = ObjectId(id.toString(16).padStart(24, '0'))

    private fun time(id: Int) = Date.from(Instant.parse("2026-01-01T00:00:00Z").plusSeconds(id.toLong()))
}

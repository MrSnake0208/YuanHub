package com.lhs.share.hub.service.notification

import com.lhs.share.hub.repository.NotificationRepository
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.testinfra.TestMongo
import io.mockk.clearMocks
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.transaction.support.TransactionTemplate
import org.springframework.web.servlet.mvc.method.annotation.SseEmitter
import java.io.IOException
import java.time.Instant

@Tag("integration")
class NotificationTransactionMongoTest {
    private val database = TestMongo.database("notify")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(client, database)
    private val repository = MongoRepositoryFactory(mongo).getRepository(NotificationRepository::class.java)
    private val events = NotificationEventService()
    private val service = NotificationService(repository, events)
    private val transaction = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `unread totals exclude read hidden and foreign notifications across pages`() {
        val row = Notification("a", "u", "FEEDBACK_REPLY", "title", "body", "FEEDBACK", "rpt_ok")
        repository.saveAll(
            listOf(
                row,
                row.copy(id = "b"),
                row.copy(id = "read", readAt = Instant.EPOCH),
                row.copy(id = "expired", createdAt = Instant.now().minus(java.time.Duration.ofDays(180))),
                row.copy(id = "hidden", refId = "rpt_diag_legacy"),
                row.copy(id = "foreign", userId = "v"),
            ),
        )
        for (page in 1..2) {
            val unread = service.list("u", page, 1, unreadOnly = true)
            assertEquals(2L, unread.total)
            assertEquals(2L, unread.unreadCount)
        }
        val all = service.list("u", pageSize = 1)
        assertEquals(3L, all.total)
        assertEquals(2L, all.unreadCount)
        assertEquals(0L, service.list("empty", unreadOnly = true).unreadCount)
        assertEquals(2, transaction.execute { service.markAllRead("u") })
        assertEquals(0, service.markAllRead("u"))
        assertEquals(0L, service.getUnreadCount("u"))
        assertEquals(1L, service.getUnreadCount("v"))
        assertEquals(null, repository.findById("hidden").orElseThrow().readAt)
        assertEquals(null, repository.findById("expired").orElseThrow().readAt)
        assertEquals(Instant.EPOCH, repository.findById("read").orElseThrow().readAt)
    }

    @Test
    fun `real Mongo commit delivers once and rollback persists nothing and sends nothing`() {
        mongo.createCollection(Notification::class.java)
        val emitter = mockk<SseEmitter>(relaxed = true)
        val broken = mockk<SseEmitter>(relaxed = true)
        events.register("recipient", emitter)
        events.register("recipient", broken)
        every { broken.send(any<SseEmitter.SseEventBuilder>()) } throws IOException("disconnected")
        clearMocks(emitter, answers = false)
        for (commit in listOf(true, false)) {
            val before = repository.count()
            transaction.executeWithoutResult { status ->
                service.create("recipient", "FEEDBACK_REPLY", "reply", "synthetic message", "FEEDBACK", "ticket")
                verify(exactly = 0) { emitter.send(any<SseEmitter.SseEventBuilder>()) }
                if (!commit) status.setRollbackOnly()
            }
            assertEquals(before + if (commit) 1 else 0, repository.count())
            verify(exactly = if (commit) 1 else 0) { emitter.send(any<SseEmitter.SseEventBuilder>()) }
            clearMocks(emitter, answers = false)
        }
    }
}

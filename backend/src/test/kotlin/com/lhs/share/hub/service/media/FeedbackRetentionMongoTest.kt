package com.lhs.share.hub.service.media

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.entity.FeedbackClientInfo
import com.lhs.share.hub.repository.entity.FeedbackDiagnostics
import com.lhs.share.hub.repository.entity.FeedbackMessage
import com.lhs.share.hub.repository.entity.FeedbackMessageImage
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.hub.repository.entity.NotificationEvent
import com.lhs.share.testinfra.TestMongo
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.transaction.support.TransactionTemplate
import java.nio.file.Files
import java.nio.file.Path
import java.time.Duration
import java.time.Instant

@Tag("integration")
class FeedbackRetentionMongoTest {
    @TempDir lateinit var directory: Path
    private val database = TestMongo.database("fb_retention")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(client, database)
    private val transaction = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    private val binding = FeedbackAttachmentBinding(mongo)
    private val maintenance by lazy { FeedbackRetention(mongo, directory.toRealPath()) }
    private val now = Instant.parse("2025-02-28T12:00:00Z")
    private val id = "med_0000000000000001"
    private val file = MediaAsset(id, "owner", "a.png", "image/png", 1L, "$id.png", privateStorage = true, feedbackUpload = true)
    private val ticket = FeedbackTicket(
        id = "ticket", type = "BUG", reporterUserId = "owner", content = "private",
        createdAt = Instant.parse("2024-02-01T12:00:00Z"),
        messages = listOf(FeedbackMessage("msg", "REPORTER", "owner", "private", listOf(FeedbackMessageImage(id, "")))),
    )

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `only fresh purpose marked uploads bind once to their owner and a failed batch rolls back`() {
        mongo.insert(file)
        val old = file.copy(id = "expired", createdAt = Instant.now().minus(FEEDBACK_UPLOAD_WINDOW))
        val other = file.copy(id = "other", feedbackUpload = false)
        mongo.insert(old)
        mongo.insert(other)
        fun bind(user: String, target: String, vararg assets: MediaAsset) =
            transaction.executeWithoutResult { binding.bind(user, target, assets.toList()) }
        assertThrows(ApiResultException::class.java) { bind("other", "ticket", file) }
        assertThrows(ApiResultException::class.java) { bind("owner", "ticket", file, old) }
        assertThrows(ApiResultException::class.java) { bind("owner", "ticket", other) }
        assertNull(mongo.findById(id, MediaAsset::class.java)!!.feedbackTicketId)
        bind("owner", "ticket", file)
        assertThrows(ApiResultException::class.java) { bind("owner", "other", file) }
        assertEquals("ticket", mongo.findById(id, MediaAsset::class.java)!!.feedbackTicketId)
    }

    @Test
    fun `inventory is read only and expiry never removes a referenced upload or reopens a retired one`() {
        val path = Files.write(directory.resolve(file.storagePath), byteArrayOf(1))
        mongo.insert(file.copy(createdAt = now.minus(FEEDBACK_UPLOAD_WINDOW)))
        mongo.insert(ticket)
        assertEquals(0L, maintenance.inspect(now.minusMillis(1))["upload"])
        assertEquals(1L, maintenance.inspect(now)["upload"])
        assertThrows(IllegalStateException::class.java) { maintenance.retire("upload", id, now) }
        assertTrue(Files.exists(path))
        assertEquals("ready", mongo.findById(id, MediaAsset::class.java)!!.status)
        mongo.remove(ticket)
        maintenance.retire("upload", id, now)
        assertFalse(Files.exists(path))
        assertNull(mongo.findById(id, MediaAsset::class.java))
    }

    @Test
    fun `private closure uses the calendar anniversary and deletes only the bound file after commit`() {
        val path = Files.write(directory.resolve(file.storagePath), byteArrayOf(1))
        mongo.insert(file.copy(createdAt = ticket.createdAt, feedbackTicketId = "ticket"))
        mongo.insert(ticket.copy(status = "RESOLVED", closedAt = Instant.parse("2024-02-29T12:00:00Z")))
        mongo.insert(ticket.copy(id = "legacy", status = "RESOLVED", messages = emptyList()))
        assertEquals(0L, maintenance.inspect(now.minusMillis(1))["ticket"])
        assertEquals(1L, maintenance.inspect(now)["ticket"])
        assertEquals(1L, maintenance.inspect(now)["unknownClosure"])
        assertTrue(Files.exists(path))
        maintenance.retire("ticket", "ticket", now)
        assertFalse(Files.exists(path))
        assertNull(mongo.findById("ticket", FeedbackTicket::class.java))
        assertNull(mongo.findById(id, MediaAsset::class.java))
        assertEquals("legacy", mongo.findAll(FeedbackTicket::class.java).single().id)
    }

    @Test
    fun `inconsistent ownership or a missing mount prevents any ticket or file deletion`() {
        val bound = file.copy(createdAt = ticket.createdAt, feedbackTicketId = "ticket")
        mongo.insert(bound)
        mongo.insert(ticket.copy(status = "RESOLVED", closedAt = ticket.createdAt))
        assertThrows(IllegalStateException::class.java) { maintenance.retire("ticket", "ticket", now) }
        val path = Files.write(directory.resolve(file.storagePath), byteArrayOf(1))
        mongo.save(bound.copy(ownerUserId = "different"))
        assertThrows(IllegalStateException::class.java) { maintenance.retire("ticket", "ticket", now) }
        assertEquals("private", mongo.findById("ticket", FeedbackTicket::class.java)!!.content)
        assertEquals("ready", mongo.findById(id, MediaAsset::class.java)!!.status)
        assertTrue(Files.exists(path))
    }

    @Test
    fun `retry only finishes an already retired file and tolerates an earlier byte deletion`() {
        mongo.insert(file.copy(status = "retiring", deletedAt = now))
        assertEquals(1L, maintenance.inspect(now)["retry"])
        maintenance.retire("retry", id, now)
        assertNull(mongo.findById(id, MediaAsset::class.java))
        val replacement = Files.write(directory.resolve(file.storagePath), byteArrayOf(1))
        assertThrows(IllegalStateException::class.java) { maintenance.retire("retry", id, now) }
        assertTrue(Files.exists(replacement))
    }

    @Test
    fun `device details expire independently and merged notifications keep only recent events`() {
        mongo.insert(
            ticket.copy(
                clientInfoConsent = true, clientInfo = FeedbackClientInfo(userAgent = "client"),
                diagnostics = FeedbackDiagnostics(productVersion = "version"), createdAt = now.minus(Duration.ofDays(30)),
            ),
        )
        val event = NotificationEvent("reply", "author", "detail", now)
        mongo.insert(
            Notification(
                "row", "owner", "reply", "title", "reply", "FEEDBACK", "ticket", createdAt = now,
                events = listOf(event.copy(createdAt = now.minus(Duration.ofDays(180))), event), eventCount = 2,
            ),
        )
        assertEquals(0L, maintenance.inspect(now.minusMillis(1))["device"])
        assertEquals(1L, maintenance.inspect(now)["device"])
        maintenance.retire("device", "ticket", now)
        val stored = mongo.findById("ticket", FeedbackTicket::class.java)!!
        assertNull(stored.clientInfo)
        assertNull(stored.diagnostics)
        assertEquals("private", stored.content)
        maintenance.retire("notification", "row", now)
        assertEquals(listOf(event), mongo.findById("row", Notification::class.java)!!.events)
    }
}

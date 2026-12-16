package com.lhs.share.hub.service.notification

import com.lhs.share.hub.repository.NotificationRepository
import com.lhs.share.hub.repository.entity.Notification
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import org.springframework.data.domain.PageImpl
import org.springframework.data.domain.PageRequest

class NotificationServiceTest {
    private val repository = mockk<NotificationRepository>()
    private val events = mockk<NotificationEventService>(relaxed = true)
    private val service = NotificationService(repository, events)

    @Test
    fun `unread pages reuse the filtered total while all pages count unread separately`() {
        val row = Notification("id", "u", "FEEDBACK_REPLY", "title", "body", "FEEDBACK", "ticket")
        val page = PageImpl(listOf(row), PageRequest.of(1, 1), 4L)
        every { repository.findByUserIdAndReadAtIsNullOrderByCreatedAtDesc("u", any(), any()) } returns page
        val unread = service.list("u", page = 2, pageSize = 1, unreadOnly = true)
        assertEquals(4L, unread.total)
        assertEquals(unread.total, unread.unreadCount)
        verify(exactly = 0) { repository.countByUserIdAndReadAtIsNull(any(), any()) }

        every { repository.findByUserIdOrderByCreatedAtDesc("u", any(), any()) } returns page
        every { repository.countByUserIdAndReadAtIsNull("u", any()) } returns 2L
        assertEquals(2L, service.list("u", page = 2, pageSize = 1).unreadCount)
    }

    @Test
    fun `creation publishes only the persisted ID and recipient`() {
        every { repository.save(any<Notification>()) } answers { firstArg<Notification>().copy(id = "saved_id") }
        val saved = service.create("recipient", "FEEDBACK_REPLY", "title", "body", "FEEDBACK", "ticket")
        assertEquals("saved_id", saved.id)
        verify(exactly = 1) { events.publishCreated("recipient", "saved_id") }
    }

    @Test
    fun `failed persistence never publishes`() {
        every { repository.save(any<Notification>()) } throws IllegalStateException("save failed")
        assertThrows(IllegalStateException::class.java) {
            service.create("recipient", "FEEDBACK_REPLY", "title", "body", "FEEDBACK", "ticket")
        }
        verify(exactly = 0) { events.publishCreated(any(), any()) }
    }
}

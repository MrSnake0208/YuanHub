package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.report.request.FeedbackMessageAppendRequest
import com.lhs.share.hub.repository.FeedbackTicketQueryRepository
import com.lhs.share.hub.repository.FeedbackTicketRepository
import com.lhs.share.hub.repository.FeedbackWorkflowEventRepository
import com.lhs.share.hub.repository.entity.FeedbackCategory
import com.lhs.share.hub.repository.entity.FeedbackMessage
import com.lhs.share.hub.repository.entity.FeedbackSpace
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.service.notification.NotificationService
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.bson.Document
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.data.domain.PageRequest
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Query
import java.util.Optional

class FeedbackWorkflowServiceTest {
    private val tickets = mockk<FeedbackTicketRepository>()
    private val query = mockk<FeedbackTicketQueryRepository>()
    private val events = mockk<FeedbackWorkflowEventRepository>(relaxed = true)
    private val access = mockk<FeedbackAccessService>(relaxed = true)
    private val notifications = mockk<NotificationService>(relaxed = true)
    private val categories = mockk<FeedbackCategoryService>()
    private val reports = mockk<FeedbackReportService>()
    private val service = FeedbackWorkflowService(tickets, query, events, access, notifications, categories, reports)

    init {
        every { categories.spaces() } returns listOf(FeedbackSpace("yuanhub", "YuanHub（主站）"))
        every { categories.requireSpace("yuanhub", any()) } returns FeedbackSpace("yuanhub", "YuanHub（主站）")
        every { categories.requireInSpace(any(), "yuanhub") } answers {
            val key = firstArg<String>()
            if (key.trim().uppercase() !in categories.keys()) throw ApiResultException(400, "无效的反馈板块")
            key.trim().uppercase()
        }
        every { categories.list() } returns FeedbackArea.labels.map { (key, label) -> FeedbackCategory(key, label) }
        every { events.save(any()) } answers { firstArg<FeedbackWorkflowEvent>() }
        every { categories.keys() } returns FeedbackArea.all
        every { categories.label(any()) } returns null
    }

    private fun ticket(id: String = "rpt_1") = FeedbackTicket(
        id = id,
        type = "BUG",
        category = "OPERATOR",
        area = "OPERATOR",
        status = "OPEN",
        reporterUserId = "reporter",
        content = "反馈",
        messages = listOf(FeedbackMessage("rpm_1", "REPORTER", "reporter", "反馈")),
    )

    @Test
    fun `旧工单是否待回复由消息决定`() {
        val old = ticket()
        assertEquals(FeedbackArea.OPERATOR, FeedbackWorkflow.area(old))
        assertTrue(FeedbackWorkflow.needsReply(old))
        assertFalse(FeedbackWorkflow.needsReply(old.copy(messages = old.messages + FeedbackMessage("rpm_2", "ADMIN", "admin", "已回复"))))
    }

    @Test
    fun `板块管理员可搁置他人历史工单且保留分工字段`() {
        val old = ticket().copy(operatorAssigneeUserId = "colleague", workflowStage = "PROCESSING")
        var stored = old
        every { tickets.findById("rpt_1") } answers { Optional.of(stored) }
        every { access.canControlTicket("alice", any()) } returns true
        every { query.saveIfUnchanged(any(), any()) } answers { secondArg<FeedbackTicket>().also { stored = it } }

        val parked = service.park("alice", "rpt_1", "UPSTREAM")
        assertEquals("UPSTREAM", parked.parking?.reason)
        assertEquals("alice", parked.parking?.by)
        assertEquals(old, parked.copy(parking = null))
        assertEquals(old, service.unpark("alice", "rpt_1"))
        verify(exactly = 1) { events.save(match { it.action == "PARK" }) }
        verify(exactly = 1) { events.save(match { it.action == "UNPARK" }) }
        verify(exactly = 0) { notifications.create(any(), any(), any(), any(), any(), any(), any()) }
    }

    @Test
    fun `无板块权限不能搁置且有权限时回复失败也不搁置`() {
        val old = ticket().copy(operatorAssigneeUserId = "bob")
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("alice", old) } returns false

        assertEquals(403, assertThrows(ApiResultException::class.java) { service.park("alice", "rpt_1", null) }.statusCode)
        verify(exactly = 0) { query.saveIfUnchanged(any(), any()) }
        every { access.canControlTicket("alice", old) } returns true
        every {
            reports.appendMessage("alice", "rpt_1", FeedbackMessageAppendRequest(content = "请稍等", actorMode = "ADMIN"))
        } throws ApiResultException(409, "回复冲突")

        assertEquals(409, assertThrows(ApiResultException::class.java) { service.park("alice", "rpt_1", null, "请稍等") }.statusCode)
        verify(exactly = 0) { query.saveIfUnchanged(any(), any()) }
        verify(exactly = 0) { events.save(any()) }
    }

    @Test
    fun `管理队列和总数使用相同的搁置筛选且不读取分工字段`() {
        val template = mockk<MongoTemplate>()
        val counts = mutableListOf<Query>()
        val lists = mutableListOf<Query>()
        every { template.count(capture(counts), FeedbackTicket::class.java) } returns 0L
        every { template.find(capture(lists), FeedbackTicket::class.java) } returns emptyList()
        val repository = FeedbackTicketQueryRepository(template)
        val queues = listOf("PENDING", "FOLLOWING", "PARKED", "CLOSED", "ALL", "PENDING")
        queues.forEachIndexed { index, queue ->
            repository.search(
                null, null, null, null, null, null, PageRequest.of(0, 20), queue = queue,
                managementQueue =
                index < queues.lastIndex,
            )
        }

        assertEquals(counts.map { it.queryObject }, lists.map { it.queryObject })
        val filters = counts.map { (it.queryObject["\$and"] as List<*>).filterIsInstance<Document>() }
        filters.take(2).forEach { assertTrue(Document("parking", null) in it) }
        assertTrue(
            Document(
                "\$and",
                listOf(Document("status", "OPEN"), Document("mergedIntoId", null), Document("parking.at", Document("\$ne", null))),
            ) in
                filters[2],
        )
        counts.drop(3).forEach { assertFalse(it.queryObject.toJson().contains("parking")) }
        counts.forEach {
            assertFalse(it.queryObject.toJson().contains("workflowStage"))
            assertFalse(it.queryObject.toJson().contains("operatorAssigneeUserId"))
        }
    }

    @Test
    fun `板块管理员可改类且不改历史负责人与状态`() {
        val old = ticket().copy(
            type = FeedbackType.LEGACY_FEEDBACK,
            category = FeedbackType.BUG,
            workArea = FeedbackArea.OPERATOR,
            workflowStage = "PROCESSING",
            operatorAssigneeUserId = "former-operator",
        )
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("alice", old) } returns true
        every { access.operatorAreas("alice") } returns setOf(FeedbackArea.OPERATOR, FeedbackArea.STAR)
        every { query.saveIfUnchanged(old, any()) } answers { secondArg<FeedbackTicket>() }

        val updated = service.changeArea("alice", "rpt_1", FeedbackArea.STAR, "原板块填错")

        assertEquals(FeedbackType.BUG, updated.type)
        assertEquals(FeedbackArea.STAR, updated.category)
        assertEquals(FeedbackArea.STAR, updated.area)
        assertEquals(FeedbackArea.STAR, updated.workArea)
        assertEquals(old.operatorAssigneeUserId, updated.operatorAssigneeUserId)
        assertEquals(old.workflowStage, updated.workflowStage)
        verify(exactly = 1) { events.save(match { it.action == "CHANGE_AREA" }) }
    }

    @Test
    fun `自定义板块可被管理员用于改类`() {
        val old = ticket().copy(workArea = FeedbackArea.OPERATOR)
        every { categories.keys() } returns FeedbackArea.all + "CUSTOM_TEST"
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("root", old) } returns true
        every { access.operatorAreas("root") } returns FeedbackArea.all + "CUSTOM_TEST"
        every { query.saveIfUnchanged(old, any()) } answers { secondArg<FeedbackTicket>() }

        val updated = service.changeArea("root", "rpt_1", "CUSTOM_TEST", "原板块填错")

        assertEquals("CUSTOM_TEST", FeedbackWorkflow.area(updated))
        assertEquals("CUSTOM_TEST", updated.category)
    }

    @Test
    fun `无运营板块权限不能读取内部处理记录`() {
        val old = ticket().copy(workflowStage = "DEV_HANDOFF", workArea = "STAR")
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canViewTicket("outsider", old) } returns false

        assertEquals(403, assertThrows(ApiResultException::class.java) { service.events("outsider", "rpt_1") }.statusCode)
        verify(exactly = 0) { events.findByTicketIdOrderByCreatedAtAsc(any()) }
    }

    @Test
    fun `阅读仅推进请求对应的用户消息边界`() {
        val old = ticket().copy(
            messages = listOf(
                FeedbackMessage("rpm_old", "REPORTER", "reporter", "旧消息"),
                FeedbackMessage("rpm_new", "REPORTER", "reporter", "新消息"),
            ),
        )
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canViewTicket("alice", old) } returns true
        every { query.advanceTeamRead("rpt_1", 0) } returns old.copy(teamReadReporterIndex = 0)

        service.markRead("alice", "rpt_1", "rpm_old")

        verify(exactly = 1) { query.advanceTeamRead("rpt_1", 0) }
        verify(exactly = 1) { notifications.clearFeedbackReminders("rpt_1", 0) }
    }

    @Test
    fun `无效阅读边界不推进团队游标`() {
        val old = ticket()
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canViewTicket("alice", old) } returns true

        assertEquals(
            400,
            assertThrows(ApiResultException::class.java) {
                service.markRead("alice", "rpt_1", "rpm_missing")
            }.statusCode,
        )
        verify(exactly = 0) { query.advanceTeamRead(any(), any()) }
    }

    @Test
    fun `调整板块必须拥有来源和目标板块权限`() {
        val old = ticket().copy(operatorAssigneeUserId = "former-operator")
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("outsider", old) } returns false
        every { access.canControlTicket("alice", old) } returns true
        every { access.operatorAreas("alice") } returns setOf(FeedbackArea.OPERATOR)

        listOf("outsider", "alice").forEach { actor ->
            assertEquals(
                403,
                assertThrows(ApiResultException::class.java) {
                    service.changeArea(actor, "rpt_1", FeedbackArea.STAR, "调整板块")
                }.statusCode,
            )
        }
        verify(exactly = 0) { query.saveIfUnchanged(any(), any()) }
    }
}

package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.controller.response.user.MaaUserInfo
import com.lhs.share.hub.controller.report.request.FeedbackMessageAppendRequest
import com.lhs.share.hub.repository.FeedbackTicketQueryRepository
import com.lhs.share.hub.repository.FeedbackTicketRepository
import com.lhs.share.hub.repository.FeedbackWorkflowEventRepository
import com.lhs.share.hub.repository.entity.FeedbackCategory
import com.lhs.share.hub.repository.entity.FeedbackMessage
import com.lhs.share.hub.repository.entity.FeedbackSpace
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.service.HubUserInfoService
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
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.CsvSource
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
    private val userInfo = mockk<HubUserInfoService>()
    private val reports = mockk<FeedbackReportService>()
    private val service = FeedbackWorkflowService(tickets, query, events, access, notifications, categories, userInfo, reports)

    init {
        every { categories.spaces() } returns listOf(FeedbackSpace("yuanhub", "YuanHub（主站）"))
        every { categories.requireSpace("yuanhub", any()) } returns FeedbackSpace("yuanhub", "YuanHub（主站）")
        every { categories.requireInSpace(any(), "yuanhub") } answers {
            val key = firstArg<String>()
            if (key.trim().uppercase() !in categories.keys()) throw ApiResultException(400, "无效的反馈板块")
            key.trim().uppercase()
        }
        every { categories.list() } returns FeedbackArea.labels.map { (key, label) -> FeedbackCategory(key, label) }
        every { access.canClaimTicket(any(), any()) } answers { FeedbackWorkflow.area(secondArg()) in access.operatorAreas(firstArg()) }
        every { events.save(any()) } answers { firstArg<FeedbackWorkflowEvent>() }
        every { categories.keys() } returns FeedbackArea.all
        every { categories.label(any()) } returns null
        every { userInfo.get(any()) } returns null
        every { userInfo.get("alice") } returns MaaUserInfo("alice", "小王")
        every { userInfo.get("bob") } returns MaaUserInfo("bob", "小李")
        every { userInfo.get("root") } returns MaaUserInfo("root", "管理员")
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
    fun `旧开放工单未接单且历史消息不制造团队未读`() {
        val old = ticket()
        assertEquals(FeedbackWorkflow.UNASSIGNED, FeedbackWorkflow.stage(old))
        assertEquals(FeedbackArea.OPERATOR, FeedbackWorkflow.area(old))
        assertTrue(FeedbackWorkflow.needsReply(old))
        assertFalse(FeedbackWorkflow.needsReply(old.copy(messages = old.messages + FeedbackMessage("rpm_2", "ADMIN", "admin", "已回复"))))
    }

    @Test
    fun `搁置和取消搁置只更新内部字段并记录事件`() {
        val old = ticket()
        var stored = old
        every { tickets.findById("rpt_1") } answers { Optional.of(stored) }
        every { access.canViewTicket("alice", any()) } returns true
        every { access.canClaimTicket("alice", any()) } returns true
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
    fun `只可查看不能搁置工单且可管理时回复失败也不搁置`() {
        val old = ticket().copy(operatorAssigneeUserId = "bob")
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canViewTicket("alice", old) } returns true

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
    fun `管理队列和总数用相同的搁置筛选且不改变旧队列`() {
        val template = mockk<MongoTemplate>()
        val counts = mutableListOf<Query>()
        val lists = mutableListOf<Query>()
        every { template.count(capture(counts), FeedbackTicket::class.java) } returns 0L
        every { template.find(capture(lists), FeedbackTicket::class.java) } returns emptyList()
        val repository = FeedbackTicketQueryRepository(template)
        val queues = listOf("PENDING", "FOLLOWING", "PARKED", "UNASSIGNED", "CLAIMED", "ALL", "PENDING")
        queues.forEachIndexed { index, queue ->
            repository.search(null, null, null, null, null, null, PageRequest.of(0, 20), queue = queue, managementQueue = index < 6)
        }

        assertEquals(counts.map { it.queryObject }, lists.map { it.queryObject })
        val filters = counts.map { (it.queryObject["\$and"] as List<*>).filterIsInstance<Document>() }
        filters.take(2).forEach { assertTrue(Document("parking", null) in it) }
        assertTrue(
            Document("\$and", listOf(Document("status", "OPEN"), Document("mergedIntoId", null), Document("parking.at", Document("\$ne", null)))) in
                filters[2],
        )
        counts.drop(3).forEach { assertFalse(it.queryObject.toJson().contains("parking")) }
    }

    @Test
    fun `接单使用快照比较且冲突返回 409`() {
        val old = ticket()
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canClaimTicket("alice", old) } returns true
        every { query.saveIfUnchanged(old, any()) } returns null

        val error = assertThrows(ApiResultException::class.java) { service.claim("alice", "rpt_1") }

        assertEquals(409, error.statusCode)
        verify(exactly = 0) { events.save(any()) }
        verify(exactly = 0) { notifications.create(any(), any(), any(), any(), any(), any()) }
    }

    @Test
    fun `接单保存处理中阶段并阻止重复接单`() {
        var stored = ticket().copy(workflowStage = "DEV_HANDOFF")
        every { tickets.findById("rpt_1") } answers { Optional.of(stored) }
        every { access.canClaimTicket("alice", any()) } returns true
        every { query.saveIfUnchanged(any(), any()) } answers { secondArg<FeedbackTicket>().also { stored = it } }

        val claimed = service.claim("alice", "rpt_1")

        assertEquals(FeedbackWorkflow.PROCESSING, claimed.workflowStage)
        assertEquals("alice", claimed.operatorAssigneeUserId)
        assertEquals(409, assertThrows(ApiResultException::class.java) { service.claim("alice", "rpt_1") }.statusCode)
        verify(exactly = 1) { query.saveIfUnchanged(any(), any()) }
    }

    @Test
    fun `管理员改类同步用户分类并保留旧工单的反馈类型`() {
        val old = ticket().copy(
            type = FeedbackType.LEGACY_FEEDBACK,
            category = FeedbackType.BUG,
            workArea = FeedbackArea.OPERATOR,
            workflowStage = FeedbackWorkflow.PROCESSING,
            operatorAssigneeUserId = "alice",
        )
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("alice", old) } returns true
        every { access.operatorAreas("alice") } returns setOf(FeedbackArea.STAR)
        every { query.saveIfUnchanged(old, any()) } answers { secondArg<FeedbackTicket>() }

        val updated = service.changeArea("alice", "rpt_1", FeedbackArea.STAR, "原板块填错")

        assertEquals(FeedbackType.BUG, updated.type)
        assertEquals(FeedbackArea.STAR, updated.category)
        assertEquals(FeedbackArea.STAR, updated.area)
        assertEquals(FeedbackArea.STAR, updated.workArea)
        verify(exactly = 1) { events.save(match { it.action == "CHANGE_AREA" }) }
    }

    @Test
    fun `自定义板块可被管理员用于改类`() {
        val old = ticket().copy(workArea = FeedbackArea.OPERATOR)
        every { categories.keys() } returns FeedbackArea.all + "CUSTOM_TEST"
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.canControlTicket("root", old) } returns true
        every { access.operatorUserIds("CUSTOM_TEST") } returns emptySet()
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

    @ParameterizedTest
    @CsvSource("alice,小王转交了,2", "bob,小李接手了,2", "root,管理员转交了,3")
    fun `转交和接手向交接双方及操作人发送当次关系和摘要`(actor: String, action: String, count: Int) {
        val old = ticket().copy(
            workflowStage = "DEV_HANDOFF",
            operatorAssigneeUserId = "alice",
            title = "签到问题",
            content = "奖励未到账",
        )
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.operatorAreas("bob") } returns setOf(FeedbackArea.OPERATOR)
        every { access.canControlTicket(actor, old) } returns (actor != "bob")
        every { query.saveIfUnchanged(old, any()) } answers { secondArg<FeedbackTicket>() }

        service.assign(actor, "rpt_1", "bob", "请核查奖励")

        val title = "$action「签到问题」（小王 → 小李）"
        val body = "反馈摘要：奖励未到账\n交接说明：请核查奖励"
        for (recipient in setOf("alice", "bob", actor)) {
            verify(exactly = 1) { notifications.create(recipient, "FEEDBACK_ASSIGNED", title, body, "FEEDBACK", "rpt_1") }
        }
        verify(exactly = count) { notifications.create(any(), any(), any(), any(), any(), any()) }
        verify { events.save(match { it.note == "$title\n请核查奖励" && it.actorUserId == actor }) }
    }

    @Test
    fun `旧反馈无标题和目标昵称时保留正文摘要及用户标识`() {
        val old = ticket().copy(
            workflowStage = FeedbackWorkflow.PROCESSING,
            operatorAssigneeUserId = "alice",
            content = "奖励未到账",
        )
        every { tickets.findById("rpt_1") } returns Optional.of(old)
        every { access.operatorAreas("unknown") } returns setOf(FeedbackArea.OPERATOR)
        every { access.canControlTicket("alice", old) } returns true
        every { query.saveIfUnchanged(old, any()) } answers { secondArg<FeedbackTicket>() }

        service.assign("alice", "rpt_1", "unknown", "核查")

        verify {
            notifications.create(
                "unknown",
                "FEEDBACK_ASSIGNED",
                "小王转交了「奖励未到账」（小王 → unknown）",
                "反馈摘要：奖励未到账\n交接说明：核查",
                "FEEDBACK",
                "rpt_1",
            )
        }
    }
}

package com.lhs.share.hub.service.report

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.report.request.FeedbackMessageAppendRequest
import com.lhs.share.hub.controller.report.request.FeedbackStatusUpdateRequest
import com.lhs.share.hub.repository.AdminRoleBindingRepository
import com.lhs.share.hub.repository.FeedbackAccessGrantRepository
import com.lhs.share.hub.repository.FeedbackCategoryCatalogRepository
import com.lhs.share.hub.repository.FeedbackTicketQueryRepository
import com.lhs.share.hub.repository.FeedbackTicketRepository
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.AdminRoleBinding
import com.lhs.share.hub.repository.entity.FeedbackAccessGrant
import com.lhs.share.hub.repository.entity.FeedbackCategory
import com.lhs.share.hub.repository.entity.FeedbackCategoryCatalog
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.service.UserService
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.data.domain.PageImpl
import java.util.Optional

class FeedbackCategoryAuthorizationTest {
    private val catalogRepository = mockk<FeedbackCategoryCatalogRepository>()
    private val categories = FeedbackCategoryService(catalogRepository)
    private val grants = mockk<FeedbackAccessGrantRepository>()
    private val roles = mockk<AdminRoleBindingRepository>()
    private val users = mockk<UserService>()
    private val authorization = AdminAuthorizationService(roles, grants, users, categories)
    private val tickets = mockk<FeedbackTicketRepository>()
    private val queries = mockk<FeedbackTicketQueryRepository>(relaxed = true)
    private val access =
        FeedbackAccessService(
            grants,
            users,
            authorization,
            mockk(
                relaxed = true,
            ),
            categories,
        )
    private val reports =
        FeedbackReportService(
            tickets, queries, access, mockk(),
            mockk(
                relaxed = true,
            ),
            mockk(relaxed = true), ShareProperties(), mockk(relaxed = true), categories,
        )
    private val workflow =
        FeedbackWorkflowService(tickets, queries, mockk(relaxed = true), access, mockk(relaxed = true), categories, reports)
    private val a =
        FeedbackTicket(
            id = "a",
            type = "BUG",
            category = "CUSTOM_A",
            area = "CUSTOM_A",
            workArea = "CUSTOM_A",
            reporterUserId = "reporter",
            content = "private A",
        )
    private val b = a.copy(id = "b", category = "CUSTOM_B", area = "CUSTOM_B", workArea = "CUSTOM_B")

    init {
        every { catalogRepository.findById("feedback") } returns Optional.of(
            FeedbackCategoryCatalog(
                categories = FeedbackArea.labels.map { (key, label) -> FeedbackCategory(key, label) } +
                    listOf(
                        FeedbackCategory("CUSTOM_A", "板块 A"),
                        FeedbackCategory("CUSTOM_B", "板块 B"),
                    ),
            ),
        )
        every { users.get(any()) } returns mockk { every { activated } returns true }
        every { roles.findById(any()) } returns Optional.empty()
        every { roles.findById("root") } returns
            Optional.of(
                AdminRoleBinding(
                    userId = "root",
                    roles = setOf(AdminRole.SUPER_ADMIN),
                    grantedBy = "root",
                    grantedAt = java.time.Instant.EPOCH,
                    updatedBy = "root",
                    updatedAt = java.time.Instant.EPOCH,
                ),
            )
        every { grants.findById(any()) } returns Optional.empty()
        every { grants.findById("a-admin") } returns
            Optional.of(
                FeedbackAccessGrant(
                    "a-admin",
                    feedbackRoles = setOf("OPERATOR"),
                    operatorAreas = setOf("CUSTOM_A", "RETIRED"),
                    updatedBy = "root",
                ),
            )
        every { tickets.findById("a") } returns Optional.of(a)
        every { tickets.findById("b") } returns Optional.of(b)
    }

    @Test
    fun `运营只能管理授权板块，超级管理员可跨板块处理`() {
        assertEquals(setOf("CUSTOM_A"), access.operatorCatalogAreas("a-admin"))
        assertTrue(access.canViewTicket("a-admin", a))
        assertTrue(access.canControlTicket("a-admin", a))
        assertFalse(access.canViewTicket("a-admin", b))
        assertFalse(access.canControlTicket("a-admin", b))
        assertFalse(access.canControlTicket("a-admin", b.copy(operatorAssigneeUserId = "a-admin")))
        assertTrue(access.canViewTicket("root", b))
    }

    @Test
    fun `改工单编号不能越权读取附件消息或写入状态及内部流转`() {
        val denied: List<() -> Any?> = listOf(
            { reports.getById("a-admin", "b", adminMode = true) },
            { reports.getAttachment("a-admin", "b", "media-b") },
            { reports.appendMessage("a-admin", "b", FeedbackMessageAppendRequest(content = "reply", actorMode = "ADMIN")) },
            {
                reports.updateStatus(
                    "a-admin",
                    "b",
                    FeedbackStatusUpdateRequest(status = "DISMISSED", actorMode = "ADMIN", reason = "test"),
                )
            },
            { workflow.park("a-admin", "b", null) },
            { workflow.changeArea("a-admin", "b", "CUSTOM_A", "调整板块") },
            { workflow.events("a-admin", "b") },
            { workflow.markRead("a-admin", "b", "message") },
        )
        denied.forEach { operation -> assertEquals(403, assertThrows(ApiResultException::class.java) { operation() }.statusCode) }
        verify(exactly = 0) { queries.saveIfUnchanged(any(), any()) }
        verify(exactly = 0) { queries.advanceTeamRead(any(), any()) }
    }

    @Test
    fun `无岗位不能处理工单，调整板块需要目标板块授权`() {
        assertFalse(access.canViewTicket("outsider", a))
        assertFalse(access.canControlTicket("outsider", a.copy(operatorAssigneeUserId = "outsider")))
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                workflow.changeArea("a-admin", "a", "CUSTOM_B", "调整板块")
            }.statusCode,
        )
        verify(exactly = 0) { queries.saveIfUnchanged(any(), any()) }
    }

    @Test
    fun `队列分页和计数按授权板块查询且拒绝未授权板块筛选`() {
        every { queries.search(any(), any(), any(), any(), any(), any(), any(), any(), any(), any()) } returns
            PageImpl(emptyList())
        reports.list("a-admin", 1, 1, null, null, null, null, false, null, "secret", "updatedAt", "desc", "ALL")
        val knownAreas = categories.keys()
        verify {
            queries.search(
                null, null, null, null, null, "secret", any(),
                setOf("CUSTOM_A"), "ALL", knownAreas,
            )
        }
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                reports.list("a-admin", 1, 1, null, null, "CUSTOM_B", null, false, null, null, "updatedAt", "desc", "ALL")
            }.statusCode,
        )
    }
}

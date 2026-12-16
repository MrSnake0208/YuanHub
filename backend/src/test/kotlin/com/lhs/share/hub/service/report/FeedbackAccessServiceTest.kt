package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.controller.response.user.MaaUserInfo
import com.lhs.share.hub.controller.report.request.FeedbackAccessUpdateRequest
import com.lhs.share.hub.repository.FeedbackAccessGrantRepository
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.FeedbackAccessGrant
import com.lhs.share.hub.repository.entity.FeedbackCategory
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.UserService
import io.mockk.every
import io.mockk.mockk
import io.mockk.slot
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.springframework.data.domain.PageImpl
import java.util.Optional

class FeedbackAccessServiceTest {
    private val repository = mockk<FeedbackAccessGrantRepository>()
    private val userService = mockk<UserService>()
    private val authorizationService = mockk<AdminAuthorizationService>()
    private val auditService = mockk<AdminAuditService>(relaxed = true)
    private val categories = mockk<FeedbackCategoryService>()
    private val service =
        FeedbackAccessService(
            repository,
            userService,
            authorizationService,
            auditService,
            categories,
        )

    init {
        every { authorizationService.hasPermission(any(), AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } answers {
            firstArg<String>() == "root"
        }
        every { authorizationService.ownerAreasFor(any()) } returns emptySet()
        every { authorizationService.ownerAreasFor("lead") } returns setOf("YUANASSIST")
        every { authorizationService.hasRole(any(), AdminRole.SUPER_ADMIN) } answers { firstArg<String>() == "root" }

        every { authorizationService.invalidateGrant(any()) } returns Unit
        every { authorizationService.operatorAreasFor(any()) } returns emptySet()
        every { categories.list() } returns FeedbackArea.labels.map { (key, label) -> FeedbackCategory(key, label) }
        every { categories.keys() } returns FeedbackArea.all
        every { categories.requireValid(any()) } answers { FeedbackArea.requireValid(firstArg()) }
    }

    @Test
    fun `用户与管理员获取同一反馈板块目录`() {
        every { authorizationService.hasRole("user", AdminRole.SUPER_ADMIN) } returns false
        every { repository.findById("user") } returns Optional.empty()
        every { authorizationService.manageableAreasFor("user") } returns emptySet()
        every { authorizationService.feedbackRolesFor("user") } returns emptySet()
        every { authorizationService.operatorAreasFor("user") } returns emptySet()

        val current = service.current("user")
        assertEquals(current.availableAreas, current.availableWorkAreas)
        assertTrue(current.availableAreas.any { it.key == FeedbackArea.STAR && it.label == "星石" })
        assertTrue(current.availableAreas.any { it.key == FeedbackArea.MAAYUAN && it.label == "麻圆" })
        assertEquals(1, current.availableAreas.count { it.key == FeedbackArea.CALENDAR && it.label == "活动日历" })
        assertTrue(current.operatorAreas.isEmpty())
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `排序必须有配置权限且只审计实际顺序变更`() {
        val before = listOf(FeedbackCategory("CALENDAR", "日历", hidden = true), FeedbackCategory("OTHER", "其他"))
        val after = before.reversed()
        val expectedKeys = before.map { it.key }
        val keys = after.map { it.key }
        every { authorizationService.requirePermission("manager", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } throws
            ApiResultException(403, "权限不足")
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                service.reorderCategories("manager", keys, expectedKeys)
            }.statusCode,
        )
        verify(exactly = 0) { categories.reorder(any(), any()) }
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { categories.reorder(keys, expectedKeys) } returns (before to after)
        val response = service.reorderCategories("root", keys, expectedKeys)
        assertEquals(keys, response.map { it.key })
        assertTrue(response.last().hidden)
        verify(exactly = 1) {
            auditService.record(
                match<AdminAuditLog> {
                    it.action == AdminAuditAction.FEEDBACK_CATEGORY_REORDERED && it.actorUserId == "root" &&
                        it.before?.feedbackCategoryOrder == listOf("日历", "其他") &&
                        it.after?.feedbackCategoryOrder == listOf("其他", "日历")
                },
            )
        }
        every { categories.reorder(keys, keys) } returns (after to after)
        service.reorderCategories("root", keys, keys)
        every { categories.reorder(keys, expectedKeys) } throws ApiResultException(409, "目录已更新")
        assertEquals(409, assertThrows(ApiResultException::class.java) { service.reorderCategories("root", keys, expectedKeys) }.statusCode)
        verify(exactly = 1) { auditService.record(any()) }
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `目录排序在用户与工作台选项中保留且隐藏项仅留完整目录`() {
        val ordered = listOf(
            FeedbackCategory("OTHER", "其他"),
            FeedbackCategory("CALENDAR", "日历", hidden = true),
            FeedbackCategory("STAR", "星石"),
        )
        every { categories.list() } returns ordered
        every { authorizationService.hasRole("user", AdminRole.SUPER_ADMIN) } returns false
        every { repository.findById("user") } returns Optional.empty()
        every { authorizationService.manageableAreasFor("user") } returns emptySet()
        every { authorizationService.feedbackRolesFor("user") } returns emptySet()
        val current = service.current("user")
        assertEquals(ordered.map { it.key }, current.categoryCatalog.map { it.key })
        assertEquals(listOf("OTHER", "STAR"), current.availableCategories.map { it.key })
        assertEquals(current.availableCategories, current.availableWorkAreas)
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `隐藏目录只影响可选项不移除既有授权或历史目录`() {
        val hidden = FeedbackCategory("CUSTOM_HIDDEN", "历史板块", hidden = true)
        every { categories.list() } returns listOf(hidden)
        every { authorizationService.hasRole("user", AdminRole.SUPER_ADMIN) } returns false
        every { repository.findById("user") } returns
            Optional.of(FeedbackAccessGrant(userId = "user", receiveAreas = setOf(hidden.key), updatedBy = "root"))
        every { authorizationService.manageableAreasFor("user") } returns setOf(hidden.key)
        every { authorizationService.feedbackRolesFor("user") } returns setOf("OPERATOR")
        every { authorizationService.operatorAreasFor("user") } returns setOf(hidden.key)

        val current = service.current("user")
        assertTrue(current.availableCategories.isEmpty())
        assertTrue(current.availableAreas.isEmpty())
        assertTrue(current.availableWorkAreas.isEmpty())
        assertEquals(hidden.key, current.categoryCatalog.single().key)
        assertTrue(current.categoryCatalog.single().hidden)
        assertEquals(setOf(hidden.key), current.operatorAreas)
        assertEquals(setOf(hidden.key), current.receiveAreas)
        assertEquals(setOf(hidden.key), current.manageAreas)
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `隐藏和恢复沿用板块管理权限并审计前后状态`() {
        every { authorizationService.requirePermission("manager", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } throws
            ApiResultException(403, "权限不足")
        assertEquals(403, assertThrows(ApiResultException::class.java) { service.setCategoryHidden("manager", "STAR", true) }.statusCode)
        verify(exactly = 0) { categories.setHidden(any(), any()) }
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        for (hidden in listOf(true, false)) {
            val before = FeedbackCategory("STAR", "星石", hidden = !hidden)
            val after = before.copy(hidden = hidden)
            every { categories.setHidden("STAR", hidden) } returns (before to after)
            assertEquals(hidden, service.setCategoryHidden("root", "STAR", hidden).hidden)
            verify {
                auditService.record(
                    match<AdminAuditLog> {
                        it.action == AdminAuditAction.FEEDBACK_CATEGORY_VISIBILITY_UPDATED &&
                            it.before?.feedbackCategoryHidden == !hidden && it.after?.feedbackCategoryHidden == hidden
                    },
                )
            }
        }
        val unchanged = FeedbackCategory("STAR", "星石")
        every { categories.setHidden("STAR", false) } returns (unchanged to unchanged)
        service.setCategoryHidden("root", "STAR", false)
        verify(exactly = 2) { auditService.record(any()) }
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `有板块授权即可控制历史上属于其他人的工单，越权仍拒绝`() {
        val ticket = FeedbackTicket(id = "rpt_cal", type = "EXPERIENCE", category = "CALENDAR", reporterUserId = "reporter", content = "测试")
        every { authorizationService.operatorAreasFor("operator") } returns setOf(FeedbackArea.CALENDAR)
        every { authorizationService.operatorAreasFor("other") } returns setOf(FeedbackArea.OPERATOR)
        every { authorizationService.hasRole(any(), AdminRole.SUPER_ADMIN) } returns false

        assertEquals(FeedbackArea.CALENDAR, FeedbackWorkflow.area(ticket))
        assertTrue(service.canControlTicket("operator", ticket))
        val claimed = ticket.copy(operatorAssigneeUserId = "colleague", workflowStage = "PROCESSING")
        assertTrue(service.canViewTicket("operator", claimed))
        assertTrue(service.canControlTicket("operator", claimed))
        assertFalse(service.canViewTicket("other", claimed))
        assertFalse(service.canViewTicket("other", ticket))
        assertFalse(service.canControlTicket("other", ticket.copy(operatorAssigneeUserId = "other")))
        assertTrue(service.canControlTicket("operator", ticket.copy(operatorAssigneeUserId = "operator")))
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `新增板块只允许超级管理员且写入审计`() {
        every { authorizationService.requirePermission("manager", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } throws
            ApiResultException(403, "权限不足")
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                service.createCategory("manager", "新板块")
            }.statusCode,
        )
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                service.renameCategory("manager", "CUSTOM_TEST", "新名称")
            }.statusCode,
        )
        verify(exactly = 0) { categories.create(any()) }
        verify(exactly = 0) { categories.rename(any(), any()) }

        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { categories.create("新板块") } returns FeedbackCategory("CUSTOM_TEST", "新板块")
        assertEquals("CUSTOM_TEST", service.createCategory("root", "新板块").key)
        verify {
            auditService.record(
                match {
                    it.action == AdminAuditAction.FEEDBACK_CATEGORY_CREATED &&
                        it.after?.feedbackCategoryLabel == "新板块"
                },
            )
        }

        every { categories.rename("CUSTOM_TEST", "新名称") } returns
            (FeedbackCategory("CUSTOM_TEST", "新板块") to FeedbackCategory("CUSTOM_TEST", "新名称"))
        assertEquals("新名称", service.renameCategory("root", "CUSTOM_TEST", "新名称").label)
        verify {
            auditService.record(
                match {
                    it.action == AdminAuditAction.FEEDBACK_CATEGORY_RENAMED &&
                        it.before?.feedbackCategoryLabel == "新板块" && it.after?.feedbackCategoryLabel == "新名称"
                },
            )
        }
    }

    @Test
    fun `旧管理授权不自动授予新岗位`() {
        every { authorizationService.hasRole("legacy", AdminRole.SUPER_ADMIN) } returns false
        every { authorizationService.operatorAreasFor("legacy") } returns emptySet()
        val ticket = FeedbackTicket(id = "rpt_1", type = "BUG", category = "OPERATOR", reporterUserId = "reporter", content = "反馈")

        assertFalse(service.canViewTicket("legacy", ticket))
        assertFalse(service.canControlTicket("legacy", ticket))
    }

    @Test
    fun `反馈模块管理员只能查看和管理 manageAreas`() {
        every { authorizationService.canReadFeedback("manager", FeedbackArea.INVENTORY) } returns false
        every { authorizationService.canReadFeedback("manager", FeedbackArea.OPERATOR) } returns true
        every { authorizationService.canManageFeedback("manager", FeedbackArea.OPERATOR) } returns true
        every { authorizationService.canManageFeedback("manager", FeedbackArea.INVENTORY) } returns false
        every { authorizationService.manageableAreasFor("manager") } returns setOf(FeedbackArea.OPERATOR)

        assertFalse(service.canView("manager", FeedbackArea.INVENTORY))
        assertTrue(service.canView("manager", FeedbackArea.OPERATOR))
        assertTrue(service.canManage("manager", FeedbackArea.OPERATOR))
        assertFalse(service.canManage("manager", FeedbackArea.INVENTORY))
        assertEquals(setOf(FeedbackArea.OPERATOR), service.manageableAreas("manager"))
    }

    @Test
    fun `超级管理员可以管理全部模块`() {
        every { authorizationService.canManageFeedback("root", FeedbackArea.LEDGER) } returns true
        every { authorizationService.manageableAreasFor("root") } returns FeedbackArea.all

        assertTrue(service.canManage("root", FeedbackArea.LEDGER))
        assertEquals(FeedbackArea.all, service.manageableAreas("root"))
        every { authorizationService.hasRole("root", AdminRole.SUPER_ADMIN) } returns true
        val ticket = FeedbackTicket(id = "unowned", type = "BUG", workArea = "LEDGER", reporterUserId = "player", content = "反馈")
        assertTrue(service.canViewTicket("root", ticket))
        assertTrue(service.canControlTicket("root", ticket))
    }

    @Test
    fun `用户反馈通知接收者使用 manageAreas 管理者集合`() {
        every { authorizationService.managerUserIdsFor(FeedbackArea.OPERATOR) } returns setOf("manager", "root")

        assertEquals(
            setOf("manager", "root"),
            service.managerUserIds(FeedbackArea.OPERATOR),
        )
        verify { authorizationService.managerUserIdsFor(FeedbackArea.OPERATOR) }
    }

    @Test
    fun `新反馈通知排除未激活和不存在用户且保留独立接收授权`() {
        every { repository.findByOperatorAreasContaining(FeedbackArea.OPERATOR) } returns listOf(
            FeedbackAccessGrant("original", feedbackRoles = setOf("OPERATOR"), operatorAreas = setOf("OPERATOR"), updatedBy = "root"),
            FeedbackAccessGrant(
                "muted",
                feedbackRoles = setOf("OPERATOR"),
                operatorAreas = setOf("OPERATOR"),
                mutedOperatorNoticeAreas = setOf("OPERATOR"),
                updatedBy = "lead",
            ),
        )
        every { userService.get("original") } returns MaaUserInfo("original", "运营", true)
        every { repository.findByReceiveAreasContaining(FeedbackArea.OPERATOR) } returns listOf(
            FeedbackAccessGrant(userId = "receiver", receiveAreas = setOf(FeedbackArea.OPERATOR), updatedBy = "root"),
            FeedbackAccessGrant(userId = "disabled", receiveAreas = setOf(FeedbackArea.OPERATOR), updatedBy = "root"),
            FeedbackAccessGrant(userId = "missing", receiveAreas = setOf(FeedbackArea.OPERATOR), updatedBy = "root"),
        )
        every { userService.get("receiver") } returns MaaUserInfo("receiver", "接收者", activated = true)
        every { userService.get("disabled") } returns MaaUserInfo("disabled", "未激活", activated = false)
        every { userService.get("missing") } returns null

        assertEquals(setOf("receiver", "original"), service.receiverUserIds(FeedbackArea.OPERATOR))
        verify(exactly = 0) { authorizationService.canManageFeedback(any(), any()) }
    }

    @Test
    fun `追加消息接收者包含当前板块所有已激活运营和超级管理员`() {
        val ticket =
            FeedbackTicket(
                id = "rpt_1",
                type = "BUG",
                category = "OPERATOR",
                workArea = "STAR",
                workflowStage = "PROCESSING",
                operatorAssigneeUserId = "owner",
                reporterUserId = "reporter",
                content = "反馈",
            )
        every { authorizationService.superAdminUserIds() } returns setOf("root")
        every { repository.findByOperatorAreasContaining("STAR") } returns listOf(
            FeedbackAccessGrant(userId = "owner", feedbackRoles = setOf("OPERATOR"), operatorAreas = setOf("STAR"), updatedBy = "root"),
            FeedbackAccessGrant(userId = "active", feedbackRoles = setOf("OPERATOR"), operatorAreas = setOf("STAR"), updatedBy = "root"),
            FeedbackAccessGrant(userId = "disabled", feedbackRoles = setOf("OPERATOR"), operatorAreas = setOf("STAR"), updatedBy = "root"),
            FeedbackAccessGrant(
                userId = "no-role",
                feedbackRoles = emptySet(),
                operatorAreas = setOf("STAR"),
                updatedBy = "root",
            ),
        )
        every { repository.findByOwnerAreasContaining("STAR") } returns listOf(
            FeedbackAccessGrant("lead", ownerAreas = setOf("STAR"), updatedBy = "root"),
        )
        every { userService.get("lead") } returns MaaUserInfo("lead", "分类负责人", activated = true)
        every { userService.get("owner") } returns MaaUserInfo("owner", "原负责人", activated = true)
        every { userService.get("active") } returns MaaUserInfo("active", "新负责人", activated = true)
        every { userService.get("disabled") } returns MaaUserInfo("disabled", "已停用", activated = false)
        every { userService.get("root") } returns MaaUserInfo("root", "超级管理员", activated = true)

        assertEquals(setOf("owner", "active", "lead", "root"), service.ticketOperatorUserIds(ticket))
    }

    @Test
    fun `更新授权分别保存接收与管理模块`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.getRequired("manager") } returns MaaUserInfo("manager", "处理人", activated = true)
        every { userService.get("manager") } returns MaaUserInfo("manager", "处理人", activated = true)
        every { repository.findById("manager") } returns Optional.empty()
        every { repository.save(any()) } answers { firstArg() }

        val response = service.updateGrant(
            "root",
            "manager",
            FeedbackAccessUpdateRequest(
                receiveAreas = setOf(FeedbackArea.INVENTORY),
                manageAreas = setOf(FeedbackArea.OPERATOR),
            ),
        )

        assertEquals(setOf(FeedbackArea.INVENTORY), response.receiveAreas)
        assertEquals(setOf(FeedbackArea.OPERATOR), response.manageAreas)
        verify {
            auditService.record(
                match<AdminAuditLog> {
                    it.action == AdminAuditAction.FEEDBACK_ACCESS_UPDATED &&
                        it.targetUserId == "manager" &&
                        it.before == null &&
                        it.after?.manageAreas == setOf(FeedbackArea.OPERATOR)
                },
            )
        }
    }

    @Test
    fun `撤销板块授权后旧负责人也不能控制工单`() {
        val ticket = FeedbackTicket(
            id = "rpt_1",
            type = "BUG",
            workArea = "STAR",
            reporterUserId = "player",
            content = "反馈",
            operatorAssigneeUserId = "manager",
        )
        every { authorizationService.hasRole("manager", AdminRole.SUPER_ADMIN) } returns false
        every { authorizationService.operatorAreasFor("manager") } returnsMany listOf(setOf("STAR"), emptySet())

        assertTrue(service.canControlTicket("manager", ticket))
        assertFalse(service.canControlTicket("manager", ticket))
    }

    @Test
    fun `迁移前编辑旧程序账号不能覆盖待转换的板块`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.getRequired("legacy") } returns MaaUserInfo("legacy", "旧账号", activated = true)
        every { repository.findById("legacy") } returns Optional.of(
            FeedbackAccessGrant("legacy", feedbackRoles = setOf("DEVELOPER"), updatedBy = "root"),
        )
        val error = assertThrows(ApiResultException::class.java) {
            service.updateGrant("root", "legacy", FeedbackAccessUpdateRequest())
        }
        assertEquals(409, error.statusCode)
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `更新授权拒绝未知模块`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.getRequired("manager") } returns MaaUserInfo("manager", "处理人", activated = true)
        every { repository.findById("manager") } returns Optional.empty()

        assertThrows(ApiResultException::class.java) {
            service.updateGrant(
                "root",
                "manager",
                FeedbackAccessUpdateRequest(receiveAreas = setOf("UNKNOWN")),
            )
        }
    }

    @Test
    fun `超级管理员可按用户名或邮箱搜索已激活候选`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.findFeedbackAccessUserByEmail("alice+@example.com") } returns null
        every { userService.searchFeedbackAccessUsers(any(), any()) } returns PageImpl(
            listOf(
                MaaUser(
                    userId = "user-1",
                    userName = "alice",
                    email = "alice@example.com",
                    password = "unused",
                    status = 1,
                ),
            ),
        )

        val candidates = service.searchUserCandidates("root", "alice+@example.com", 1, 10)

        assertEquals(1, candidates.size)
        assertEquals("alice@example.com", candidates.single().email)
        assertTrue(candidates.single().activated)
    }

    @Test
    fun `完整邮箱优先精确匹配并忽略大小写且支持管理员账号`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.findFeedbackAccessUserByEmail("OWNER@EXAMPLE.COM") } returns MaaUser(
            userId = "user-1",
            userName = "yangpeide",
            email = "owner@example.com",
            password = "unused",
            status = 2,
        )

        val candidates = service.searchUserCandidates("root", " OWNER@EXAMPLE.COM ", 1, 10)

        assertEquals("yangpeide", candidates.single().userName)
        assertTrue(candidates.single().activated)
        verify(exactly = 0) { userService.searchFeedbackAccessUsers(any(), any()) }
    }

    @Test
    fun `候选搜索拒绝空关键词和非法分页`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit

        assertThrows(ApiResultException::class.java) {
            service.searchUserCandidates("root", "   ", 1, 10)
        }
        assertThrows(ApiResultException::class.java) {
            service.searchUserCandidates("root", "alice", 0, 10)
        }
        assertThrows(ApiResultException::class.java) {
            service.searchUserCandidates("root", "alice", 1, 11)
        }
    }

    @Test
    fun `更新授权拒绝未激活用户`() {
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { userService.getRequired("disabled") } returns MaaUserInfo("disabled", "已禁用")

        assertThrows(ApiResultException::class.java) {
            service.updateGrant(
                "root",
                "disabled",
                FeedbackAccessUpdateRequest(receiveAreas = setOf(FeedbackArea.OPERATOR)),
            )
        }
    }

    @Test
    fun `删除反馈授权记录删除前快照审计`() {
        val grant = FeedbackAccessGrant(
            userId = "manager",
            receiveAreas = setOf(FeedbackArea.INVENTORY),
            manageAreas = setOf(FeedbackArea.OPERATOR),
            updatedBy = "root",
        )
        every { authorizationService.requirePermission("root", AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE) } returns Unit
        every { repository.findById("manager") } returns Optional.of(grant)
        every { repository.deleteById("manager") } returns Unit

        service.deleteGrant("root", "manager")

        verify { repository.deleteById("manager") }
        verify {
            auditService.record(
                match<AdminAuditLog> {
                    it.action == AdminAuditAction.FEEDBACK_ACCESS_DELETED &&
                        it.before?.receiveAreas == setOf(FeedbackArea.INVENTORY) &&
                        it.after == null
                },
            )
        }
    }

    private val memberRequest = FeedbackAccessUpdateRequest(
        scopeAreas = setOf("YUANASSIST"),
        operatorAreas = setOf("YUANASSIST"),
        receiveCategories = emptySet(),
        expectedRevision = "legacy",
    )

    @Test
    fun `负责人不能越权授予处理通知负责人或兼容岗位`() {
        val forbidden = listOf(
            memberRequest.copy(scopeAreas = setOf("STAR")),
            memberRequest.copy(operatorAreas = setOf("STAR")),
            memberRequest.copy(receiveCategories = setOf("STAR")),
            memberRequest.copy(receiveAreas = setOf("STAR")),
            memberRequest.copy(ownerAreas = emptySet()),
            memberRequest.copy(ownerAreas = setOf("YUANASSIST")),
            memberRequest.copy(manageCategories = setOf("YUANASSIST")),
            memberRequest.copy(feedbackRoles = setOf("OPERATOR")),
            memberRequest.copy(scopeAreas = null),
        )
        every { userService.getRequired("target") } returns MaaUserInfo("target", "成员", true)
        every { repository.findById("target") } returns Optional.of(
            FeedbackAccessGrant("target", receiveAreas = setOf("YUANASSIST"), updatedBy = "root"),
        )
        for (request in forbidden) {
            assertEquals(403, assertThrows(ApiResultException::class.java) { service.updateGrant("lead", "target", request) }.statusCode)
        }
        for (target in listOf("root", "lead")) {
            assertEquals(
                403,
                assertThrows(ApiResultException::class.java) {
                    service.updateGrant("lead", target, memberRequest)
                }.statusCode,
            )
        }
        verify(exactly = 0) { repository.save(any()) }
        verify(exactly = 0) { auditService.record(any()) }
    }

    @Test
    fun `负责人编辑保留其他分类并只返回自己范围的记录`() {
        val before = FeedbackAccessGrant(
            "target",
            receiveAreas = setOf("STAR", "YUANASSIST"),
            manageAreas = setOf("UI"),
            feedbackRoles = setOf("OPERATOR"),
            operatorAreas = setOf("STAR"),
            ownerAreas = setOf("OTHER"),
            updatedBy = "root",
        )
        val saved = slot<FeedbackAccessGrant>()
        every { repository.findById("target") } returns Optional.of(before)
        every { repository.findInAreas(setOf("YUANASSIST")) } returns listOf(before)
        every { repository.save(capture(saved)) } answers { firstArg() }
        every { userService.getRequired("target") } returns MaaUserInfo("target", "成员", true)
        every { userService.get("target") } returns MaaUserInfo("target", "成员", true)

        val listed = service.listGrants("lead").single()
        assertEquals(setOf("YUANASSIST"), listed.receiveAreas)
        assertTrue(listed.manageAreas.isEmpty() && listed.operatorAreas.isEmpty())
        assertTrue(listed.ownerAreas.isEmpty() && listed.feedbackRoles.isEmpty())
        assertNull(listed.updatedBy)
        val response = service.updateGrant("lead", "target", memberRequest)
        assertEquals(setOf("YUANASSIST"), response.operatorAreas)
        assertEquals(setOf("STAR", "YUANASSIST"), saved.captured.operatorAreas)
        assertEquals(setOf("STAR"), saved.captured.receiveAreas)
        assertEquals(before.ownerAreas, saved.captured.ownerAreas)
        assertEquals(before.manageAreas, saved.captured.manageAreas)
        assertEquals(before.feedbackRoles, saved.captured.feedbackRoles)
        assertEquals(setOf("YUANASSIST"), saved.captured.mutedOperatorNoticeAreas)
        assertEquals(setOf("STAR"), saved.captured.automaticNoticeAreas)
        verify {
            auditService.record(
                match {
                    it.actorUserId == "lead" && it.targetUserId == "target" &&
                        it.action == AdminAuditAction.FEEDBACK_MEMBER_ACCESS_UPDATED &&
                        it.before?.notificationAreas == setOf("YUANASSIST") && it.after?.operatorAreas == setOf("YUANASSIST")
                },
            )
        }
        every { repository.findById("target") } returns Optional.of(saved.captured)
        assertEquals(409, assertThrows(ApiResultException::class.java) { service.updateGrant("lead", "target", memberRequest) }.statusCode)
        verify(exactly = 1) { repository.save(any()) }
    }

    @Test
    fun `负责人新增成员不覆盖不可见记录也不能编辑旧程序岗位`() {
        val existing = FeedbackAccessGrant("target", receiveAreas = setOf("STAR"), ownerAreas = setOf("UI"), updatedBy = "root")
        val request = memberRequest.copy(expectedRevision = "absent")
        every { userService.getRequired("target") } returns MaaUserInfo("target", "成员", true)
        every { userService.get("target") } returns MaaUserInfo("target", "成员", true)
        every { repository.findById("target") } returns Optional.of(existing)
        every { repository.save(any()) } answers { firstArg() }
        val response = service.updateGrant("lead", "target", request)
        assertEquals(setOf("OPERATOR"), response.feedbackRoles)
        verify { repository.save(match { it.receiveAreas == setOf("STAR") && it.ownerAreas == setOf("UI") }) }

        every { repository.findById("target") } returns Optional.of(existing.copy(feedbackRoles = setOf("DEVELOPER")))
        assertEquals(409, assertThrows(ApiResultException::class.java) { service.updateGrant("lead", "target", request) }.statusCode)
        verify(exactly = 1) { repository.save(any()) }
    }

    @Test
    fun `负责人只按完整邮箱或用户 ID 查找且不返回邮箱`() {
        every { userService.findFeedbackAccessUserByEmail("member@example.com") } returns
            MaaUser("member-id", "成员", "member@example.com", "unused", status = 1)
        every { userService.get("member-id") } returns MaaUserInfo("member-id", "成员", true)
        every { userService.get("成员") } returns null
        every { userService.findFeedbackAccessUserByEmail("member@") } returns null
        for (query in listOf("member@example.com", "member-id")) {
            val candidate = service.searchUserCandidates("lead", query, 1, 10).single()
            assertEquals("member-id", candidate.id)
            assertNull(candidate.email)
        }
        for (query in listOf("成员", "member@")) assertTrue(service.searchUserCandidates("lead", query, 1, 10).isEmpty())
        assertTrue(service.searchUserCandidates("lead", "member-id", 2, 10).isEmpty())
        assertEquals(
            403,
            assertThrows(ApiResultException::class.java) {
                service.searchUserCandidates("member-id", "成员", 1, 10)
            }.statusCode,
        )
        verify(exactly = 0) { userService.searchFeedbackAccessUsers(any(), any()) }
    }

    @Test
    fun `单次查看邮箱须有工单权限真实会话及密码且审计不含邮箱或密码`() {
        val id = "rpt_0123456789abcdef"
        val tickets = mockk<com.lhs.share.hub.repository.FeedbackTicketRepository>()
        val token = mockk<com.lhs.share.service.jwt.JwtAuthToken>()
        val sessions = mockk<com.lhs.share.service.jwt.LoginSessions>()
        val passwords = mockk<org.springframework.security.crypto.password.PasswordEncoder>()
        val contacts = FeedbackContactService(
            tickets, authorizationService, service, sessions, passwords, mockk(relaxed = true), userService, auditService,
        )
        every { token.subject } returns "operator"
        fun read() = contacts.reveal(token, id, ContactPurpose.FOLLOW_UP, "private-attempt")
        assertThrows(ApiResultException::class.java) { read() }
        every { token.subject } returns "root"
        every { tickets.findById(id) } returns Optional.of(FeedbackTicket(id, "BUG", reporterUserId = "reporter", content = "message"))
        every { sessions.freshUser(token) } returns null
        assertThrows(ApiResultException::class.java) { read() }
        every { sessions.freshUser(token) } returns MaaUser("root", "root", "root@example.com", "hash")
        every { passwords.matches("private-attempt", "hash") } returns false
        assertThrows(ApiResultException::class.java) { read() }
        verify(exactly = 0) { userService.findByUsersId(any()) }
        every { passwords.matches("private-attempt", "hash") } returns true
        every { userService.findByUsersId(listOf("reporter")) } returns UserService.UserDict(
            listOf(MaaUser("reporter", "提交人", "reporter@example.com", "unused")),
        )
        assertEquals("reporter@example.com", read())
        verify(exactly = 4) {
            auditService.record(
                match {
                    it.action == AdminAuditAction.FEEDBACK_CONTACT_ACCESS &&
                        !it.toString().contains("@") && !it.toString().contains("private-attempt")
                },
            )
        }
        every { auditService.record(any()) } throws IllegalStateException("audit unavailable")
        assertThrows(IllegalStateException::class.java) { read() }
    }

    @Test
    fun `站长撤销负责人不更改显式授权或其他成员记录`() {
        val existing = FeedbackAccessGrant(
            "lead",
            feedbackRoles = setOf("OPERATOR"),
            operatorAreas = setOf("STAR"),
            ownerAreas = setOf("YUANASSIST"),
            updatedBy = "root",
        )
        every { userService.getRequired("lead") } returns MaaUserInfo("lead", "负责人", true)
        every { userService.get("lead") } returns MaaUserInfo("lead", "负责人", true)
        every { repository.findById("lead") } returns Optional.of(existing)
        every { repository.save(any()) } answers { firstArg() }
        val result = service.updateGrant("root", "lead", FeedbackAccessUpdateRequest(ownerAreas = emptySet()))
        assertTrue(result.ownerAreas.isEmpty())
        assertEquals(setOf("STAR"), result.operatorAreas)
        verify(exactly = 1) { repository.save(match { it.userId == "lead" }) }
        verify(exactly = 0) { repository.save(match { it.userId != "lead" }) }
        verify { auditService.record(match { it.before?.ownerAreas == setOf("YUANASSIST") && it.after?.ownerAreas == emptySet<String>() }) }
    }
}

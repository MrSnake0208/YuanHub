package com.lhs.share.hub.service.report

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.report.request.FeedbackAccessUpdateRequest
import com.lhs.share.hub.controller.report.response.CurrentFeedbackAccessResponse
import com.lhs.share.hub.controller.report.response.FeedbackAccessGrantResponse
import com.lhs.share.hub.controller.report.response.FeedbackAccessUserCandidateResponse
import com.lhs.share.hub.controller.report.response.FeedbackAreaOptionResponse
import com.lhs.share.hub.repository.FeedbackAccessGrantRepository
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.AdminAuditSnapshot
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.FeedbackAccessGrant
import com.lhs.share.hub.repository.entity.FeedbackCategory
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.service.UserService
import org.springframework.data.domain.PageRequest
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import java.time.Instant
import java.util.UUID
import java.util.regex.Pattern

@Service
class FeedbackAccessService(
    private val repository: FeedbackAccessGrantRepository,
    private val userService: UserService,
    private val authorizationService: AdminAuthorizationService,
    private val auditService: AdminAuditService,
    private val categories: FeedbackCategoryService,
) {
    fun current(userId: String): CurrentFeedbackAccessResponse {
        val superAdmin = authorizationService.hasRole(userId, AdminRole.SUPER_ADMIN)
        val grant = repository.findById(userId).orElse(null)
        val catalog = categories.list().map { FeedbackAreaOptionResponse(it.key, it.label, it.builtinKey, it.hidden) }
        // PLAZA 只用于历史工单的板块显示与筛选，不再作为新反馈的可选项。
        val availableAreas = catalog.filterNot { it.hidden || it.key == FeedbackArea.PLAZA || it.builtinKey == FeedbackArea.PLAZA }
        return CurrentFeedbackAccessResponse(
            superAdmin = superAdmin,
            receiveAreas = grant?.receiveAreas.orEmpty(),
            manageAreas = authorizationService.manageableAreasFor(userId),
            availableAreas = availableAreas,
            feedbackRoles = authorizationService.feedbackRolesFor(userId),
            operatorAreas = authorizationService.operatorAreasFor(userId),
            availableWorkAreas = availableAreas,
            categoryCatalog = catalog,
            ownerAreas = authorizationService.ownerAreasFor(userId),
        )
    }

    fun canView(userId: String, area: String): Boolean = authorizationService.canReadFeedback(userId, area)

    fun canManage(userId: String, area: String): Boolean = authorizationService.canManageFeedback(userId, area)

    fun manageableAreas(userId: String): Set<String> = authorizationService.manageableAreasFor(userId)

    fun receiverUserIds(area: String): Set<String> {
        val subscribed = repository.findByReceiveAreasContaining(area)
        val automatic = repository.findByOperatorAreasContaining(area).filter { area in it.automaticNoticeAreas }
        return (subscribed + automatic).map { it.userId }.toSet().filterTo(linkedSetOf()) { userService.get(it)?.activated == true }
    }

    fun managerUserIds(area: String): Set<String> = authorizationService.managerUserIdsFor(area)

    fun operatorAreas(userId: String): Set<String> = authorizationService.operatorAreasFor(userId)

    fun isCurrentSuperAdmin(userId: String): Boolean = userId in authorizationService.superAdminUserIds()

    fun operatorCatalogAreas(userId: String): Set<String> = operatorAreas(userId).intersect(categories.keys())

    fun canViewTicket(userId: String, ticket: FeedbackTicket): Boolean =
        authorizationService.hasRole(userId, AdminRole.SUPER_ADMIN) || FeedbackWorkflow.area(ticket) in operatorAreas(userId)

    fun canControlTicket(userId: String, ticket: FeedbackTicket): Boolean = canViewTicket(userId, ticket)

    fun operatorUserIds(area: String): Set<String> =
        (repository.findByOperatorAreasContaining(area) + repository.findByOwnerAreasContaining(area))
            .filter { area in it.effectiveOperatorAreas && userService.get(it.userId)?.activated == true }
            .mapTo(linkedSetOf()) { it.userId }

    fun ticketOperatorUserIds(ticket: FeedbackTicket): Set<String> =
        operatorUserIds(FeedbackWorkflow.area(ticket)) + authorizationService.superAdminUserIds()

    /** null 表示超级管理员；空集合绝不表示全部分类。 */
    private fun grantScope(actor: String): Set<String>? {
        if (authorizationService.hasPermission(actor, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)) return null
        return authorizationService.ownerAreasFor(actor).ifEmpty {
            throw ApiResultException(403, "没有反馈分类授权权限")
        }
    }

    @Transactional(transactionManager = "hubTransactionManager", readOnly = true)
    fun listGrants(adminUserId: String): List<FeedbackAccessGrantResponse> {
        val scope = grantScope(adminUserId)
        val grants = if (scope == null) repository.findAll() else repository.findInAreas(scope)
        return grants.map { toResponse(it, scope, adminUserId) }.sortedBy { it.userName }
    }

    @Transactional(transactionManager = "hubTransactionManager", readOnly = true)
    fun reporterEmailFor(viewerId: String, reporterId: String): String? {
        if (!authorizationService.hasRole(viewerId, AdminRole.SUPER_ADMIN)) return null
        return userService.findByUsersId(listOf(reporterId))[reporterId]?.email?.takeIf { it.isNotBlank() }
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun createCategory(adminUserId: String, label: String): FeedbackAreaOptionResponse {
        authorizationService.requirePermission(adminUserId, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)
        val created = categories.create(label)
        auditCategory(adminUserId, AdminAuditAction.FEEDBACK_CATEGORY_CREATED, created, null)
        return FeedbackAreaOptionResponse(created.key, created.label, created.builtinKey, created.hidden)
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun renameCategory(adminUserId: String, key: String, label: String): FeedbackAreaOptionResponse {
        authorizationService.requirePermission(adminUserId, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)
        val (before, renamed) = categories.rename(key, label)
        if (renamed != before) auditCategory(adminUserId, AdminAuditAction.FEEDBACK_CATEGORY_RENAMED, renamed, before)
        return FeedbackAreaOptionResponse(renamed.key, renamed.label, renamed.builtinKey, renamed.hidden)
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun setCategoryHidden(adminUserId: String, key: String, hidden: Boolean): FeedbackAreaOptionResponse {
        authorizationService.requirePermission(adminUserId, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)
        val (before, updated) = categories.setHidden(key, hidden)
        if (updated != before) auditCategory(adminUserId, AdminAuditAction.FEEDBACK_CATEGORY_VISIBILITY_UPDATED, updated, before)
        return FeedbackAreaOptionResponse(updated.key, updated.label, updated.builtinKey, updated.hidden)
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun reorderCategories(adminUserId: String, keys: List<String>, expectedKeys: List<String>): List<FeedbackAreaOptionResponse> {
        authorizationService.requirePermission(adminUserId, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)
        val (before, after) = categories.reorder(keys, expectedKeys)
        if (before != after) {
            auditService.record(
                AdminAuditLog(
                    actorUserId = adminUserId,
                    action = AdminAuditAction.FEEDBACK_CATEGORY_REORDERED,
                    targetResource = "feedback_categories",
                    before = AdminAuditSnapshot(feedbackCategoryOrder = before.map { it.label }),
                    after = AdminAuditSnapshot(feedbackCategoryOrder = after.map { it.label }),
                ),
            )
        }
        return after.map { FeedbackAreaOptionResponse(it.key, it.label, it.builtinKey, it.hidden) }
    }

    private fun auditCategory(actor: String, action: AdminAuditAction, category: FeedbackCategory, before: FeedbackCategory?) {
        auditService.record(
            AdminAuditLog(
                actorUserId = actor,
                action = action,
                targetResource = "feedback_categories/${category.key}",
                before = before?.let { AdminAuditSnapshot(feedbackCategoryLabel = it.label, feedbackCategoryHidden = it.hidden) },
                after = AdminAuditSnapshot(feedbackCategoryLabel = category.label, feedbackCategoryHidden = category.hidden),
            ),
        )
    }

    @Transactional(transactionManager = "hubTransactionManager", readOnly = true)
    fun searchUserCandidates(adminUserId: String, query: String, page: Int, size: Int): List<FeedbackAccessUserCandidateResponse> {
        val scope = grantScope(adminUserId)
        val normalizedQuery = query.trim()
        if (normalizedQuery.isEmpty()) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "搜索关键词不能为空")
        }
        if (page < 1) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "page 必须大于等于 1")
        }
        if (size !in 1..10) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "size 必须在 1..10 之间")
        }
        if (scope != null) {
            if (page != 1) return emptyList()
            val candidate = if ('@' in normalizedQuery) {
                userService.findFeedbackAccessUserByEmail(normalizedQuery)?.let {
                    FeedbackAccessUserCandidateResponse(it.userId!!, it.userName, null, true)
                }
            } else {
                userService.get(normalizedQuery)?.takeIf { it.activated }?.let {
                    FeedbackAccessUserCandidateResponse(it.id, it.userName, null, true)
                }
            }
            if (candidate == null || candidate.id == adminUserId || authorizationService.hasRole(candidate.id, AdminRole.SUPER_ADMIN)) {
                return emptyList()
            }
            return listOf(candidate)
        }
        if (page == 1 && normalizedQuery.contains('@')) {
            userService.findFeedbackAccessUserByEmail(normalizedQuery)?.let {
                return listOf(FeedbackAccessUserCandidateResponse(it))
            }
        }
        val escapedQuery = Pattern.quote(normalizedQuery)
        return userService.searchFeedbackAccessUsers(escapedQuery, PageRequest.of(page - 1, size))
            .content
            .map(::FeedbackAccessUserCandidateResponse)
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun updateGrant(adminUserId: String, userId: String, request: FeedbackAccessUpdateRequest): FeedbackAccessGrantResponse {
        val owned = grantScope(adminUserId)
        val scope = request.scopeAreas
        if (owned != null || scope != null) {
            if (scope.isNullOrEmpty() || owned == null || !owned.containsAll(scope) ||
                request.ownerAreas != null || request.feedbackRoles != null || request.manageAreas != null ||
                request.manageCategories != null
            ) {
                throw ApiResultException(403, "只能修改负责分类的处理和通知授权")
            }
            if (adminUserId == userId || authorizationService.hasRole(userId, AdminRole.SUPER_ADMIN)) {
                throw ApiResultException(403, "不能通过成员授权修改自己或超级管理员")
            }
        }
        if (!userService.getRequired(userId).activated) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "只能为已激活用户配置反馈权限")
        }
        val before = repository.findById(userId).orElse(null)
        if ("DEVELOPER" in before?.feedbackRoles.orEmpty()) {
            throw ApiResultException(HttpStatus.CONFLICT.value(), "请先迁移此账号的旧反馈岗位，再编辑授权")
        }
        val visibleBefore = before?.takeIf { scope == null || it.hasAccessIn(scope) }
        if ((scope != null || request.expectedRevision != null) && request.expectedRevision != (visibleBefore?.revision ?: "absent")) {
            throw ApiResultException(409, "授权已变更，请刷新授权列表后重新编辑")
        }
        val current = before ?: FeedbackAccessGrant(userId, updatedBy = adminUserId)
        val updated = if (scope != null) mergeMemberGrant(current, scope, request) else updateAdminGrant(current, request)
        if (scope != null && updated == current) return toResponse(current, scope, adminUserId)
        val now = Instant.now()
        val saved = repository.save(updated.copy(updatedBy = adminUserId, updatedAt = now, revision = UUID.randomUUID().toString()))
        authorizationService.invalidateGrant(userId)
        auditService.record(
            AdminAuditLog(
                actorUserId = adminUserId,
                action = if (scope == null) AdminAuditAction.FEEDBACK_ACCESS_UPDATED else AdminAuditAction.FEEDBACK_MEMBER_ACCESS_UPDATED,
                targetUserId = userId,
                targetResource = "feedback_access_grants/$userId",
                before = before?.let { auditSnapshot(it, scope) },
                after = auditSnapshot(saved, scope),
                occurredAt = now,
            ),
        )
        return toResponse(saved, scope, adminUserId)
    }

    private fun updateAdminGrant(current: FeedbackAccessGrant, request: FeedbackAccessUpdateRequest): FeedbackAccessGrant {
        val roles = request.feedbackRoles ?: current.feedbackRoles
        if (roles.any { it != "OPERATOR" }) throw ApiResultException(400, "无效的反馈岗位")
        val operatorAreas = request.operatorAreas?.let(::validateWorkAreas) ?: current.operatorAreas
        if (operatorAreas.isNotEmpty() && "OPERATOR" !in roles) throw ApiResultException(400, "板块授权需要对应岗位")
        val updated = current.copy(
            receiveAreas = validateAreas(request.receiveCategories ?: request.receiveAreas ?: current.receiveAreas),
            manageAreas = validateAreas(request.manageCategories ?: request.manageAreas ?: current.manageAreas),
            feedbackRoles = roles,
            operatorAreas = operatorAreas,
            ownerAreas = request.ownerAreas?.let(::validateWorkAreas) ?: current.ownerAreas,
        )
        val notifications = request.notificationAreas?.let(::validateWorkAreas) ?: return updated
        return setNotificationAreas(current, updated, categories.keys(), notifications)
    }

    private fun mergeMemberGrant(
        current: FeedbackAccessGrant,
        scope: Set<String>,
        request: FeedbackAccessUpdateRequest,
    ): FeedbackAccessGrant {
        val operators = request.operatorAreas ?: throw ApiResultException(400, "缺少处理分类")
        val receivers = request.notificationAreas ?: request.receiveCategories ?: request.receiveAreas
            ?: throw ApiResultException(400, "缺少通知分类")
        if (!scope.containsAll(operators + receivers + request.receiveAreas.orEmpty() + request.receiveCategories.orEmpty())) {
            throw ApiResultException(403, "分类超出授权范围")
        }
        val operatorAreas = (current.operatorAreas - scope) + operators
        val roles = when {
            operators.isNotEmpty() -> {
                if ("OPERATOR" !in current.feedbackRoles && (current.operatorAreas - scope).isNotEmpty()) {
                    throw ApiResultException(409, "请超级管理员检查此账号已有的运营板块")
                }
                current.feedbackRoles + "OPERATOR"
            }
            operatorAreas.isEmpty() && current.operatorAreas.isNotEmpty() -> current.feedbackRoles - "OPERATOR"
            else -> current.feedbackRoles
        }
        return setNotificationAreas(current, current.copy(operatorAreas = operatorAreas, feedbackRoles = roles), scope, receivers)
    }

    private fun setNotificationAreas(
        before: FeedbackAccessGrant,
        updated: FeedbackAccessGrant,
        scope: Set<String>,
        enabled: Set<String>,
    ): FeedbackAccessGrant {
        // 未单独订阅的旧运营继续沿用原提醒；编辑别的分类不会把它变成永久订阅。
        val inherited = (before.automaticNoticeAreas - before.receiveAreas).intersect(updated.operatorAreas)
        return updated.copy(
            receiveAreas = (before.receiveAreas - scope) + (enabled - inherited),
            mutedOperatorNoticeAreas = (before.mutedOperatorNoticeAreas - scope) + (updated.operatorAreas.intersect(scope) - enabled),
        )
    }

    @Transactional(transactionManager = "hubTransactionManager")
    fun deleteGrant(adminUserId: String, userId: String, expectedRevision: String? = null) {
        authorizationService.requirePermission(adminUserId, AdminPermission.ADMIN_FEEDBACK_ACCESS_MANAGE)
        val before = repository.findById(userId).orElse(null) ?: return
        if (expectedRevision != null && expectedRevision != before.revision) {
            throw ApiResultException(409, "授权已变更，请刷新后再删除")
        }
        repository.deleteById(userId)
        authorizationService.invalidateGrant(userId)
        auditService.record(
            AdminAuditLog(
                actorUserId = adminUserId,
                action = AdminAuditAction.FEEDBACK_ACCESS_DELETED,
                targetUserId = userId,
                targetResource = "feedback_access_grants/$userId",
                before = auditSnapshot(before),
                occurredAt = Instant.now(),
            ),
        )
    }

    private fun validateAreas(areas: Set<String>): Set<String> = areas.map { area ->
        try {
            categories.requireValid(area)
        } catch (e: IllegalArgumentException) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), e.message)
        }
    }.toSet()

    private fun validateWorkAreas(areas: Set<String>): Set<String> = areas.map { it.trim().uppercase() }
        .also { normalized ->
            if (normalized.any { it !in categories.keys() }) {
                throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "无效的反馈板块")
            }
        }.toSet()

    private fun FeedbackAccessGrant.hasAccessIn(scope: Set<String>) =
        (effectiveOperatorAreas + receiveAreas + manageAreas).any { it in scope }

    private fun toResponse(grant: FeedbackAccessGrant, scope: Set<String>?, actor: String): FeedbackAccessGrantResponse {
        fun visible(areas: Set<String>) = if (scope == null) areas else areas.intersect(scope)
        val operators = visible(grant.operatorAreas)
        return FeedbackAccessGrantResponse(
            userId = grant.userId,
            userName = userService.get(grant.userId)?.userName ?: "未知用户",
            receiveAreas = visible(grant.receiveAreas),
            notificationAreas = visible(grant.receiveAreas + grant.automaticNoticeAreas),
            manageAreas = visible(grant.manageAreas),
            feedbackRoles = grant.feedbackRoles.filterTo(linkedSetOf()) { it == "OPERATOR" && (scope == null || operators.isNotEmpty()) },
            operatorAreas = operators,
            ownerAreas = visible(grant.ownerAreas),
            revision = if (scope == null || grant.hasAccessIn(scope)) grant.revision else "absent",
            editable = scope == null || (
                actor != grant.userId && "DEVELOPER" !in grant.feedbackRoles &&
                    !authorizationService.hasRole(grant.userId, AdminRole.SUPER_ADMIN)
                ),
            updatedBy = grant.updatedBy.takeIf { scope == null },
            updatedAt = grant.updatedAt.takeIf { scope == null },
        )
    }

    private fun auditSnapshot(grant: FeedbackAccessGrant, scope: Set<String>? = null): AdminAuditSnapshot {
        if (scope != null) {
            return AdminAuditSnapshot(
                notificationAreas = (grant.receiveAreas + grant.automaticNoticeAreas).intersect(scope),
                operatorAreas = grant.operatorAreas.intersect(scope),
            )
        }
        return AdminAuditSnapshot(
            receiveAreas = grant.receiveAreas,
            manageAreas = grant.manageAreas,
            feedbackRoles = grant.feedbackRoles,
            operatorAreas = grant.operatorAreas,
            ownerAreas = grant.ownerAreas,
            notificationAreas = grant.receiveAreas + grant.automaticNoticeAreas,
        )
    }
}

package com.lhs.share.hub.service.admin

import com.lhs.share.config.LocalReadCache
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.AdminRoleBindingRepository
import com.lhs.share.hub.repository.FeedbackAccessGrantRepository
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.FeedbackAccessGrant
import com.lhs.share.hub.service.report.FeedbackArea
import com.lhs.share.hub.service.report.FeedbackCategoryService
import com.lhs.share.service.UserService
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.util.Optional

enum class AdminPermission(val value: String) {
    LEDGER_CATALOG_WRITE("ledger_catalog:write"),
    BETA_MANAGE("beta:manage"),
    ARCHIVE_ACCESS("archive:access"),
    OPERATOR_PANEL_USE("operator_panel:use"),
    PANEL_CONTRIBUTION_MANAGE("panel_contribution:manage"),
    OPERATOR_RELATIONSHIP_USE("operator_relationship:use"),
    OPERATOR_RESERVE_USE("operator_reserve:use"),
    OPERATOR_TRAINING_RUN_USE("operator_training_run:use"),
    OPERATOR_CATALOG_WRITE("operator_catalog:write"),
    RECRUITMENT_CATALOG_WRITE("recruitment_catalog:write"),
    ACHIEVEMENT_CATALOG_WRITE("achievement_catalog:write"),
    BOND_CATALOG_WRITE("bond_catalog:write"),
    RECRUITMENT_ACCESS_MANAGE("recruitment_access:manage"),
    LEVEL_CATALOG_WRITE("level_catalog:write"),
    ACTIVITY_CALENDAR_WRITE("activity_calendar:write"),
    ACTIVITY_REWARD_WRITE("activity_reward:write"),
    CHANGELOG_WRITE("changelog:write"),
    CHANGELOG_REVIEW("changelog:review"),
    HELP_CENTER_WRITE("help_center:write"),
    ADMIN_ROLE_MANAGE("admin:role:manage"),
    ADMIN_FEEDBACK_ACCESS_MANAGE("admin:feedback_access:manage"),
    ADMIN_AUDIT_READ("admin:audit:read"),
}

@Service
class AdminAuthorizationService(
    private val roleRepository: AdminRoleBindingRepository,
    private val feedbackAccessRepository: FeedbackAccessGrantRepository,
    private val userService: UserService,
    private val categories: FeedbackCategoryService,
    @param:Value("\${share.perf.permission-cache-ttl-seconds:60}") ttlSeconds: Long = 0,
) {
    private val nonManagementRoles = setOf(AdminRole.ARCHIVE_USER, AdminRole.OPERATOR_PANEL_USER, AdminRole.MAAYUAN_DIAGNOSTICS_READER)

    private val roleCache = LocalReadCache<String, Set<AdminRole>>(ttlSeconds, 10_000)
    private val grantCache = LocalReadCache<String, Optional<FeedbackAccessGrant>>(ttlSeconds, 10_000)

    private fun boundRoles(userId: String) = roleCache.get(userId) { roleRepository.findById(userId).orElse(null)?.roles.orEmpty() }

    private fun grant(userId: String) = grantCache.get(userId) { feedbackAccessRepository.findById(userId) }.orElse(null)

    fun invalidateRoles(userId: String) = roleCache.invalidate(userId)

    fun invalidateGrant(userId: String) = grantCache.invalidate(userId)

    fun rolesFor(userId: String): Set<AdminRole> {
        if (userService.get(userId)?.activated != true) return emptySet()
        return boundRoles(userId)
    }

    fun hasRole(userId: String, role: AdminRole): Boolean = role in rolesFor(userId)

    /** Matches the frontend's management-capability semantics: admin roles or feedback manage grants. */
    fun hasAnyAdminCapability(userId: String): Boolean {
        if (userService.get(userId)?.activated != true) return false
        val roles = boundRoles(userId)
        if (roles.any { it !in nonManagementRoles }) return true
        val grant = grant(userId) ?: return false
        return grant.manageAreas.isNotEmpty() || grant.ownerAreas.isNotEmpty() || "OPERATOR" in grant.feedbackRoles
    }

    fun canReadMaayuanDiagnostics(userId: String): Boolean =
        hasRole(userId, AdminRole.MAAYUAN_DIAGNOSTICS_READER) || FeedbackArea.MAAYUAN in operatorAreasFor(userId)

    fun hasPermission(userId: String, permission: AdminPermission): Boolean {
        val roles = rolesFor(userId)
        if (AdminRole.SUPER_ADMIN in roles) return true
        return when (permission) {
            // The independent entry-phase calculator still uses this permission for its navigation and route.
            AdminPermission.OPERATOR_PANEL_USE,
            AdminPermission.PANEL_CONTRIBUTION_MANAGE,
            AdminPermission.OPERATOR_RELATIONSHIP_USE,
            AdminPermission.OPERATOR_RESERVE_USE,
            AdminPermission.OPERATOR_TRAINING_RUN_USE,
            AdminPermission.BETA_MANAGE,
            AdminPermission.RECRUITMENT_ACCESS_MANAGE,
            -> AdminRole.PLATFORM_ADMIN in roles
            AdminPermission.ARCHIVE_ACCESS ->
                AdminRole.PLATFORM_ADMIN in roles || AdminRole.ACHIEVEMENT_CATALOG_EDITOR in roles || AdminRole.BOND_CATALOG_EDITOR in roles
            AdminPermission.ACHIEVEMENT_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.ACHIEVEMENT_CATALOG_EDITOR in roles
            AdminPermission.BOND_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.BOND_CATALOG_EDITOR in roles
            AdminPermission.LEDGER_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.LEDGER_CATALOG_EDITOR in roles
            AdminPermission.OPERATOR_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.OPERATOR_CATALOG_EDITOR in roles
            AdminPermission.RECRUITMENT_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.RECRUITMENT_CATALOG_EDITOR in roles
            AdminPermission.LEVEL_CATALOG_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.LEVEL_CATALOG_EDITOR in roles
            AdminPermission.ACTIVITY_CALENDAR_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.ACTIVITY_CALENDAR_EDITOR in roles
            AdminPermission.ACTIVITY_REWARD_WRITE -> roles.any {
                it == AdminRole.ACTIVITY_REWARD_EDITOR || it == AdminRole.ACTIVITY_CALENDAR_EDITOR || it == AdminRole.PLATFORM_ADMIN
            }
            AdminPermission.CHANGELOG_WRITE -> AdminRole.CHANGELOG_EDITOR in roles
            AdminPermission.CHANGELOG_REVIEW -> AdminRole.CHANGELOG_REVIEWER in roles
            AdminPermission.HELP_CENTER_WRITE -> AdminRole.PLATFORM_ADMIN in roles || AdminRole.HELP_CENTER_EDITOR in roles
            else -> false
        }
    }

    fun requirePermission(userId: String, permission: AdminPermission) {
        if (!hasPermission(userId, permission)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "权限不足: ${permission.value}")
        }
    }

    fun receiveAreasFor(userId: String): Set<String> {
        if (userService.get(userId)?.activated != true) return emptySet()
        return grant(userId)?.receiveAreas.orEmpty()
    }

    fun manageableAreasFor(userId: String): Set<String> {
        if (userService.get(userId)?.activated != true) return emptySet()
        val roles = boundRoles(userId)
        if (AdminRole.SUPER_ADMIN in roles) return categories.keys()
        return grant(userId)?.manageAreas.orEmpty()
    }

    fun feedbackRolesFor(userId: String): Set<String> {
        if (userService.get(userId)?.activated != true) return emptySet()
        val grant = grant(userId) ?: return emptySet()
        return if (grant.ownerAreas.isNotEmpty() || "OPERATOR" in grant.feedbackRoles) setOf("OPERATOR") else emptySet()
    }

    fun operatorAreasFor(userId: String): Set<String> {
        if (hasRole(userId, AdminRole.SUPER_ADMIN)) return categories.keys()
        if (userService.get(userId)?.activated != true) return emptySet()
        return feedbackAccessRepository.findById(userId).orElse(null)?.effectiveOperatorAreas.orEmpty()
    }

    fun ownerAreasFor(userId: String): Set<String> {
        if (userService.get(userId)?.activated != true) return emptySet()
        return grant(userId)?.ownerAreas.orEmpty()
    }

    fun superAdminUserIds(): Set<String> = roleRepository.findByRolesContaining(AdminRole.SUPER_ADMIN)
        .map { it.userId }
        .filter { userService.get(it)?.activated == true }
        .toSet()

    fun managerUserIdsFor(area: String): Set<String> {
        val grantUserIds = feedbackAccessRepository.findByManageAreasContaining(area)
            .map { it.userId }
        return (grantUserIds + superAdminUserIds())
            .filter { userService.get(it)?.activated == true }
            .toSet()
    }

    fun canReadFeedback(userId: String, area: String): Boolean = area in manageableAreasFor(userId)

    fun canManageFeedback(userId: String, area: String): Boolean = area in manageableAreasFor(userId)

    fun requireFeedbackRead(userId: String, area: String) {
        if (!canReadFeedback(userId, area)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有该反馈模块的查看权限")
        }
    }

    fun requireFeedbackManage(userId: String, area: String) {
        if (!canManageFeedback(userId, area)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有该反馈模块的管理权限")
        }
    }

    fun permissionsFor(userId: String): Set<String> {
        val permissions = AdminPermission.entries
            .filter { hasPermission(userId, it) }
            .mapTo(linkedSetOf()) { it.value }
        manageableAreasFor(userId).forEach { area ->
            permissions += "feedback:$area:read"
            permissions += "feedback:$area:manage"
        }
        return permissions.toSortedSet()
    }
}

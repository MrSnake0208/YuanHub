package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

enum class AdminRole {
    PLATFORM_ADMIN,
    CHANGELOG_EDITOR,
    CHANGELOG_REVIEWER,
    HELP_CENTER_EDITOR,
    ACTIVITY_CALENDAR_EDITOR,
    ACTIVITY_REWARD_EDITOR,
    MAAYUAN_DIAGNOSTICS_READER,
    ARCHIVE_USER,
    OPERATOR_PANEL_USER,
    ACHIEVEMENT_CATALOG_EDITOR,
    BOND_CATALOG_EDITOR,
    LEDGER_CATALOG_EDITOR,
    OPERATOR_CATALOG_EDITOR,
    RECRUITMENT_CATALOG_EDITOR,
    LEVEL_CATALOG_EDITOR,
    SUPER_ADMIN,
}

@Document("admin_role_bindings")
data class AdminRoleBinding(
    @Id
    val userId: String,
    val roles: Set<AdminRole>,
    val grantedBy: String,
    val grantedAt: Instant,
    val updatedBy: String,
    val updatedAt: Instant,
    @Version
    val version: Long? = null,
)

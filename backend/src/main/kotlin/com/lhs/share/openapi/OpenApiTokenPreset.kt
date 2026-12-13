package com.lhs.share.openapi

import com.lhs.share.hub.repository.entity.OpenApiToken

internal enum class OpenApiTokenPreset(
    private val remark: String,
    basePermissions: List<OpenApiPermission>,
    additionalPermissions: List<OpenApiPermission>,
) {
    YUANASSIST(
        remark = "YuanAssist",
        basePermissions = listOf(
            OpenApiPermission.INVENTORY_READ,
            OpenApiPermission.INVENTORY_WRITE,
            OpenApiPermission.OPERATOR_SCAN_WRITE,
        ),
        // 扩充现有连接的预设权限只需更新此列表，并同步前端的 YUANASSIST_REQUIRED_SCOPES。
        additionalPermissions = listOf(
            OpenApiPermission.OPERATOR_READ,
            OpenApiPermission.OPERATOR_PANEL_READ,
            OpenApiPermission.RECRUITMENT_READ,
            OpenApiPermission.RECRUITMENT_WRITE,
            OpenApiPermission.STAR_INVENTORY_READ,
            OpenApiPermission.STAR_INVENTORY_WRITE,
            OpenApiPermission.RECRUITMENT_SYNC_READ,
            OpenApiPermission.RECRUITMENT_SYNC_WRITE,
        ),
    ),
    ;

    private val baseCodes = basePermissions.map { it.code }
    private val additionalCodes = additionalPermissions.map { it.code }

    private fun matchesBase(token: OpenApiToken) = token.remark == remark && token.scope.containsAll(baseCodes)

    companion object {
        private val recruitmentCodes = setOf(OpenApiPermission.RECRUITMENT_READ.code, OpenApiPermission.RECRUITMENT_WRITE.code)

        fun identify(token: OpenApiToken): String? = token.presetKind ?: entries.firstOrNull { it.matchesBase(token) }?.name

        fun resolve(token: OpenApiToken, pauseRecruitment: Boolean, syncWrite: Boolean = false): OpenApiTokenAccess {
            val kind = identify(token)
            val preset = entries.firstOrNull { it.name == kind }
            // 归属用于限制旧同步。撤掉基础权限后，不能凭归属继续补发其他权限。
            val active = preset == YUANASSIST && YUANASSIST.matchesBase(token)
            val scopes = if (active) {
                (token.scope + YUANASSIST.additionalCodes).distinct()
            } else {
                token.scope
            }
            val syncRead = OpenApiPermission.RECRUITMENT_SYNC_READ.code
            val paused = if (preset == YUANASSIST && pauseRecruitment) recruitmentCodes else emptySet()
            val denied = buildSet {
                if (!active || !syncWrite) add(OpenApiPermission.RECRUITMENT_SYNC_WRITE.code)
                if (!active) add(syncRead)
            }
            return OpenApiTokenAccess(kind, scopes - paused - denied, paused)
        }
    }
}

internal data class OpenApiTokenAccess(
    val presetKind: String?,
    val scopeCodes: List<Int>,
    val pausedCodes: Set<Int>,
) {
    val publicScopes: List<String>
        get() = scopeCodes.mapNotNull { code -> OpenApiPermission.entries.firstOrNull { it.code == code }?.key }
}

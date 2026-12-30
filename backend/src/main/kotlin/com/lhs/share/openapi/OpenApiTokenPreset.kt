package com.lhs.share.openapi

import com.lhs.share.hub.repository.entity.OpenApiToken

internal enum class OpenApiTokenPreset(
    basePermissions: List<OpenApiPermission>,
    additionalPermissions: List<OpenApiPermission>,
) {
    YUANASSIST(
        basePermissions = listOf(
            OpenApiPermission.INVENTORY_READ,
            OpenApiPermission.INVENTORY_WRITE,
            OpenApiPermission.OPERATOR_SCAN_WRITE,
        ),
        // 新增项不扩大既有连接的上限，唯一例外是允许逐颗修改星石的旧预设连接可整包同步。
        additionalPermissions = listOf(
            OpenApiPermission.OPERATOR_READ,
            OpenApiPermission.OPERATOR_PANEL_READ,
            OpenApiPermission.RECRUITMENT_READ,
            OpenApiPermission.RECRUITMENT_WRITE,
            OpenApiPermission.STAR_SYNC_WRITE,
            OpenApiPermission.STAR_INVENTORY_READ,
            OpenApiPermission.STAR_INVENTORY_WRITE,
            OpenApiPermission.RECRUITMENT_SYNC_READ,
            OpenApiPermission.RECRUITMENT_SYNC_WRITE,
        ),
    ),
    ;

    val baseCodes = basePermissions.map { it.code }
    val additionalCodes = additionalPermissions.map { it.code }

    companion object {
        private val recruitmentCodes = setOf(OpenApiPermission.RECRUITMENT_READ.code, OpenApiPermission.RECRUITMENT_WRITE.code)
        val syncCodes = setOf(OpenApiPermission.RECRUITMENT_SYNC_READ.code, OpenApiPermission.RECRUITMENT_SYNC_WRITE.code)

        // 旧备注只能用于沿用暂停限制，不作为补权凭据。
        fun identify(token: OpenApiToken): String? = token.presetKind
            ?: YUANASSIST.name.takeIf { token.authorizationVersion == null && token.remark == "YuanAssist" && token.scope.containsAll(YUANASSIST.baseCodes) }

        private fun active(token: OpenApiToken) = token.presetKind == YUANASSIST.name && token.scope.containsAll(YUANASSIST.baseCodes)

        fun ceiling(token: OpenApiToken): List<Int> {
            val granted = when {
                token.authorizationVersion == null && token.grantedScopes == null && token.grantEvidence == null -> token.scope - syncCodes
                (token.authorizationVersion ?: 0) > 0 && token.grantEvidence in setOf("confirmed-v1", "legacy-sync-v1") -> token.grantedScopes.orEmpty()
                else -> emptyList()
            }
            val sync = OpenApiPermission.STAR_SYNC_WRITE.code
            return if (token.presetRevision == null && active(token) && OpenApiPermission.STAR_INVENTORY_WRITE.code in granted && sync !in granted) {
                granted + sync
            } else {
                granted
            }
        }

        fun resolve(token: OpenApiToken, pauseRecruitment: Boolean, syncWrite: Boolean, ceiling: List<Int>): OpenApiTokenAccess {
            val kind = identify(token)
            val active = active(token)
            val scopes = if (active) (token.scope + YUANASSIST.additionalCodes).distinct() else token.scope
            val paused = if (kind == YUANASSIST.name && pauseRecruitment) recruitmentCodes else emptySet()
            val denied = if (!active) syncCodes else if (!syncWrite) setOf(OpenApiPermission.RECRUITMENT_SYNC_WRITE.code) else emptySet()
            val allowed = ceiling.toSet() - paused - denied
            return OpenApiTokenAccess(token.presetKind, scopes.filter { it in allowed }, paused)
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

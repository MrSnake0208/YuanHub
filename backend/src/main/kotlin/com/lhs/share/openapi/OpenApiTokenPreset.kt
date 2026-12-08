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
        ),
    ),
    ;

    private val baseCodes = basePermissions.map { it.code }
    private val additionalCodes = additionalPermissions.map { it.code }

    fun effectiveScopes(token: OpenApiToken): List<Int> = if (token.remark == remark && token.scope.containsAll(baseCodes)) {
        (token.scope + additionalCodes).distinct()
    } else {
        token.scope
    }
}

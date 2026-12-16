package com.lhs.share.controller.request.openapi

/** 旧全量 scopes 不表达撤销意图，收到时提示刷新。 */
data class OpenApiTokenScopesUpdateRequest(
    val grantScopes: List<String> = emptyList(),
    val revokeScopes: List<String> = emptyList(),
    val scopes: List<String>? = null,
    val confirmedScopes: List<String>? = null,
)

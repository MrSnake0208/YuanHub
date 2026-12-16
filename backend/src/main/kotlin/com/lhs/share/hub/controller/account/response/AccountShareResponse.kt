package com.lhs.share.hub.controller.account.response

import com.lhs.share.hub.controller.operator.response.OperatorShareTag

data class AccountShareResponse(val accountId: String, val active: Boolean, val shareCode: String?, val scopes: List<String>)

data class ManagedShare(
    val accountId: String,
    val game: String,
    val active: Boolean,
    val shareCode: String?,
    val scopes: List<String>,
    val availableViews: List<String>,
    val requiresRevocation: Boolean,
    val states: Map<String, String>,
    val closedAt: Map<String, Long>,
    val customConfirmed: Boolean,
    val revision: Long,
    val contentEpoch: Long?,
    val version: String,
)

data class ShareContentPreview(
    val tags: List<OperatorShareTag>,
    val preview: String,
    val before: List<String>,
    val after: List<String>,
)

package com.lhs.share.hub.controller.inventory.response

import io.swagger.v3.oas.annotations.media.Schema

/**
 * Stable cursor page for imported inventory records.
 */
data class InventoryRecordPageResponse(
    val items: List<InventoryRecordListItemDto>,
    val nextCursor: String?,
    @field:Schema(description = "同一账号在当前筛选条件下的记录总数；仅在 include_total=true 的首页返回")
    val total: Long? = null,
)

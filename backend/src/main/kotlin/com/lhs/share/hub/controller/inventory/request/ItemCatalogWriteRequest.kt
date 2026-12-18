package com.lhs.share.hub.controller.inventory.request

import java.time.Instant

data class ItemCatalogWriteRequest(
    val id: String,
    val name: String,
    val category: String,
    val updatedAt: Instant? = null,
    val iconLink: String? = null,
)

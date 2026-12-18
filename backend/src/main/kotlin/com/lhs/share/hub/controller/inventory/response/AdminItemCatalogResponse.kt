package com.lhs.share.hub.controller.inventory.response

import java.time.Instant

data class AdminItemCatalogResponse(
    val categories: List<String>,
    val items: List<AdminItemCatalogEntry>,
)

data class AdminItemCatalogEntry(
    val id: String,
    val name: String,
    val category: String,
    val aliases: List<String>,
    val iconUrl: String?,
    val updatedBy: String?,
    val updatedAt: Instant?,
    val iconLink: String? = null,
)

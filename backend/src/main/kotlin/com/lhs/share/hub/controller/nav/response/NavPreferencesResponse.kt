package com.lhs.share.hub.controller.nav.response

import java.time.Instant

data class NavPreferencesResponse(
    val layoutMode: String,
    val hiddenItems: List<String> = emptyList(),
    val schemaVersion: Int = 1,
    val version: Long = 0,
    val updatedAt: Instant? = null,
)

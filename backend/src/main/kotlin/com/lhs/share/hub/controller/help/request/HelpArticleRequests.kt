package com.lhs.share.hub.controller.help.request

data class HelpArticleCreateRequest(
    val id: String,
    val title: String,
    val markdown: String,
    val aliases: List<String?> = emptyList(),
)

data class HelpArticleDraftRequest(
    val title: String,
    val markdown: String,
    val aliases: List<String?> = emptyList(),
    val expectedVersion: Long? = null,
)

data class HelpArticleVersionRequest(val expectedVersion: Long? = null)

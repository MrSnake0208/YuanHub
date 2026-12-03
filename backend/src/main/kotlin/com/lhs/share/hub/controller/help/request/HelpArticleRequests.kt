package com.lhs.share.hub.controller.help.request

import com.lhs.share.hub.repository.entity.HELP_UNCATEGORIZED

data class HelpArticleCreateRequest(
    val id: String,
    val title: String,
    val markdown: String,
    val aliases: List<String?> = emptyList(),
    val categoryId: String = HELP_UNCATEGORIZED,
    val pageKeys: List<String> = emptyList(),
    val sortOrder: Int = 0,
)

data class HelpArticleDraftRequest(
    val title: String,
    val markdown: String,
    val aliases: List<String?> = emptyList(),
    val expectedVersion: Long? = null,
    val categoryId: String? = null,
    val pageKeys: List<String>? = null,
    val sortOrder: Int? = null,
)

data class HelpArticleVersionRequest(val expectedVersion: Long? = null)

data class HelpCategoryRequest(val name: String)

data class HelpCategoryMoveRequest(val delta: Int)

package com.lhs.share.hub.controller.help.response

import com.lhs.share.hub.repository.entity.HelpArticleContent
import com.lhs.share.hub.repository.entity.HelpCategory
import com.lhs.share.hub.repository.entity.HelpRevisionAction
import java.time.Instant

data class HelpArticlePublicItem(
    val id: String,
    val title: String,
    val aliases: List<String>,
    val revision: Long,
    val publishedAt: Instant,
    val categoryId: String,
    val categoryName: String,
    val categoryOrder: Int,
    val pageKeys: List<String>,
    val sortOrder: Int,
)

data class HelpArticlePublicDetail(
    val id: String,
    val title: String,
    val markdown: String,
    val path: String,
    val revision: Long,
    val publishedAt: Instant,
    val aliases: List<String>,
    val categoryId: String,
    val categoryName: String,
    val categoryOrder: Int,
    val pageKeys: List<String>,
    val sortOrder: Int,
)

enum class HelpArticleStatus {
    DRAFT,
    PUBLISHED,
    UNPUBLISHED_CHANGES,
    WITHDRAWN,
    DELETED,
}

data class HelpArticleAdminItem(
    val id: String,
    val title: String,
    val status: HelpArticleStatus,
    val aliases: List<String>,
    val categoryId: String,
    val pageKeys: List<String>,
    val sortOrder: Int,
    val version: Long,
    val deletedBy: String?,
    val deletedAt: Instant?,
)

data class HelpArticlePublicationInfo(
    val revision: Long,
    val publishedAt: Instant,
    val publishedBy: String,
    val historyVersion: Long?,
)

data class HelpArticleAdminDetail(
    val id: String,
    val status: HelpArticleStatus,
    val version: Long,
    val working: HelpArticleContent,
    val published: HelpArticlePublicationInfo?,
    val deletedBy: String?,
    val deletedAt: Instant?,
    val updatedBy: String?,
    val updatedAt: Instant?,
)

data class HelpArticleError(val code: String, val message: String, val lines: List<Int>? = null)

data class HelpPageOption(val key: String, val name: String)

data class HelpArticleOptions(val categories: List<HelpCategory>, val pages: List<HelpPageOption>)

data class HelpRevisionItem(
    val version: Long,
    val action: HelpRevisionAction,
    val actor: String?,
    val createdAt: Instant?,
)

data class HelpArticleErrorResponse(val error: HelpArticleError)

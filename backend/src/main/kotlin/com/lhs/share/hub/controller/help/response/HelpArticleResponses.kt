package com.lhs.share.hub.controller.help.response

import com.lhs.share.hub.repository.entity.HelpArticleContent
import java.time.Instant

data class HelpArticlePublicItem(
    val id: String,
    val title: String,
    val aliases: List<String>,
    val revision: Long,
    val publishedAt: Instant,
)

data class HelpArticlePublicDetail(
    val id: String,
    val title: String,
    val markdown: String,
    val path: String,
    val revision: Long,
    val publishedAt: Instant,
)

enum class HelpArticleStatus {
    DRAFT,
    PUBLISHED,
    UNPUBLISHED_CHANGES,
    WITHDRAWN,
}

data class HelpArticleAdminItem(
    val id: String,
    val title: String,
    val status: HelpArticleStatus,
)

data class HelpArticlePublicationInfo(
    val revision: Long,
    val publishedAt: Instant,
    val publishedBy: String,
)

data class HelpArticleAdminDetail(
    val id: String,
    val status: HelpArticleStatus,
    val version: Long,
    val working: HelpArticleContent,
    val published: HelpArticlePublicationInfo?,
)

data class HelpArticleError(val code: String, val message: String)

data class HelpArticleErrorResponse(val error: HelpArticleError)

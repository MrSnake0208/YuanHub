package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.mapping.FieldType
import org.springframework.data.mongodb.core.mapping.MongoId
import java.time.Instant

data class HelpArticleContent(
    val title: String,
    val aliases: List<String>,
    val markdown: String,
    val categoryId: String = HELP_UNCATEGORIZED,
    val pageKeys: List<String> = emptyList(),
    val sortOrder: Int = 0,
)

data class HelpArticlePublication(
    val content: HelpArticleContent,
    val revision: Long,
    val publishedAt: Instant,
    val publishedBy: String,
    val historyVersion: Long? = null,
)

@Document("help_articles")
data class HelpArticle(
    @MongoId(FieldType.STRING)
    val id: String,
    val working: HelpArticleContent,
    val published: HelpArticlePublication? = null,
    val lastRevision: Long = 0,
    val withdrawn: Boolean? = null,
    val deletedBy: String? = null,
    val deletedAt: Instant? = null,
    val updatedBy: String? = null,
    val updatedAt: Instant? = null,
    @Version
    val version: Long? = null,
)

const val HELP_UNCATEGORIZED = "uncategorized"

data class HelpCategory(val id: String, val name: String)

@Document("help_category_catalog")
data class HelpCategoryCatalog(
    @MongoId(FieldType.STRING)
    val id: String = "categories",
    val entries: List<HelpCategory> = emptyList(),
    @Version
    val version: Long? = null,
)

enum class HelpRevisionAction {
    BASELINE,
    CREATED,
    SAVED,
    PUBLISHED,
    WITHDRAWN,
    DELETED,
    RESTORED,
    HISTORY_RESTORED,
    CATEGORY_REMOVED,
}

@Document("help_article_revisions")
@CompoundIndex(def = "{'articleId': 1, 'version': -1}", unique = true)
data class HelpArticleRevision(
    @MongoId(FieldType.STRING)
    val id: String,
    val articleId: String,
    val version: Long,
    val action: HelpRevisionAction,
    val actor: String?,
    val createdAt: Instant?,
    val content: HelpArticleContent,
)

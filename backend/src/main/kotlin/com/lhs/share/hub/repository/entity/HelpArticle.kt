package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.mapping.FieldType
import org.springframework.data.mongodb.core.mapping.MongoId
import java.time.Instant

data class HelpArticleContent(
    val title: String,
    val aliases: List<String>,
    val markdown: String,
)

data class HelpArticlePublication(
    val content: HelpArticleContent,
    val revision: Long,
    val publishedAt: Instant,
    val publishedBy: String,
)

@Document("help_articles")
data class HelpArticle(
    @MongoId(FieldType.STRING)
    val id: String,
    val working: HelpArticleContent,
    val published: HelpArticlePublication? = null,
    val lastRevision: Long = 0,
    @Version
    val version: Long? = null,
)

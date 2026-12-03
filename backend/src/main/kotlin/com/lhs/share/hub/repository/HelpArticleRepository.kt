package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.HelpArticle
import com.lhs.share.hub.repository.entity.HelpArticleRevision
import com.lhs.share.hub.repository.entity.HelpCategoryCatalog
import org.springframework.data.domain.Page
import org.springframework.data.domain.Pageable
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query

interface HelpArticleRepository : MongoRepository<HelpArticle, String> {
    @Query("{'published': {'\$ne': null}, 'deletedAt': null}")
    fun findPublic(): List<HelpArticle>

    @Query("{'published': {'\$ne': null}, 'deletedAt': null, 'published.content.pageKeys': ?0}")
    fun findPublicForPage(pageKey: String): List<HelpArticle>

    @Query(
        "{'published': {'\$ne': null}, 'deletedAt': null, '\$or': [" +
            "{'published.content.title': {'\$regex': ?0, '\$options': 'i'}}, " +
            "{'published.content.aliases': {'\$regex': ?0, '\$options': 'i'}}]}",
    )
    fun searchPublic(pattern: String, pageable: Pageable): List<HelpArticle>

    @Query("{'\$or': [{'working.categoryId': ?0}, {'published.content.categoryId': ?0}]}")
    fun findInCategory(categoryId: String): List<HelpArticle>
}

interface HelpArticleRevisionRepository : MongoRepository<HelpArticleRevision, String> {
    fun findByArticleIdOrderByVersionDesc(articleId: String, pageable: Pageable): Page<HelpArticleRevision>

    fun existsByArticleId(articleId: String): Boolean
}

interface HelpCategoryCatalogRepository : MongoRepository<HelpCategoryCatalog, String>

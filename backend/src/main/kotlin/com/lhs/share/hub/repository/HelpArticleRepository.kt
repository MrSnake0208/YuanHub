package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.HelpArticle
import org.springframework.data.mongodb.repository.MongoRepository

interface HelpArticleRepository : MongoRepository<HelpArticle, String> {
    fun findByPublishedIsNotNullOrderByIdAsc(): List<HelpArticle>
}

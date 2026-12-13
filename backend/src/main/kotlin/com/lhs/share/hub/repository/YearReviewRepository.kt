package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.InventoryRecord
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.stereotype.Repository
import java.time.Instant

@Repository
class YearReviewRepository(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) {
    // Only the journey spans existing accounts. Avoid SubAccount's Instant.now() default for legacy documents.
    fun firstCreatedAt(userId: String): Instant? {
        val query = Query.query(Criteria.where("userId").`is`(userId).and("accountId").ne(null).and("createdAt").ne(null))
            .with(Sort.by("createdAt")).limit(1)
        query.fields().include("createdAt")
        return mongo.findOne(query, Document::class.java, "sub_accounts")?.getDate("createdAt")?.toInstant()
    }

    fun coinChanges(userId: String, accountId: String, from: Instant, until: Instant): List<InventoryRecord> {
        val filter = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
            .and("entityType").`is`("item").and("entries.id").`is`("baijinbi")
            .and("recordType").`in`("consumption_delta", "resource_delta")
            .and("effectiveAt").gte(from).lt(until)
        return mongo.find(Query.query(filter), InventoryRecord::class.java)
    }

    // Undo can occur after the review year. Missing receipts must remain distinguishable from active ones.
    fun upgradeStates(userId: String, accountId: String, ids: Set<String>): Map<String, Boolean> {
        if (ids.isEmpty()) return emptyMap()
        val query = Query.query(Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId).and("_id").`in`(ids))
        query.fields().include("undoneAt")
        return mongo.find(query, Document::class.java, "operator_upgrade_transaction")
            .associate { it.getString("_id") to (it["undoneAt"] == null) }
    }
}

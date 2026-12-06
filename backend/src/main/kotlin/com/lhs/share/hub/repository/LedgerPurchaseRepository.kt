package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.LedgerPurchase
import jakarta.annotation.PostConstruct
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.context.annotation.Profile
import org.springframework.data.domain.Sort.Direction.ASC
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.index.Index
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Component
import org.springframework.stereotype.Repository
import java.time.Instant

@Repository
class LedgerPurchaseRepository(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    fun createIndexes() {
        template.indexOps(LedgerPurchase::class.java).createIndex(
            Index()
                .on("userId", ASC)
                .on("accountId", ASC)
                .on("game", ASC)
                .on("contentId", ASC)
                .on("quotaKey", ASC)
                .named("ledger_purchase_owner_batch")
                .unique(),
        )
    }

    fun list(userId: String, accountId: String, game: String): List<LedgerPurchase> =
        template.find(Query(owner(userId, accountId).and("game").`is`(game)), LedgerPurchase::class.java)

    fun setQuantity(userId: String, accountId: String, game: String, contentId: Long, quotaKey: String, quantity: Int): Instant? {
        val query = Query(owner(userId, accountId).and("game").`is`(game).and("contentId").`is`(contentId).and("quotaKey").`is`(quotaKey))
        if (quantity == 0) {
            template.remove(query, LedgerPurchase::class.java)
            return null
        }
        val existing = template.findOne(query, LedgerPurchase::class.java)
        if (existing?.purchasedQty == quantity) return existing.updatedAt
        val now = Instant.ofEpochMilli(System.currentTimeMillis())
        template.upsert(query, Update().set("purchasedQty", quantity).set("updatedAt", now), LedgerPurchase::class.java)
        return now
    }

    fun existsByUserIdAndAccountId(userId: String, accountId: String): Boolean =
        template.exists(Query(owner(userId, accountId)), LedgerPurchase::class.java)

    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String) {
        template.remove(Query(owner(userId, accountId)), LedgerPurchase::class.java)
    }

    private fun owner(userId: String, accountId: String) = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
}

@Component
@Profile("!test")
class LedgerPurchaseIndexes(private val repository: LedgerPurchaseRepository) {
    @PostConstruct
    fun createIndexes() = repository.createIndexes()
}

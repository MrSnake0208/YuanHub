package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.RedeemCode
import com.lhs.share.hub.repository.entity.RedeemCodeRecord
import jakarta.annotation.PostConstruct
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Sort
import org.springframework.data.domain.Sort.Direction.ASC
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.index.Index
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Repository
import java.time.Instant

@Repository
class RedeemCodeRepository(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    @PostConstruct
    fun createIndexes() {
        template.indexOps(RedeemCode::class.java).createIndex(
            Index().on("game", ASC).on("code", ASC).named("redeem_code_game_code").unique(),
        )
        template.indexOps(RedeemCodeRecord::class.java).createIndex(
            Index().on("userId", ASC).on("accountId", ASC).on("codeId", ASC).named("redeem_code_record_owner_code").unique(),
        )
    }

    fun available(game: String, now: Instant, eventId: String?): List<RedeemCode> {
        val query = Query.query(Criteria.where("game").`is`(game).and("enabled").`is`(true))
            .addCriteria(
                Criteria().andOperator(
                    Criteria().orOperator(Criteria.where("startAt").`is`(null), Criteria.where("startAt").lte(now)),
                    Criteria().orOperator(Criteria.where("expireAt").`is`(null), Criteria.where("expireAt").gt(now)),
                ),
            )
        eventId?.let { query.addCriteria(Criteria.where("eventId").`is`(it)) }
        return template.find(query, RedeemCode::class.java)
    }

    fun list(game: String?): List<RedeemCode> {
        val query = Query().with(Sort.by(Sort.Direction.DESC, "createdAt", "_id"))
        if (game != null) query.addCriteria(Criteria.where("game").`is`(game))
        return template.find(query, RedeemCode::class.java)
    }

    fun existingCodes(game: String, codes: Collection<String>): Set<String> {
        val query = Query.query(Criteria.where("game").`is`(game).and("code").`in`(codes))
        return template.findDistinct(query, "code", RedeemCode::class.java, String::class.java).toSet()
    }

    fun find(id: String): RedeemCode? = template.findById(id, RedeemCode::class.java)

    fun insert(code: RedeemCode): RedeemCode = template.insert(code)

    fun save(code: RedeemCode): RedeemCode = template.save(code)

    fun redeemedIds(userId: String, accountId: String, game: String, ids: Collection<String>): Set<String> {
        val query = Query.query(owner(userId, accountId).and("game").`is`(game).and("codeId").`in`(ids))
        return template.findDistinct(query, "codeId", RedeemCodeRecord::class.java, String::class.java).toSet()
    }

    fun mark(record: RedeemCodeRecord) {
        val query = Query.query(owner(record.userId, record.accountId).and("codeId").`is`(record.codeId))
        val update = Update().setOnInsert("_id", record.id).setOnInsert("game", record.game).setOnInsert("redeemedAt", record.redeemedAt)
        template.upsert(query, update, RedeemCodeRecord::class.java)
    }

    fun unmark(userId: String, accountId: String, game: String, codeId: String) {
        template.remove(
            Query.query(owner(userId, accountId).and("game").`is`(game).and("codeId").`is`(codeId)),
            RedeemCodeRecord::class.java,
        )
    }

    fun deleteAccount(userId: String, accountId: String) {
        template.remove(Query.query(owner(userId, accountId)), RedeemCodeRecord::class.java)
    }

    private fun owner(userId: String, accountId: String) = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
}

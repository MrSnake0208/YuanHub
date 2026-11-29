package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.OperatorRecord
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.repository.MongoRepository
import java.time.Instant
import java.time.temporal.ChronoUnit

interface OperatorRecordRepository : MongoRepository<OperatorRecord, String>, OperatorRecordPageRepository {
    fun findByUserIdAndAccountIdAndRecordId(userId: String, accountId: String, recordId: String): OperatorRecord?
    fun findByUserIdAndAccountIdOrderByEffectiveAtAsc(userId: String, accountId: String): List<OperatorRecord>
    fun findByUserIdAndAccountIdAndGameOrderByEffectiveAtAsc(userId: String, accountId: String, game: String?): List<OperatorRecord>
    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String)
}

data class OperatorRecordCursor(val effectiveAt: Instant, val recordId: String)

interface OperatorRecordPageRepository {
    fun findPage(
        userId: String,
        accountId: String,
        game: String?,
        from: Instant?,
        to: Instant?,
        after: OperatorRecordCursor?,
        limit: Int,
    ): List<OperatorRecord>
}

class OperatorRecordPageRepositoryImpl(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) :
    OperatorRecordPageRepository {
    override fun findPage(
        userId: String,
        accountId: String,
        game: String?,
        from: Instant?,
        to: Instant?,
        after: OperatorRecordCursor?,
        limit: Int,
    ): List<OperatorRecord> {
        val owner = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
        game?.let { owner.and("game").`is`(it) }
        val first = Instant.ofEpochMilli(Long.MIN_VALUE)
        val last = Instant.ofEpochMilli(Long.MAX_VALUE)
        if ((from != null && from > last) || (to != null && to <= first)) return emptyList()
        val lower = from?.takeIf { it > first }
        val upper = to?.takeIf { it <= last }
        if (lower != null || upper != null || after != null) {
            val time = owner.and("effectiveAt")
            lower?.let { time.gte(ceilToMillis(it)) }
            upper?.let { time.lt(ceilToMillis(it)) }
            // Bound the compound-index scan before applying the tie-breaker.
            after?.let { time.lte(it.effectiveAt) }
        }
        after?.let {
            owner.orOperator(
                Criteria.where("effectiveAt").lt(it.effectiveAt),
                Criteria.where("effectiveAt").`is`(it.effectiveAt).and("recordId").lt(it.recordId),
            )
        }
        val query = Query(owner).with(Sort.by(Sort.Direction.DESC, "effectiveAt", "recordId")).limit(limit)
        return mongo.find(query, OperatorRecord::class.java)
    }

    // BSON dates have millisecond precision. For both ends of [from, to), round the requested boundary up.
    private fun ceilToMillis(time: Instant): Instant {
        val floor = time.truncatedTo(ChronoUnit.MILLIS)
        return if (time.nano == floor.nano) floor else floor.plusMillis(1)
    }
}

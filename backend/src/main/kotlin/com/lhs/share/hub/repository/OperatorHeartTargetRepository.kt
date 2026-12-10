package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.OperatorHeartTarget
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.data.mongodb.repository.MongoRepository
import java.time.Instant

interface OperatorHeartTargetRepository : MongoRepository<OperatorHeartTarget, String>, OperatorHeartTargetRepositoryCustom {
    fun findByUserIdAndAccountIdAndOperatorId(userId: String, accountId: String, operatorId: String): OperatorHeartTarget?
    fun findAllByUserIdAndAccountIdOrderByOperatorIdAsc(userId: String, accountId: String): List<OperatorHeartTarget>
    fun deleteByUserIdAndAccountIdAndOperatorId(userId: String, accountId: String, operatorId: String): Long
    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String)
}

interface OperatorHeartTargetRepositoryCustom {
    fun compareAndSet(
        userId: String,
        accountId: String,
        operatorId: String,
        expectedRevision: Long,
        targetStage: Int,
        awakening: Boolean,
        updatedAt: Instant,
    ): OperatorHeartTarget?

    fun deleteIfRevision(userId: String, accountId: String, operatorId: String, expectedRevision: Long): Boolean
}

class OperatorHeartTargetRepositoryImpl(
    @param:Qualifier("hubMongoTemplate") private val template: MongoTemplate,
) : OperatorHeartTargetRepositoryCustom {
    override fun compareAndSet(
        userId: String,
        accountId: String,
        operatorId: String,
        expectedRevision: Long,
        targetStage: Int,
        awakening: Boolean,
        updatedAt: Instant,
    ): OperatorHeartTarget? = template.findAndModify(
        Query.query(
            Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
                .and("operatorId").`is`(operatorId).and("revision").`is`(expectedRevision),
        ),
        Update().set("targetStage", targetStage).set("awakening", awakening)
            .set("updatedAt", updatedAt).inc("revision", 1),
        FindAndModifyOptions.options().returnNew(true),
        OperatorHeartTarget::class.java,
    )

    override fun deleteIfRevision(userId: String, accountId: String, operatorId: String, expectedRevision: Long): Boolean = template.remove(
        Query.query(
            Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)
                .and("operatorId").`is`(operatorId).and("revision").`is`(expectedRevision),
        ),
        OperatorHeartTarget::class.java,
    ).deletedCount == 1L
}

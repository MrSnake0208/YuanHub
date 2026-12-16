package com.lhs.share.hub.service.media

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.entity.MediaAsset
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Propagation
import org.springframework.transaction.annotation.Transactional
import java.time.Duration
import java.time.Instant

internal val FEEDBACK_UPLOAD_WINDOW: Duration = Duration.ofHours(24)

internal fun unboundFeedback(): Criteria = Criteria.where("feedbackUpload").`is`(true)
    .and("feedbackTicketId").`is`(null)
    .and("privateStorage").`is`(true)
    .and("storageBackend").`is`(null)
    .and("deletedAt").`is`(null)
    .and("status").`is`("ready")
    .and("diagnosticEventId").`is`(null)
    .and("diagnosticExpiresAt").`is`(null)
    .and("contributionRequestKey").`is`(null)
    .and("contributionKind").`is`(null)
    .and("contributionExpiresAt").`is`(null)

@Service
class FeedbackAttachmentBinding(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) {
    /** 与消息同事务，任一引用失效时整组回滚。过期回收也必须竞争同一条媒体记录。 */
    @Transactional(transactionManager = "hubTransactionManager", propagation = Propagation.MANDATORY)
    fun bind(userId: String, ticketId: String, assets: List<MediaAsset>) {
        if (assets.isEmpty()) return
        val now = Instant.now()
        val eligible = unboundFeedback()
            .and("_id").`in`(assets.map { checkNotNull(it.id) })
            .and("ownerUserId").`is`(userId)
            .and("createdAt").gt(now.minus(FEEDBACK_UPLOAD_WINDOW)).lte(now)
        val claimed = mongo.updateMulti(Query(eligible), Update().set("feedbackTicketId", ticketId), MediaAsset::class.java)
        if (claimed.modifiedCount != assets.size.toLong()) {
            throw ApiResultException(400, "附件已失效或已使用，请重新上传")
        }
    }
}

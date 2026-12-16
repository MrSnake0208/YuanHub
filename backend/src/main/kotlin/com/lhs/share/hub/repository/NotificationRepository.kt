package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.hub.repository.entity.NotificationEvent
import com.mongodb.client.model.FindOneAndUpdateOptions
import com.mongodb.client.model.ReturnDocument
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Page
import org.springframework.data.domain.Pageable
import org.springframework.data.mongodb.core.CollectionCallback
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query as MongoQuery
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query
import org.springframework.data.mongodb.repository.Update
import org.springframework.stereotype.Repository
import java.time.Duration
import java.time.Instant
import java.util.Date

internal val NOTIFICATION_RETENTION: Duration = Duration.ofDays(180)

private const val VISIBLE_UNREAD = "{'userId': ?0, 'createdAt': {'\$gt': ?1}, 'readAt': null, '\$nor': [{'refType': 'FEEDBACK', 'refId': {'\$regex': '^rpt_diag_'}}]}"

/**
 * 通知仓储
 *
 * 由 [com.lhs.share.config.mongo.HubMongoConfig] 路由到 hubMongoTemplate,
 * 与主库(MaaBackend)仓储互不影响。
 */
interface NotificationRepository : MongoRepository<Notification, String> {

    /**
     * 按用户分页查询通知(按创建时间倒序)
     */
    @Query("{'userId': ?0, 'createdAt': {'\$gt': ?1}, '\$nor': [{'refType': 'FEEDBACK', 'refId': {'\$regex': '^rpt_diag_'}}]}", sort = "{'createdAt': -1}")
    fun findByUserIdOrderByCreatedAtDesc(userId: String, cutoff: Instant, pageable: Pageable): Page<Notification>

    /**
     * 按用户分页查询未读通知(按创建时间倒序)
     */
    @Query(
        VISIBLE_UNREAD,
        sort = "{'createdAt': -1}",
    )
    fun findByUserIdAndReadAtIsNullOrderByCreatedAtDesc(userId: String, cutoff: Instant, pageable: Pageable): Page<Notification>

    /**
     * 统计用户未读通知数
     */
    @Query(VISIBLE_UNREAD, count = true)
    fun countByUserIdAndReadAtIsNull(userId: String, cutoff: Instant): Long

    @Query(VISIBLE_UNREAD)
    @Update("{'\$set': {'readAt': ?2}}")
    fun markVisibleUnreadAsRead(userId: String, cutoff: Instant, readAt: Instant): Int

    fun findByRefTypeAndRefIdAndReadAtIsNull(refType: String, refId: String): List<Notification>
}

@Repository
class NotificationQueries(
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
) {
    /** 同一未读卡只更新一次。首次命中旧文档时，把原有正文保留为第一条事件。 */
    fun merge(row: Notification, kinds: Set<String>, event: NotificationEvent): Notification {
        val filter = Document("userId", row.userId)
            .append("refType", row.refType)
            .append("refId", row.refId)
            .append("kind", Document("\$in", kinds.toList()))
            .append("readAt", null)
            .append("createdAt", Document("\$gt", Date.from(row.createdAt.minus(NOTIFICATION_RETENTION))))
        val original = Document("kind", "\$kind").append("summary", "\$body").append("createdAt", "\$createdAt")
        val existing = Document("\$ne", listOf(Document("\$type", "\$createdAt"), "missing"))
        val legacy = Document("\$cond", listOf(existing, listOf(original), emptyList<Any>()))
        val previous = Document("\$ifNull", listOf("\$events", legacy))
        val count = Document("\$ifNull", listOf("\$eventCount", Document("\$size", previous)))
        // 用户文本即使以 $ 开头也只能作为字面值写入聚合更新。
        val incoming = Document("\$literal", listOf(mongo.converter.convertToMongoType(event)))
        val events = Document("\$concatArrays", listOf(previous, incoming))
        val fields = Document("_id", Document("\$ifNull", listOf("\$_id", row.id)))
            .append("kind", row.kind)
            .append("title", Document("\$literal", row.title))
            .append("body", Document("\$literal", row.body))
            .append("createdAt", Date.from(row.createdAt))
            .append("messageIndex", row.messageIndex)
            .append("eventCount", Document("\$add", listOf(count, 1)))
            .append("events", Document("\$slice", listOf(events, -20)))
        val options = FindOneAndUpdateOptions()
            .sort(Document("createdAt", -1).append("_id", -1))
            .upsert(true)
            .returnDocument(ReturnDocument.AFTER)
        val saved = mongo.execute(
            Notification::class.java,
            CollectionCallback { collection -> collection.findOneAndUpdate(filter, listOf(Document("\$set", fields)), options) },
        )
        return mongo.converter.read(Notification::class.java, checkNotNull(saved))
    }

    fun visible(userId: String, manageKinds: Set<String>, side: String?, unreadOnly: Boolean): MongoQuery {
        val criteria = Criteria.where("userId").`is`(userId).and("createdAt").gt(Instant.now().minus(NOTIFICATION_RETENTION))
            .norOperator(Criteria.where("refType").`is`("FEEDBACK").and("refId").regex("^rpt_diag_"))
        if (unreadOnly) criteria.and("readAt").`is`(null)
        when (side) {
            "manage" -> criteria.and("kind").`in`(manageKinds)
            "personal" -> criteria.and("kind").nin(manageKinds)
        }
        return MongoQuery(criteria)
    }

    fun count(query: MongoQuery): Long = mongo.count(query, Notification::class.java)

    fun find(query: MongoQuery, pageable: Pageable): List<Notification> =
        mongo.find(query.with(pageable), Notification::class.java)

    fun tickets(ids: Set<String>): Map<String, FeedbackTicket> {
        if (ids.isEmpty()) return emptyMap()
        val query = MongoQuery(Criteria.where("_id").`in`(ids))
        query.fields().include("type", "category", "area", "workArea", "content", "reporterUserId", "status", "closedAt")
        return mongo.find(query, FeedbackTicket::class.java).associateBy { checkNotNull(it.id) }
    }
}

package com.lhs.share.hub.service.media

import com.lhs.share.hub.repository.NOTIFICATION_RETENTION
import com.lhs.share.hub.repository.entity.FeedbackAgentReview
import com.lhs.share.hub.repository.entity.FeedbackSupport
import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.FeedbackWorkflowEvent
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.hub.repository.entity.PanelContributionSubmission
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.transaction.support.TransactionTemplate
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset

/** 手工、逐项处置。没有调度、启动钩子或 HTTP 入口。盘点不遍历或输出正文、路径及身份。 */
internal class FeedbackRetention(private val mongo: MongoTemplate, private val privateRoot: Path) {
    private val transactions = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))

    private fun device(now: Instant) = Criteria.where("source").`is`(null)
        .and("createdAt").lte(now.minus(Duration.ofDays(30)))
        .orOperator(Criteria.where("clientInfo").ne(null), Criteria.where("diagnostics").ne(null))

    private fun upload(now: Instant) = unboundFeedback().and("createdAt").lte(now.minus(FEEDBACK_UPLOAD_WINDOW))

    private fun closed(now: Instant): Criteria {
        // 从结单日正向加一年，闰年 2 月 29 日在下一年 2 月 28 日同刻截止。
        val due = org.bson.Document("\$dateAdd", org.bson.Document("startDate", "\$closedAt").append("unit", "year").append("amount", 1))
        return Criteria.where("source").`is`(null).and("status").`in`("RESOLVED", "DISMISSED")
            .and("closedAt").type(9)
            .and("\$expr").`is`(org.bson.Document("\$lte", listOf(due, java.util.Date.from(now))))
    }

    private fun staged() = Criteria.where("feedbackUpload").`is`(true).and("status").`is`("retiring").and("deletedAt").ne(null)

    fun inspect(now: Instant): Map<String, Long> = mapOf(
        "device" to mongo.count(Query(device(now)), FeedbackTicket::class.java),
        "ticket" to mongo.count(Query(closed(now)), FeedbackTicket::class.java),
        "upload" to mongo.count(Query(upload(now)), MediaAsset::class.java),
        "retry" to mongo.count(Query(staged()), MediaAsset::class.java),
        "notification" to mongo.count(Query(notification(now)), Notification::class.java),
        "unknownClosure" to mongo.count(
            Query(Criteria.where("source").`is`(null).and("status").`in`("RESOLVED", "DISMISSED").and("closedAt").`is`(null)),
            FeedbackTicket::class.java,
        ),
        "reviewedContribution" to mongo.count(
            Query(
                Criteria().orOperator(
                    Criteria.where("status").`in`("accepted", "reshoot", "duplicate").and("reviewedAt").lte(now.minus(Duration.ofDays(180))),
                    Criteria.where("status").`is`("withdrawn").and("withdrawnAt").lte(now.minus(Duration.ofDays(180))),
                ),
            ),
            PanelContributionSubmission::class.java,
        ),
        "pendingDiagnostic" to mongo.count(
            Query(Criteria.where("diagnosticEventId").ne(null).and("status").`is`("pending")),
            MediaAsset::class.java,
        ),
    )

    private fun notification(now: Instant): Criteria {
        val cutoff = now.minus(NOTIFICATION_RETENTION)
        return Criteria().orOperator(Criteria.where("createdAt").lte(cutoff), Criteria.where("events.createdAt").lte(cutoff))
    }

    fun retire(action: String, id: String, now: Instant) {
        require(id.isNotBlank() && now <= Instant.now())
        val files = mutableListOf<MediaAsset>()
        transactions.executeWithoutResult {
            when (action) {
                "device" -> {
                    val query = Query(device(now).and("_id").`is`(id))
                    val update = Update().unset("clientInfo").unset("diagnostics")
                    check(mongo.updateFirst(query, update, FeedbackTicket::class.java).modifiedCount == 1L)
                }
                "notification" -> {
                    val query = Query(notification(now).and("_id").`is`(id))
                    val row = checkNotNull(mongo.findOne(query, Notification::class.java))
                    val cutoff = now.minus(NOTIFICATION_RETENTION)
                    val kept = row.events.filter { it.createdAt > cutoff }
                    if (row.createdAt <= cutoff) {
                        check(kept.isEmpty())
                        mongo.remove(query, Notification::class.java)
                    } else {
                        check(kept.isNotEmpty())
                        mongo.updateFirst(query, Update().set("events", kept).set("eventCount", kept.size), Notification::class.java)
                    }
                }
                "upload" -> {
                    val asset = checkNotNull(mongo.findOne(Query(upload(now).and("_id").`is`(id)), MediaAsset::class.java))
                    stage(asset, now)
                    files += asset
                }
                "retry" -> files += checkNotNull(mongo.findOne(Query(staged().and("_id").`is`(id)), MediaAsset::class.java))
                "ticket" -> {
                    val query = Query(closed(now).and("_id").`is`(id))
                    val ticket = checkNotNull(mongo.findOne(query, FeedbackTicket::class.java))
                    val ended = checkNotNull(ticket.closedAt)
                    check(ended >= ticket.createdAt && ended.atZone(ZoneOffset.UTC).plusYears(1).toInstant() <= now)
                    check(ticket.visibility in setOf(null, "PRIVATE") && ticket.mergedIntoId == null && ticket.mergedCount == 0)
                    check(!mongo.exists(Query(Criteria.where("mergedIntoId").`is`(id)), FeedbackTicket::class.java))
                    val authors = ticket.messages.flatMap { message ->
                        (message.images.map { it.id } + message.files.map { it.id }).map { it to message.authorUserId }
                    }
                    files += mongo.find(Query(Criteria.where("feedbackTicketId").`is`(id)), MediaAsset::class.java)
                    check(authors.size == files.size && authors.toSet() == files.map { it.id to it.ownerUserId }.toSet())
                    check(mongo.remove(query, FeedbackTicket::class.java).deletedCount == 1L)
                    files.forEach { stage(it, now) }
                    val linked = Query(Criteria.where("ticketId").`is`(id))
                    mongo.remove(linked, FeedbackAgentReview::class.java)
                    mongo.remove(linked, FeedbackWorkflowEvent::class.java)
                    mongo.remove(Query(Criteria.where("feedbackId").`is`(id)), FeedbackSupport::class.java)
                    mongo.remove(Query(Criteria.where("refType").`is`("FEEDBACK").and("refId").`is`(id)), Notification::class.java)
                }
                else -> error("Unknown retention operation")
            }
        }
        // 事务提交后才清字节。失败保留不可重新绑定的记录，供单独重试。
        files.forEach { finish(it) }
    }

    private fun verifyExclusive(asset: MediaAsset) {
        check(asset.hasFeedbackStorageKey() && asset.diagnosticExpiresAt == null && asset.contributionKind == null &&
            asset.contributionExpiresAt == null)
        val refs = Criteria().orOperator(Criteria.where("messages.images.id").`is`(asset.id), Criteria.where("messages.files.id").`is`(asset.id))
        check(!mongo.exists(Query(refs), FeedbackTicket::class.java))
        check(!mongo.exists(Query(Criteria.where("mediaIds").`is`(asset.id)), PanelContributionSubmission::class.java))
        check(mongo.count(Query(Criteria.where("storagePath").`is`(asset.storagePath)), MediaAsset::class.java) == 1L)
    }

    private fun stage(asset: MediaAsset, now: Instant) {
        verifyExclusive(asset)
        checkedFile(asset, allowMissing = false)
        val query = Query(Criteria.where("_id").`is`(asset.id).and("status").`is`("ready").and("deletedAt").`is`(null))
        val update = Update().set("deletedAt", now).set("status", "retiring")
        check(mongo.updateFirst(query, update, MediaAsset::class.java).modifiedCount == 1L)
    }

    private fun finish(asset: MediaAsset) {
        val query = Query(staged().and("_id").`is`(asset.id).and("storagePath").`is`(asset.storagePath))
        val staged = checkNotNull(mongo.findOne(query, MediaAsset::class.java))
        verifyExclusive(staged)
        Files.deleteIfExists(checkedFile(staged, allowMissing = asset.status == "retiring"))
        check(mongo.remove(query, MediaAsset::class.java).deletedCount == 1L)
    }

    private fun checkedFile(asset: MediaAsset, allowMissing: Boolean): Path {
        check(Files.isDirectory(privateRoot) && privateRoot.toRealPath() == privateRoot)
        val file = privateRoot.resolve(asset.storagePath)
        if (!allowMissing || !Files.notExists(file, LinkOption.NOFOLLOW_LINKS)) {
            check(Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS) && Files.size(file) == asset.size)
        }
        return file
    }
}

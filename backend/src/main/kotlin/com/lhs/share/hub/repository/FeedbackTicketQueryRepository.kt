package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.FeedbackTicket
import com.lhs.share.hub.repository.entity.Notification
import com.lhs.share.hub.service.report.FeedbackArea
import com.lhs.share.hub.service.report.FeedbackProduct
import com.lhs.share.hub.service.report.FeedbackType
import com.lhs.share.hub.service.report.FeedbackVisibility
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Page
import org.springframework.data.domain.PageImpl
import org.springframework.data.domain.Pageable
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Repository
import java.time.Instant
import java.util.regex.Pattern
import java.util.stream.Stream

@Repository
class FeedbackTicketQueryRepository(
    @param:Qualifier("hubMongoTemplate") private val template: MongoTemplate,
) {
    private fun retained(): Criteria {
        val deadline = Document("\$dateAdd", Document("startDate", "\$closedAt").append("unit", "year").append("amount", 1))
        return Criteria().orOperator(
            Criteria.where("closedAt").`is`(null),
            Criteria.where("\$expr").`is`(Document("\$gt", listOf(deadline, java.util.Date.from(Instant.now())))),
        )
    }

    fun search(
        reporterUserId: String?,
        manageableCategories: Set<String>?,
        status: String?,
        type: String?,
        category: String?,
        keyword: String?,
        pageable: Pageable,
        workAreas: Set<String>? = null,
        queue: String? = null,
        knownAreas: Set<String> = FeedbackArea.all,
        diagnosticFilter: FeedbackDiagnosticFilter? = null,
        managementQueue: Boolean = false,
        product: FeedbackProduct? = null,
    ): Page<FeedbackTicket> {
        val filters = mutableListOf<Criteria>()
        filters += retained()
        filters += diagnosticFilter?.criteria().orEmpty()
        filters += Criteria.where("source").ne("maayuan_diagnostic")
        reporterUserId?.let { filters += Criteria.where("reporterUserId").`is`(it) }
        manageableCategories?.let { filters += workAreaSetCriteria(it, knownAreas) }
        workAreas?.let { filters += workAreaSetCriteria(it, knownAreas) }
        when (queue) {
            "PENDING", "FOLLOWING" -> {
                filters += Criteria.where("status").`is`("OPEN")
                filters += Criteria.where("mergedIntoId").`is`(null)
                if (managementQueue) filters += Criteria.where("parking").`is`(null)
                filters += needsReplyCriteria(expected = queue == "PENDING")
            }
            "PARKED" -> filters += Criteria().andOperator(
                Criteria.where("status").`is`("OPEN"),
                Criteria.where("mergedIntoId").`is`(null),
                Criteria.where("parking.at").ne(null),
            )
            "CLOSED" -> filters += Criteria().andOperator(
                Criteria.where("status").ne("OPEN"),
                Criteria.where("mergedIntoId").`is`(null),
            )
            "ALL" -> if (keyword.isNullOrBlank()) filters += Criteria.where("mergedIntoId").`is`(null)
            null -> Unit
            else -> throw IllegalArgumentException("Unknown workflow queue: $queue")
        }
        status?.let { filters += Criteria.where("status").`is`(it) }
        type?.let { filters += typeCriteria(it) }
        category?.let { filters += workAreaSetCriteria(setOf(it), knownAreas) }
        product?.let { filters += productCriteria(it, knownAreas) }
        keyword?.takeIf { it.isNotBlank() }?.let { value ->
            val pattern = Pattern.compile(Pattern.quote(value.trim()), Pattern.CASE_INSENSITIVE)
            filters += Criteria().orOperator(
                Criteria.where("content").regex(pattern),
                Criteria.where("_id").regex(pattern),
            )
        }

        val criteria = if (filters.isEmpty()) Criteria() else Criteria().andOperator(*filters.toTypedArray())
        val countQuery = Query(criteria)
        val total = template.count(countQuery, FeedbackTicket::class.java)
        val items = template.find(Query(criteria).with(pageable), FeedbackTicket::class.java)
        if (diagnosticFilter?.includeCounts == true) {
            return FeedbackDiagnosticPage(items, pageable, total, diagnosticCounts(criteria))
        }
        return PageImpl(items, pageable, total)
    }

    fun unreadReplyProducts(userId: String, knownAreas: Set<String>): List<String> {
        val unreadReplies = Query(
            Criteria.where("userId").`is`(userId)
                .and("readAt").`is`(null)
                .and("createdAt").gt(Instant.now().minus(NOTIFICATION_RETENTION))
                .and("refType").`is`("FEEDBACK")
                .orOperator(
                    Criteria.where("kind").`is`("FEEDBACK_REPLY"),
                    Criteria.where("events").elemMatch(
                        Criteria.where("kind").`is`("FEEDBACK_REPLY").and("createdAt").gt(Instant.now().minus(NOTIFICATION_RETENTION)),
                    ),
                ),
        )
        val refs = template.findDistinct(
            unreadReplies,
            "refId",
            Notification::class.java,
            String::class.java,
        )
        if (refs.isEmpty()) return emptyList()
        return FeedbackProduct.entries.filter { product ->
            val query = Query(
                Criteria().andOperator(
                    retained(),
                    Criteria.where("_id").`in`(refs),
                    Criteria.where("reporterUserId").`is`(userId),
                    Criteria.where("source").ne("maayuan_diagnostic"),
                    productCriteria(product, knownAreas),
                ),
            )
            template.exists(query, FeedbackTicket::class.java)
        }.map { it.key }
    }

    data class UnreadCandidate(
        val id: String,
        val teamReadReporterIndex: Int,
        val messages: List<Message> = emptyList(),
        val workArea: String? = null,
        val area: String? = null,
        val category: String? = null,
    ) {
        data class Message(val id: String?, val senderKind: String?)
    }

    fun unreadCandidates(areas: Set<String>, knownAreas: Set<String>): Stream<UnreadCandidate> {
        val query = Query(
            Criteria().andOperator(
                retained(),
                workAreaSetCriteria(areas, knownAreas),
                Criteria.where("source").ne("maayuan_diagnostic"),
                Criteria.where("status").`in`("OPEN", null),
                Criteria.where("mergedIntoId").`is`(null),
                Criteria.where("parking").`is`(null),
                Criteria.where("teamReadReporterIndex").ne(null),
            ),
        )
        query.fields().include("_id", "teamReadReporterIndex", "messages.id", "messages.senderKind", "workArea", "area", "category")
        return template.stream(query, UnreadCandidate::class.java, template.getCollectionName(FeedbackTicket::class.java))
    }

    // Same last REPORTER/ADMIN message rule as FeedbackWorkflow.needsReply.
    private fun needsReplyCriteria(expected: Boolean = true): Criteria {
        val lastSpeaker = Document(
            "\$arrayElemAt",
            listOf(
                Document(
                    "\$filter",
                    Document("input", Document("\$ifNull", listOf("\$messages.senderKind", emptyList<String>())))
                        .append("as", "kind")
                        .append("cond", Document("\$in", listOf("\$\$kind", listOf("REPORTER", "ADMIN")))),
                ),
                -1,
            ),
        )
        return Criteria.where("\$expr").`is`(
            Document(
                if (expected) "\$eq" else "\$ne",
                listOf(Document("\$ifNull", listOf(lastSpeaker, "")), "REPORTER"),
            ),
        )
    }

    private fun diagnosticCounts(criteria: Criteria): Map<String, Map<String, Long>> {
        val fields = mapOf(
            "source" to "source",
            "feature" to "diagnosticReport.feature",
            "outcome" to "diagnosticReport.outcome",
            "issue_code" to "diagnosticReport.issueCodes",
            "reason" to "diagnosticReport.issues.reason",
            "operator_id" to "diagnosticReport.operatorIds",
            "resource_version" to "diagnosticReport.resourceVersion",
        )
        val facets = Document()
        fields.forEach { (name, path) ->
            val stages = mutableListOf<Document>()
            if (name == "issue_code" || name == "operator_id") stages += Document("\$unwind", "\$$path")
            if (name == "reason") {
                stages += Document("\$unwind", "\$diagnosticReport.issues")
                stages += Document("\$group", Document("_id", Document("ticket", "\$_id").append("reason", "\$$path")))
            }
            val groupId = when (name) {
                "source" -> Document("\$ifNull", listOf("\$source", "manual"))
                "reason" -> "\$_id.reason"
                else -> "\$$path"
            }
            stages += Document("\$group", Document("_id", groupId).append("count", Document("\$sum", 1)))
            stages += Document("\$match", Document("_id", Document("\$ne", null)))
            stages += Document("\$sort", Document("count", -1).append("_id", 1))
            stages += Document("\$limit", 50)
            facets[name] = stages
        }
        val result = template.getCollection("feedback_tickets").aggregate(
            listOf(Document("\$match", Query(criteria).queryObject), Document("\$facet", facets)),
        ).first() ?: return emptyMap()
        return fields.keys.associateWith { name ->
            result.getList(name, Document::class.java).orEmpty().associate { it.getString("_id") to (it["count"] as Number).toLong() }
        }
    }

    /** 原子 +1 支持数;visibility 已在查询中限制为 PUBLIC。 */
    fun incrementSupportCount(ticketId: String): FeedbackTicket? = template.findAndModify(
        Query(Criteria.where("_id").`is`(ticketId).and("visibility").`is`(FeedbackVisibility.PUBLIC)),
        Update().inc("supportCount", 1),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /**
     * 定向更新公开字段,避免覆盖并发的消息/状态写入。
     */
    fun setPublicInfo(
        ticketId: String,
        visibility: String,
        publicTitle: String?,
        publicSummary: String?,
        publicStatus: String?,
        publishedAt: Instant?,
        publicUpdatedAt: Instant,
        completedAt: Instant? = null,
    ): FeedbackTicket? = template.findAndModify(
        Query(
            Criteria().andOperator(
                Criteria.where("_id").`is`(ticketId).and("mergedIntoId").`is`(null),
                if (visibility == FeedbackVisibility.PUBLIC) nonReportCriteria() else Criteria(),
            ),
        ),
        Update()
            .set("visibility", visibility)
            .set("publicTitle", publicTitle)
            .set("publicSummary", publicSummary)
            .set("publicStatus", publicStatus)
            .set("publishedAt", publishedAt)
            .set("publicUpdatedAt", publicUpdatedAt)
            .set("completedAt", completedAt),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /** 定向更新公开状态与完成时间。 */
    fun setPublicStatus(ticketId: String, publicStatus: String, publicUpdatedAt: Instant, completedAt: Instant?): FeedbackTicket? =
        template.findAndModify(
            Query(Criteria.where("_id").`is`(ticketId).and("mergedIntoId").`is`(null)),
            Update()
                .set("publicStatus", publicStatus)
                .set("publicUpdatedAt", publicUpdatedAt)
                .set("completedAt", completedAt),
            FindAndModifyOptions.options().returnNew(true),
            FeedbackTicket::class.java,
        )

    /** 定向写入合并指向并取消搁置；源记录保留。 */
    fun setMergedInto(ticketId: String, targetTicketId: String): FeedbackTicket? = template.findAndModify(
        Query(
            Criteria().andOperator(
                Criteria.where("_id").`is`(ticketId),
                Criteria.where("mergedIntoId").`is`(null),
                Criteria.where("mergedCount").`in`(0, null),
                Criteria.where("status").`is`("OPEN"),
            ),
        ),
        Update().set("mergedIntoId", targetTicketId).unset("parking"),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /** 定向修改反馈类型。 */
    fun setType(ticketId: String, type: String): FeedbackTicket? = template.findAndModify(
        Query(
            Criteria().andOperator(
                Criteria.where("_id").`is`(ticketId).and("mergedIntoId").`is`(null),
                nonReportCriteria(),
                if (type == FeedbackType.REPORT) Criteria.where("visibility").ne(FeedbackVisibility.PUBLIC) else Criteria(),
            ),
        ),
        Update().set("type", type),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /** 定向写入目标/完成版本与展示名快照。 */
    fun setVersions(
        ticketId: String,
        targetVersionId: String?,
        targetVersionLabel: String?,
        completedVersionId: String?,
        completedVersionLabel: String?,
    ): FeedbackTicket? = template.findAndModify(
        Query(Criteria.where("_id").`is`(ticketId).and("mergedIntoId").`is`(null)),
        Update()
            .set("targetVersionId", targetVersionId)
            .set("targetVersionLabel", targetVersionLabel)
            .set("completedVersionId", completedVersionId)
            .set("completedVersionLabel", completedVersionLabel),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /** 原子累加主反馈的合并数量。 */
    fun incrementMergedCount(ticketId: String): FeedbackTicket? = template.findAndModify(
        Query(Criteria.where("_id").`is`(ticketId).and("mergedIntoId").`is`(null).and("status").`is`("OPEN")),
        Update().inc("mergedCount", 1).unset("parking"),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )

    /** Match the same valid-area, valid-category, OTHER precedence as detail authorization. */
    private fun categorySetCriteria(categories: Set<String>, knownAreaKeys: Set<String>): Criteria {
        if (categories.isEmpty()) return Criteria.where("_id").`in`(emptyList<String>())
        val knownAreas = normalizedValues(knownAreaKeys)
        val requested = normalizedValues(categories)
        val branches = mutableListOf(
            Criteria.where("area").regex(requested),
            Criteria().andOperator(
                Criteria.where("area").not().regex(knownAreas),
                Criteria.where("category").regex(requested),
            ),
        )
        if (FeedbackArea.OTHER in categories) {
            branches += Criteria().andOperator(
                Criteria.where("area").not().regex(knownAreas),
                Criteria.where("category").not().regex(knownAreas),
            )
        }
        return Criteria().orOperator(*branches.toTypedArray())
    }

    private fun workAreaSetCriteria(areas: Set<String>, knownAreas: Set<String>): Criteria {
        if (areas.isEmpty()) return Criteria.where("_id").`in`(emptyList<String>())
        return Criteria().orOperator(
            Criteria.where("workArea").`in`(areas),
            Criteria().andOperator(Criteria.where("workArea").`is`(null), categorySetCriteria(areas.intersect(knownAreas), knownAreas)),
        )
    }

    private fun productCriteria(product: FeedbackProduct, knownAreas: Set<String>): Criteria =
        product.category?.let { workAreaSetCriteria(setOf(it), knownAreas) }
            ?: Criteria().norOperator(workAreaSetCriteria(FeedbackProduct.partnerCategories, knownAreas))

    /** 查询层排除举报，避免列表总数、相似召回和版本反查泄露历史误公开数据。 */
    private fun nonReportCriteria(): Criteria = Criteria().norOperator(
        Criteria.where("source").`is`("maayuan_diagnostic"),
        Criteria.where("type").regex("^\\s*REPORT\\s*$", "i"),
        Criteria().andOperator(
            Criteria.where("type").regex("^\\s*FEEDBACK\\s*$", "i"),
            Criteria.where("category").regex("^\\s*REPORT\\s*$", "i"),
        ),
    )

    private fun typeCriteria(type: String): Criteria {
        if (type == FeedbackType.LEGACY_FEEDBACK) {
            return Criteria().andOperator(
                Criteria.where("type").regex(normalizedValues(setOf(type))),
                Criteria.where("category").not().regex(normalizedValues(FeedbackType.all)),
            )
        }
        return Criteria().orOperator(
            Criteria.where("type").regex(normalizedValues(setOf(type))),
            Criteria().andOperator(
                Criteria.where("type").regex(normalizedValues(setOf(FeedbackType.LEGACY_FEEDBACK))),
                Criteria.where("category").regex(normalizedValues(setOf(type))),
            ),
        )
    }

    private fun normalizedValues(values: Set<String>): Pattern = Pattern.compile(
        "^\\s*(?:" + values.joinToString("|") { Pattern.quote(it) } + ")\\s*$",
        Pattern.CASE_INSENSITIVE,
    )

    /**
     * Only save mutations based on the still-current snapshot. Message count and
     * status also guard writes within the same Mongo millisecond. Missing legacy
     * timestamps/messages remain writable; no document migration is required.
     */
    fun saveIfUnchanged(previous: FeedbackTicket, updated: FeedbackTicket): FeedbackTicket? {
        val messageBoundary = if (previous.messages.isEmpty()) {
            Criteria().orOperator(Criteria.where("messages").size(0), Criteria.where("messages").`is`(null))
        } else {
            Criteria.where("messages").size(previous.messages.size)
        }
        val query = Query(
            Criteria().andOperator(
                retained(),
                Criteria.where("_id").`is`(checkNotNull(previous.id)),
                Criteria.where("status").`is`(previous.status),
                Criteria.where("mergedIntoId").`is`(previous.mergedIntoId),
                Criteria.where("parking.at").`is`(previous.parking?.at),
                messageBoundary,
                Criteria().orOperator(
                    Criteria.where("updatedAt").`is`(previous.updatedAt),
                    Criteria.where("updatedAt").exists(false),
                ),
            ),
        )
        val update = Update()
            .set("messages", updated.messages)
            .set("lastMessageSender", updated.lastMessageSender)
            .set("hasAdminReply", updated.hasAdminReply)
            .set("adminReply", updated.adminReply)
            .set("status", updated.status)
            .set("closedAt", updated.closedAt)
            .set("workArea", updated.workArea)
            .set("category", updated.category)
            .set("area", updated.area)
            .set("handlerUserId", updated.handlerUserId)
            .set("handledAt", updated.handledAt)
            .set("updatedAt", updated.updatedAt)
        if (updated.parking != previous.parking) {
            if (updated.parking == null) update.unset("parking") else update.set("parking", updated.parking)
        }
        if (updated.publicStatus != previous.publicStatus || updated.completedAt != previous.completedAt ||
            updated.publicUpdatedAt != previous.publicUpdatedAt
        ) {
            query.addCriteria(
                Criteria.where("visibility").`is`(previous.visibility)
                    .and("publicStatus").`is`(previous.publicStatus)
                    .and("publicUpdatedAt").`is`(previous.publicUpdatedAt)
                    .and("completedAt").`is`(previous.completedAt),
            )
            update.set("publicStatus", updated.publicStatus)
                .set("completedAt", updated.completedAt)
                .set("publicUpdatedAt", updated.publicUpdatedAt)
        }
        if (updated.teamReadReporterIndex != null &&
            (previous.teamReadReporterIndex == null || updated.teamReadReporterIndex > previous.teamReadReporterIndex)
        ) {
            update.max("teamReadReporterIndex", updated.teamReadReporterIndex)
        }
        return template.findAndModify(query, update, FindAndModifyOptions.options().returnNew(true), FeedbackTicket::class.java)
    }

    fun advanceTeamRead(ticketId: String, messageIndex: Int): FeedbackTicket? = template.findAndModify(
        Query(Criteria.where("_id").`is`(ticketId)),
        Update().max("teamReadReporterIndex", messageIndex),
        FindAndModifyOptions.options().returnNew(true),
        FeedbackTicket::class.java,
    )
}

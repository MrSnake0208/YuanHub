package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.RecruitmentBatch
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.SubAccount
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.aggregation.Aggregation
import org.springframework.data.mongodb.core.aggregation.AggregationOperation
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.stereotype.Repository
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.stream.Stream

@Repository
class YearReviewRepository(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) {
    // Only the journey spans existing accounts. Avoid SubAccount's Instant.now() default for legacy documents.
    fun firstCreatedAt(userId: String): Instant? {
        val query = Query.query(Criteria.where("userId").`is`(userId).and("accountId").ne(null).and("createdAt").ne(null))
            .with(Sort.by("createdAt")).limit(1)
        query.fields().include("createdAt")
        return mongo.findOne(query, Document::class.java, "sub_accounts")?.getDate("createdAt")?.toInstant()
    }

    private fun owner(account: SubAccount) =
        Criteria.where("userId").`is`(account.userId).and("accountId").`is`(account.accountId)

    fun recordDays(
        account: SubAccount,
        from: Instant,
        until: Instant,
        zone: ZoneId,
        poolIds: Set<String>,
    ): Map<String, Map<LocalDate, Long>> {
        val inventory = mutableMapOf<LocalDate, Long>()
        val operators = mutableMapOf<LocalDate, Long>()
        val recruitment = mutableMapOf<LocalDate, Long>()

        // 只在账号和年度内按接收日聚合，不取回快照、校正内容或回执正文。
        fun daily(target: MutableMap<LocalDate, Long>, collection: String, time: String, filter: Criteria) {
            val day = Document("\$dateToString", Document("date", "\$$time").append("format", "%Y-%m-%d").append("timezone", zone.id))
            val match = filter.and(time).gte(from).lt(until).criteriaObject
            val gap = when (collection) {
                "operator_v3_import_records" -> 30 * 60 * 1000L
                "operator_records", "operator_correction_records", "inventory_records" -> 10_000L
                else -> null
            }
            if (gap != null) {
                var previous: Instant? = null
                mongo.getCollection(collection).aggregate(
                    listOf(
                        Document("\$match", match),
                        Document("\$project", Document("_id", 0).append(time, 1)),
                        Document("\$sort", Document(time, 1)),
                    ),
                ).allowDiskUse(true).batchSize(256).forEach { row ->
                    val at = row.getDate(time).toInstant()
                    if (previous?.plusMillis(gap)?.isBefore(at) != false) {
                        target.merge(at.atZone(zone).toLocalDate(), 1L, Math::addExact)
                    }
                    previous = at
                }
                return
            }
            mongo.getCollection(collection).aggregate(
                listOf(
                    Document("\$match", match),
                    Document("\$group", Document("_id", day).append("n", Document("\$sum", 1))),
                ),
            ).forEach { row ->
                target.merge(LocalDate.parse(row.getString("_id")), (row["n"] as Number).toLong(), Math::addExact)
            }
        }
        daily(
            inventory, "inventory_records", "receivedAt",
            owner(account).and("recordType").`in`("stock_snapshot", "reward_delta", "resource_delta").and("transactionId").`is`(null),
        )
        fun game() = owner(account).and("game").`is`(account.game)
        daily(operators, "operator_records", "receivedAt", game().and("recordType").`is`("operator_snapshot"))
        daily(operators, "operator_v3_import_records", "importedAt", game())
        daily(operators, "operator_correction_records", "createdAt", game().and("reason").`is`("manual_correction"))
        daily(
            operators, "operator_upgrade_transaction", "createdAt",
            owner(account).and("undoneAt").`is`(null).and("undoSnapshot.game").`is`(account.game)
                .and("dimension").`in`("level", "elite", "huaji", "awakening"),
        )
        daily(
            recruitment, "recruitment_sync_batches", "committedAt",
            game().and("originalBatchId").`is`(null).and("undoBatchId").`is`(null),
        )
        // 同步以回执为准。交换导入的 import_ 编号跨事件和批次共享，整包仅计一次。
        val imports = mutableMapOf<String, LocalDate>()
        for (collection in listOf("recruitment_events", "recruitment_batches")) {
            fun active(): Criteria {
                val filter = owner(account).and("deletedAt").`is`(null)
                return if (collection == "recruitment_events") {
                    filter.and("poolSnapshot.game").`is`(account.game)
                } else {
                    filter.and("poolId").`in`(poolIds)
                }
            }
            val manual = active().and("importBatchId").`is`(null)
            if (collection == "recruitment_events") manual.and("batchId").`is`(null).and("source").`is`("manual")
            daily(recruitment, collection, "createdAt", manual)
            val match = active().and("importedAt").gte(from).lt(until).and("importBatchId").regex("^import_")
            mongo.getCollection(collection).aggregate(
                listOf(
                    Document("\$match", match.criteriaObject),
                    Document("\$group", Document("_id", "\$importBatchId").append("at", Document("\$min", "\$importedAt"))),
                ),
            ).forEach { row -> imports[row.getString("_id")] = row.getDate("at").toInstant().atZone(zone).toLocalDate() }
        }
        imports.values.forEach { recruitment.merge(it, 1L, Math::addExact) }
        return mapOf("inventory" to inventory, "recruitment" to recruitment, "operators" to operators)
    }

    private fun drawQuery(account: SubAccount, poolIds: Set<String>) =
        owner(account).and("deletedAt").`is`(null).and("poolId").`in`(poolIds)

    fun drawBatches(account: SubAccount, poolIds: Set<String>): Stream<RecruitmentBatch> =
        mongo.stream(Query.query(drawQuery(account, poolIds)), RecruitmentBatch::class.java)

    fun drawEvents(account: SubAccount, poolIds: Set<String>): Stream<RecruitmentEvent> {
        val query = Query.query(drawQuery(account, poolIds).and("poolSnapshot.game").`is`(account.game))
        query.fields().include(
            "userId", "accountId", "eventId", "poolId", "poolSnapshot.game", "poolSnapshot.name",
            "agentSnapshot", "batchId", "pullSpan", "acquiredDate", "createdAt", "sortOrder",
        )
        return mongo.stream(query, RecruitmentEvent::class.java)
    }

    fun latestCoinSnapshot(account: SubAccount, until: Instant): InventoryRecord? {
        val filter = owner(account).and("entityType").`is`("item").and("recordType").`is`("stock_snapshot")
            .and("effectiveAt").lt(until)
            .and("entries.id").`is`("baijinbi")
        val query = Query.query(filter).with(Sort.by(Sort.Direction.DESC, "effectiveAt", "recordId")).limit(1)
        return mongo.findOne(query, InventoryRecord::class.java)
    }

    fun coinMovements(account: SubAccount, after: Instant, until: Instant): Stream<InventoryRecord> {
        val filter = owner(account).and("entityType").`is`("item").and("entries.id").`is`("baijinbi")
            .and("effectiveAt").gt(after).lt(until)
            .and("recordType").`in`("reward_delta", "resource_delta", "consumption_delta")
        val query = Query.query(filter).cursorBatchSize(256)
        query.fields().include("userId", "accountId", "recordId", "recordType", "entityType", "effectiveAt", "producer")
            .elemMatch("entries", Criteria.where("id").`is`("baijinbi"))
        return mongo.stream(query, InventoryRecord::class.java)
    }

    fun stockChanges(account: SubAccount, entity: String, from: Instant, until: Instant): Stream<InventoryRecord> {
        val filter = owner(account).and("entityType").`is`(entity).and("effectiveAt").gte(from).lt(until)
            .and("recordType").`in`("reward_delta", "consumption_delta", "resource_delta", "stock_snapshot")
        val items = Document("input", "\$entries").append("as", "entry")
        val entries = if (entity == "item") {
            filter.and("entries.id").`is`("baijinbi")
            items.append("cond", Document("\$in", listOf("\$\$entry.id", listOf("baijinbi", "fuchuan", "tianjifuchuan"))))
            Document("\$filter", items)
        } else {
            items.append("in", Document("id", "\$\$entry.id").append("count", "\$\$entry.count"))
            Document("\$map", items)
        }
        val projection = Document("_id", 0).append("userId", 1).append("accountId", 1).append("entityType", 1)
            .append("producer", 1).append("recordId", 1).append("recordType", 1).append("transactionId", 1)
            .append("acquisitionChannel", 1).append("resourceRequestIdentity", 1).append("effectiveAt", 1).append("receivedAt", 1)
            .append("snapshot", Document("\$eq", listOf("\$recordType", "stock_snapshot")))
            .append("revision", Document("\$ifNull", listOf("\$resourceRevision", 0)))
            .append("entries", entries)
        val order = Document("effectiveAt", 1).append("snapshot", 1).append("revision", 1).append("receivedAt", 1).append("recordId", 1)
        val pipeline = Aggregation.newAggregation(
            Aggregation.match(filter),
            AggregationOperation { Document("\$project", projection) },
            AggregationOperation { Document("\$sort", order) },
        ).withOptions(Aggregation.newAggregationOptions().allowDiskUse(true).cursorBatchSize(256).build())
        return mongo.aggregateStream(pipeline, "inventory_records", InventoryRecord::class.java)
    }

    // 撤销可发生在次年。缺少旧回执和已明确撤销的升级不能混为一谈。
    fun undoneUpgrades(account: SubAccount, ids: Set<String>): Map<String, Instant> {
        if (ids.isEmpty()) return emptyMap()
        val query = Query.query(owner(account).and("_id").`in`(ids).and("undoneAt").ne(null))
        query.fields().include("_id", "undoneAt")
        return mongo.find(query, Document::class.java, "operator_upgrade_transaction").associate {
            it.getString("_id") to it.getDate("undoneAt").toInstant()
        }
    }
}

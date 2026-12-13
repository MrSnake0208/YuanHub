package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.RecruitmentCatalogPool
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncBatch
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.RecruitmentSyncResult
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.BulkOperations
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Repository

@Repository
class RecruitmentSyncPairRepository(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) {
    fun pair(id: String) = mongo.findById(id, RecruitmentSyncPair::class.java)

    fun catalog(game: String, ids: Set<String>) = mongo.find(
        Query.query(Criteria.where("_id").`in`(ids).and("game").`is`(game)).limit(ids.size),
        RecruitmentCatalogPool::class.java,
    )

    fun bound(pair: RecruitmentSyncPair) = mongo.exists(
        Query.query(
            Criteria.where("userId").`is`(pair.userId).and("accountId").`is`(pair.accountId)
                .and("connectionId").`is`(pair.connectionId).and("game").`is`(pair.game)
                .and("localArchiveId").`is`(pair.localArchiveId).and("replicaId").`is`(pair.replicaId),
        ),
        RecruitmentSyncPair::class.java,
    )

    private fun request(user: String, account: String, request: String) = Query.query(
        Criteria.where("userId").`is`(user).and("accountId").`is`(account).and("requestId").`is`(request),
    )

    fun paired(user: String, account: String, request: String) =
        mongo.findOne(request(user, account, request), RecruitmentSyncPair::class.java)

    fun previewed(user: String, account: String, request: String) =
        mongo.findOne(request(user, account, request), RecruitmentSyncPreview::class.java)

    fun preview(id: String) = mongo.findById(id, RecruitmentSyncPreview::class.java)

    // Unique slots enforce the cap across processes, even when two transactions see the same free slot.
    private fun freeSlot(user: String, type: Class<*>, count: Int): Int? {
        val query = Query.query(Criteria.where("userId").`is`(user)).limit(count)
        query.fields().include("slot").exclude("_id")
        val occupied = mongo.find(query, org.bson.Document::class.java, mongo.getCollectionName(type))
            .mapTo(mutableSetOf()) { it.getInteger("slot") }
        return (0 until count).firstOrNull { it !in occupied }
    }

    fun pairSlot(user: String) = freeSlot(user, RecruitmentSyncPair::class.java, 32)
    fun previewSlot(user: String) = freeSlot(user, RecruitmentSyncPreview::class.java, 8)

    fun insert(pair: RecruitmentSyncPair) = mongo.insert(pair)
    fun insert(preview: RecruitmentSyncPreview) = mongo.insert(preview)

    fun claimPreview(pair: RecruitmentSyncPair): Boolean {
        val match = Criteria.where("_id").`is`(pair.pairId).and("bindingEpoch").`is`(pair.bindingEpoch)
            .and("previewVersion").`is`(pair.previewVersion).and("baseGeneration").`is`(pair.baseGeneration)
            .and("pendingRequestId").`is`(null)
        return mongo.updateFirst(Query.query(match), Update().inc("previewVersion", 1), RecruitmentSyncPair::class.java).matchedCount == 1L
    }

    fun bases(pairId: String, limit: Int) = mongo.stream(
        Query.query(Criteria.where("pairId").`is`(pairId)).limit(limit),
        RecruitmentSyncBase::class.java,
    )

    fun receipt(pair: RecruitmentSyncPair, requestId: String) =
        mongo.findOne(request(pair.userId, pair.accountId, requestId), RecruitmentSyncReceipt::class.java)

    fun claimed(previewId: String) = mongo.exists(
        Query.query(Criteria.where("previewId").`is`(previewId)), RecruitmentSyncReceipt::class.java,
    )

    private fun pairMatch(pair: RecruitmentSyncPair, pending: String?) = Query.query(
        Criteria.where("_id").`is`(pair.pairId).and("connectionId").`is`(pair.connectionId)
            .and("bindingEpoch").`is`(pair.bindingEpoch).and("baseGeneration").`is`(pair.baseGeneration)
            .and("pendingRequestId").`is`(pending),
    )

    fun start(pair: RecruitmentSyncPair, receipt: RecruitmentSyncReceipt, result: RecruitmentSyncResult): Boolean {
        val claim = Update().set("pendingRequestId", receipt.requestId)
        if (mongo.updateFirst(pairMatch(pair, null), claim, RecruitmentSyncPair::class.java).matchedCount != 1L) return false
        mongo.insert(receipt)
        mongo.insert(result)
        return true
    }

    fun result(receipt: RecruitmentSyncReceipt) = mongo.findOne(resultQuery(receipt), RecruitmentSyncResult::class.java)

    private fun resultQuery(receipt: RecruitmentSyncReceipt) = Query.query(
        Criteria.where("_id").`is`(receipt.resultId).and("pairId").`is`(receipt.pairId).and("requestId").`is`(receipt.requestId),
    )

    // Called in the same Hub transaction as the receipt transition. Any failed condition aborts the entire transaction.
    fun finish(
        pair: RecruitmentSyncPair,
        receipt: RecruitmentSyncReceipt,
        localRevision: Long?,
        bases: List<RecruitmentSyncBase>,
    ): Boolean {
        val expected = Query.query(
            Criteria.where("_id").`is`(receipt.syncBatchId).and("status").`is`("WAITING_LOCAL")
                .and("bindingEpoch").`is`(pair.bindingEpoch).and("baseGeneration").`is`(pair.baseGeneration)
                .and("resultDigest").`is`(receipt.resultDigest),
        )
        val transition = Update().set("status", receipt.status).set("ackHash", receipt.ackHash)
            .set("baseGeneration", receipt.baseGeneration)
        if (mongo.updateFirst(expected, transition, RecruitmentSyncReceipt::class.java).matchedCount != 1L) return false
        val release = Update().unset("pendingRequestId").set("baseGeneration", receipt.baseGeneration)
        if (localRevision != null) {
            release.set("confirmedRevision", localRevision).set("confirmedDigest", receipt.resultDigest)
        }
        if (mongo.updateFirst(pairMatch(pair, receipt.requestId), release, RecruitmentSyncPair::class.java).matchedCount != 1L) {
            return false
        }
        writeBases(pair, bases)
        mongo.remove(resultQuery(receipt), RecruitmentSyncResult::class.java)
        return true
    }

    private fun writeBases(pair: RecruitmentSyncPair, bases: List<RecruitmentSyncBase>) {
        if (bases.isNotEmpty()) {
            val bulk = mongo.bulkOps(BulkOperations.BulkMode.ORDERED, RecruitmentSyncBase::class.java)
            bases.forEach { base ->
                val key = Criteria.where("pairId").`is`(pair.pairId).and("objectType").`is`(base.objectType)
                    .and("objectKey").`is`(base.objectKey)
                val data = Update().setOnInsert("_id", base.id).set("localKey", base.localKey).set("commonJson", base.commonJson)
                    .set("aliasOnly", base.aliasOnly).set("localTombstone", base.localTombstone)
                    .set("hubTombstone", base.hubTombstone).set("deducted", base.deducted)
                bulk.upsert(Query.query(key), data)
            }
            bulk.execute()
        }
    }

    fun recordUpload(
        pair: RecruitmentSyncPair,
        receipt: RecruitmentSyncReceipt,
        batch: RecruitmentSyncBatch,
        bases: List<RecruitmentSyncBase>,
    ): Boolean {
        val advance = Update().set("baseGeneration", receipt.baseGeneration)
            .set("confirmedRevision", receipt.expectedLocalRevision).set("confirmedDigest", receipt.expectedLocalDigest)
        if (mongo.updateFirst(pairMatch(pair, null), advance, RecruitmentSyncPair::class.java).matchedCount != 1L) return false
        mongo.insert(receipt)
        mongo.insert(batch)
        writeBases(pair, bases)
        return true
    }

    private fun owner(user: String, account: String) = Criteria.where("userId").`is`(user).and("accountId").`is`(account)

    fun uploads(user: String, account: String, game: String, limit: Int): List<RecruitmentSyncBatch> {
        val query = Query.query(owner(user, account).and("game").`is`(game).and("originalBatchId").`is`(null))
            .with(Sort.by(Sort.Direction.DESC, "committedAt", "syncBatchId")).limit(limit)
        query.fields().exclude("beforeJson").exclude("afterDeductions")
        return mongo.find(query, RecruitmentSyncBatch::class.java)
    }

    fun connectionNames(user: String, account: String, ids: Set<String>): Map<String, String> {
        if (ids.isEmpty()) return emptyMap()
        val query = Query.query(owner(user, account).and("_id").`in`(ids)).limit(ids.size)
        query.fields().include("_id").include("remark")
        return mongo.find(query, org.bson.Document::class.java, "open_api_token").associate {
            it.getString("_id") to it.getString("remark").orEmpty().trim()
        }
    }

    fun batch(user: String, account: String, batchId: String) = mongo.findOne(
        Query.query(owner(user, account).and("syncBatchId").`is`(batchId)), RecruitmentSyncBatch::class.java,
    )

    fun batchRequest(user: String, account: String, id: String) =
        mongo.findOne(request(user, account, id), RecruitmentSyncBatch::class.java)

    fun recordUndo(original: RecruitmentSyncBatch, reverse: RecruitmentSyncBatch): Boolean {
        val match = owner(original.userId, original.accountId).and("syncBatchId").`is`(original.syncBatchId)
            .and("undoBatchId").`is`(null)
        val link = Update().set("undoBatchId", reverse.syncBatchId)
        if (mongo.updateFirst(Query.query(match), link, RecruitmentSyncBatch::class.java).matchedCount != 1L) return false
        mongo.insert(reverse)
        return true
    }

    fun deleteAccount(user: String, account: String) {
        val query = Query.query(owner(user, account))
        val ids = mongo.find(query.limit(32), RecruitmentSyncPair::class.java).map { it.pairId }
        if (ids.isNotEmpty()) {
            val pairs = Query.query(Criteria.where("pairId").`in`(ids))
            mongo.remove(pairs, RecruitmentSyncBase::class.java)
            mongo.remove(pairs, RecruitmentSyncResult::class.java)
        }
        listOf(
            RecruitmentSyncPreview::class.java, RecruitmentSyncReceipt::class.java,
            RecruitmentSyncBatch::class.java, RecruitmentSyncPair::class.java,
        ).forEach { mongo.remove(Query.query(owner(user, account)), it) }
    }
}

package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.index.CompoundIndexes
import org.springframework.data.mongodb.core.index.Indexed
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("recruitment_sync_pairs")
@CompoundIndexes(
    CompoundIndex(
        name = "sync_binding", unique = true,
        def = "{'userId':1,'accountId':1,'connectionId':1,'game':1,'localArchiveId':1,'replicaId':1,'bindingEpoch':1}",
    ),
    CompoundIndex(name = "sync_pair_slot", def = "{'userId':1,'slot':1}", unique = true),
    CompoundIndex(name = "sync_pair_request", def = "{'userId':1,'accountId':1,'requestId':1}", unique = true),
)
data class RecruitmentSyncPair(
    @Id val pairId: String,
    val userId: String,
    val accountId: String,
    val connectionId: String,
    val game: String,
    val archiveEpoch: String,
    val localArchiveId: String,
    val replicaId: String,
    val bindingEpoch: String,
    val requestId: String,
    val requestHash: String,
    val slot: Int,
    val baseGeneration: Long = 0,
    val pendingRequestId: String? = null,
    val confirmedRevision: Long? = null,
    val confirmedDigest: String? = null,
    val previewVersion: Long = 0,
)

@Document("recruitment_sync_bases")
@CompoundIndex(name = "sync_object", def = "{'pairId':1,'objectType':1,'objectKey':1}", unique = true)
data class RecruitmentSyncBase(
    @Id val id: String,
    val pairId: String,
    val objectType: String,
    val objectKey: String,
    val localKey: String,
    val commonJson: String,
    val aliasOnly: Boolean = false,
    val localTombstone: String? = null,
    val hubTombstone: String? = null,
    val deducted: Boolean? = null,
)

@Document("recruitment_sync_previews")
@CompoundIndexes(
    CompoundIndex(name = "sync_preview_request", def = "{'userId':1,'accountId':1,'requestId':1}", unique = true),
    CompoundIndex(name = "sync_preview_slot", def = "{'userId':1,'slot':1}", unique = true),
)
data class RecruitmentSyncPreview(
    @Id val previewId: String,
    val userId: String,
    val accountId: String,
    val pairId: String,
    val requestId: String,
    val requestHash: String,
    val slot: Int,
    val frozenInput: String,
    val responseJson: String,
    @Indexed(name = "sync_preview_expiry", expireAfter = "0s") val expiresAt: Instant,
)

// Keep the claim and idempotency key after both the preview and the temporary result expire.
@Document("recruitment_sync_receipts")
@CompoundIndex(name = "sync_receipt_request", def = "{'userId':1,'accountId':1,'requestId':1}", unique = true)
data class RecruitmentSyncReceipt(
    @Id val syncBatchId: String,
    val userId: String,
    val accountId: String,
    val connectionId: String,
    val pairId: String,
    val bindingEpoch: String,
    val requestId: String,
    val requestHash: String,
    @Indexed(name = "sync_receipt_claim", unique = true) val previewId: String,
    val planHash: String,
    val direction: String,
    val hubRevision: Long,
    val baseGeneration: Long,
    val expectedLocalRevision: Long,
    val expectedLocalDigest: String,
    val resultId: String?,
    val resultDigest: String?,
    val resultExpiresAt: Instant?,
    val groupIds: List<String>,
    val pendingCounts: Map<String, Int>,
    val status: String = "WAITING_LOCAL",
    val ackHash: String? = null,
)

@Document("recruitment_sync_results")
data class RecruitmentSyncResult(
    @Id val resultId: String,
    @Indexed(name = "sync_result_pair") val pairId: String,
    val requestId: String,
    val document: String,
    val baseDeltaJson: String,
    @Indexed(name = "sync_result_expiry", expireAfter = "0s") val expiresAt: Instant,
)

data class RecruitmentSyncPoolChange(
    val groupId: String,
    val poolId: String,
    val catalogPoolId: String,
    val createdPool: Boolean,
    val previousProgress: Long?,
    val progress: Long?,
    val eventIds: List<String>,
    val selection: String,
    val batchIds: List<String> = emptyList(),
    val actions: List<String> = emptyList(),
)

@Document("recruitment_sync_batches")
@CompoundIndexes(
    CompoundIndex(name = "sync_batch_owner", def = "{'userId':1,'accountId':1,'syncBatchId':1}", unique = true),
    CompoundIndex(name = "sync_batch_request", def = "{'userId':1,'accountId':1,'requestId':1}", unique = true),
    CompoundIndex(
        name = "sync_batch_account_history",
        def = "{'userId':1,'accountId':1,'game':1,'originalBatchId':1,'committedAt':-1,'syncBatchId':-1}",
    ),
    CompoundIndex(name = "sync_batch_history", def = "{'connectionId':1,'committedAt':-1,'syncBatchId':-1}"),
)
data class RecruitmentSyncBatch(
    @Id val id: String,
    val syncBatchId: String,
    val userId: String,
    val accountId: String,
    val game: String,
    val connectionId: String,
    val requestId: String,
    val requestHash: String,
    val planHash: String,
    val committedAt: Instant,
    val undoExpiresAt: Instant,
    val beforeRevision: Long,
    val afterRevision: Long,
    val beforeDigest: String,
    val afterDigest: String,
    val before: Long,
    val after: Long,
    val changes: List<RecruitmentSyncPoolChange>,
    val originalBatchId: String? = null,
    val undoBatchId: String? = null,
    val beforeJson: String? = null,
    val afterDeductions: List<String>? = null,
    val actionCounts: Map<String, Int>? = null,
)

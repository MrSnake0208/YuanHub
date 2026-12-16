package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.annotation.JsonProperty
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.repository.RecruitmentSyncPairRepository
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.repository.entity.RecruitmentSyncResult
import org.springframework.http.HttpStatus
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.UUID

internal data class SyncCommit(
    val protocol: String,
    val requestId: String,
    val pairId: String,
    val bindingEpoch: String,
    val previewId: String,
    val planHash: String,
    @param:JsonProperty(required = true) val expectedBaseGeneration: Long,
    @param:JsonProperty(required = true) val expectedHubRevision: Long,
    @param:JsonProperty(required = true) val localRevision: Long,
    val localDigest: String,
)

internal data class SyncAck(
    val protocol: String,
    val requestId: String,
    val pairId: String,
    val bindingEpoch: String,
    val resultId: String,
    val resultDigest: String,
    val outcome: String,
    @param:JsonProperty(required = true) val appliedLocalRevision: Long?,
)

/** All state transitions run in the caller's Hub transaction. No reads of live recruitment facts at ACK time. */
internal class RecruitmentSyncReceipts(
    private val sync: RecruitmentSyncPairRepository,
    private val mapper: ObjectMapper,
) {
    fun current(pair: RecruitmentSyncPair, id: String, authorizeUpload: (() -> Unit)? = null): RecruitmentSyncReceipt? {
        val receipt = sync.receipt(pair, id) ?: return null
        if (receipt.pairId != pair.pairId || receipt.bindingEpoch != pair.bindingEpoch ||
            receipt.connectionId != pair.connectionId || receipt.userId != pair.userId || receipt.accountId != pair.accountId
        ) notFound()
        // 文档、确认与待处理候选只属于下载链。先判方向，禁止未获准的读取顺带推进过期状态。
        when (receipt.direction) {
            "upload" -> (authorizeUpload ?: notFound()).invoke()
            "download", "normalize" -> Unit
            else -> notFound()
        }
        if (receipt.status != "WAITING_LOCAL" || receipt.resultExpiresAt?.isAfter(Instant.now()) == true) return receipt
        val expired = receipt.copy(status = "EXPIRED")
        if (!sync.finish(pair, expired, null, emptyList())) busy()
        return expired
    }

    fun available(pair: RecruitmentSyncPair): RecruitmentSyncPair {
        val pending = pair.pendingRequestId ?: return pair
        if (current(pair, pending)?.status != "EXPIRED") syncConflict("sync_pending", "请先处理待确认结果")
        return pair.copy(pendingRequestId = null)
    }

    fun start(
        pair: RecruitmentSyncPair,
        input: SyncCommit,
        requestHash: String,
        direction: String,
        plan: SyncPlan,
        candidate: SyncCandidate,
    ): JsonNode {
        val expires = Instant.now().truncatedTo(ChronoUnit.MILLIS).plusSeconds(86400)
        val selected = candidate.groupIds.toSet()
        val pending = plan.groups.filter { it.groupId !in selected }.groupingBy { it.status }.eachCount()
        val receipt = RecruitmentSyncReceipt(
            UUID.randomUUID().toString(), pair.userId, pair.accountId, pair.connectionId, pair.pairId, pair.bindingEpoch,
            input.requestId, requestHash, input.previewId, input.planHash, direction, input.expectedHubRevision, pair.baseGeneration,
            input.localRevision, input.localDigest, UUID.randomUUID().toString(), candidate.digest, expires, candidate.groupIds, pending,
        )
        val delta = mapper.writeValueAsString(candidate.bases)
        syncSize(delta.toByteArray().size, 8 * 1024 * 1024)
        val result = RecruitmentSyncResult(checkNotNull(receipt.resultId), pair.pairId, input.requestId, candidate.document, delta, expires)
        if (!sync.start(pair, receipt, result)) busy()
        return response(pair, receipt)
    }

    fun response(pair: RecruitmentSyncPair, receipt: RecruitmentSyncReceipt): JsonNode = mapper.createObjectNode().apply {
        put("protocol", SYNC_PROTOCOL)
        put("request_id", receipt.requestId)
        put("pair_id", pair.pairId)
        put("binding_epoch", pair.bindingEpoch)
        put("account_id", pair.accountId)
        put("game", pair.game)
        put("local_archive_id", pair.localArchiveId)
        put("replica_id", pair.replicaId)
        put("direction", receipt.direction)
        put("plan_hash", receipt.planHash)
        put("status", receipt.status)
        put("sync_batch_id", receipt.syncBatchId)
        put("hub_revision", receipt.hubRevision)
        put("base_generation", receipt.baseGeneration)
        val applied = receipt.status == "ACKNOWLEDGED" || receipt.status == "COMMITTED"
        set<JsonNode>("applied_ids", mapper.valueToTree(if (applied) receipt.groupIds else emptyList()))
        put("requires_local_apply", receipt.status == "WAITING_LOCAL")
        put("expected_local_revision", receipt.expectedLocalRevision)
        put("expected_local_digest", receipt.expectedLocalDigest)
        put("result_id", receipt.resultId)
        put("result_digest", receipt.resultDigest)
        put("result_expires_at", receipt.resultExpiresAt?.toString())
        set<JsonNode>("pending_counts", mapper.valueToTree(receipt.pendingCounts))
    }

    fun result(receipt: RecruitmentSyncReceipt, resultId: String): RecruitmentSyncResult {
        if (resultId != receipt.resultId) notFound()
        if (receipt.status != "WAITING_LOCAL" || receipt.resultExpiresAt?.isAfter(Instant.now()) != true) expired()
        val result = sync.result(receipt) ?: expired()
        if (result.expiresAt != receipt.resultExpiresAt || syncDigest(result.document) != receipt.resultDigest) {
            syncConflict("sync_digest_mismatch", "候选结果校验失败")
        }
        return result
    }

    fun ack(pair: RecruitmentSyncPair, input: SyncAck, requestHash: String): JsonNode {
        val receipt = current(pair, input.requestId) ?: notFound()
        if (receipt.resultId != input.resultId || receipt.resultDigest != input.resultDigest) ackConflict()
        if (receipt.ackHash != null) {
            if (requestHash != receipt.ackHash) ackConflict()
            return acknowledgment(receipt)
        }
        if (receipt.status == "EXPIRED") expired()
        if (pair.pendingRequestId != receipt.requestId || receipt.baseGeneration != pair.baseGeneration) ackConflict()
        val revision = input.appliedLocalRevision
        val delta = if (revision != null) {
            if (revision <= receipt.expectedLocalRevision || revision == Long.MAX_VALUE) throw recruitmentInvalid("应用后的本机版本必须递增")
            val result = result(receipt, input.resultId)
            mapper.readValue(result.baseDeltaJson, Array<RecruitmentSyncBase>::class.java).toList()
        } else {
            emptyList()
        }
        if (delta.any { it.pairId != pair.pairId }) ackConflict()
        val next = receipt.copy(
            status = if (revision == null) "STALE" else "ACKNOWLEDGED",
            baseGeneration = if (delta.isEmpty()) pair.baseGeneration else pair.baseGeneration + 1,
            ackHash = requestHash,
        )
        if (!sync.finish(pair, next, revision, delta)) busy()
        return acknowledgment(next)
    }

    private fun acknowledgment(receipt: RecruitmentSyncReceipt) = mapper.createObjectNode().apply {
        put("request_id", receipt.requestId)
        put("result_id", receipt.resultId)
        put("acknowledged", true)
        put("status", receipt.status)
        put("base_generation", receipt.baseGeneration)
        set<JsonNode>("pending_counts", mapper.valueToTree(receipt.pendingCounts))
    }

    fun notFound(): Nothing = throw RecruitmentApiException(HttpStatus.NOT_FOUND, "sync_request_not_found", "未找到当前配对的同步请求")
    private fun expired(): Nothing = throw RecruitmentApiException(HttpStatus.GONE, "sync_result_expired", "候选结果已失效，请重新核对")
    private fun busy(): Nothing = syncConflict("sync_busy", "配对或回执正在变化，请原样重试")
    private fun ackConflict(): Nothing = syncConflict("sync_ack_conflict", "确认与原请求或已应用结果不符")
}

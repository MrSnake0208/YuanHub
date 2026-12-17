package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.annotation.JsonProperty
import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeEvent
import com.lhs.share.hub.controller.recruitment.request.RecruitmentRequestDecoder
import com.lhs.share.hub.repository.entity.RecruitmentAgentSnapshot
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentPoolSnapshot
import org.springframework.http.HttpStatus
import java.io.OutputStream
import java.io.OutputStreamWriter
import java.security.DigestOutputStream
import java.security.MessageDigest
import java.time.Instant
import java.time.LocalDate
import java.util.HexFormat
import java.util.UUID

internal const val SYNC_PROTOCOL = "yuanhub.recruitment.sync.v1"
internal val syncUuid = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
internal fun syncDigest(raw: String) = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(raw.toByteArray()))

internal fun syncDigest(mapper: ObjectMapper, value: Any) = recruitmentDigest { output ->
    // 保留 writeValueAsString 的字符生成器，直接使用字节生成器可能改变代理对的转义。
    OutputStreamWriter(output, Charsets.UTF_8).use { mapper.writeValue(it, value) }
}

internal fun recruitmentDigest(write: (OutputStream) -> Unit): String {
    val digest = MessageDigest.getInstance("SHA-256")
    DigestOutputStream(OutputStream.nullOutputStream(), digest).use(write)
    return HexFormat.of().formatHex(digest.digest())
}

internal fun syncId(vararg parts: String) = UUID.nameUUIDFromBytes(parts.joinToString("\u0000").toByteArray()).toString()
internal fun syncConflict(code: String, message: String): Nothing =
    throw RecruitmentApiException(HttpStatus.CONFLICT, code, message)

internal fun syncSize(bytes: Int, maximum: Int = RECRUITMENT_EXCHANGE_MAX_BYTES) {
    if (bytes > maximum) throw RecruitmentApiException(HttpStatus.PAYLOAD_TOO_LARGE, "sync_too_large", "同步内容超限，不能截断处理")
}

internal data class SyncInput(
    val protocol: String,
    val requestId: String,
    val expectedAccountId: String,
    val game: String,
    val localArchiveId: String,
    val replicaId: String,
    @param:JsonProperty(required = true) val localRevision: Long,
    val localDigest: String,
    val format: String,
    val document: String? = null,
    val legacyPayload: String? = null,
    val pairId: String? = null,
    val bindingEpoch: String? = null,
    val direction: String? = null,
    val selectionIds: List<String> = emptyList(),
    val previewId: String? = null,
)

internal data class SyncPage(
    val protocol: String,
    val pairId: String,
    val bindingEpoch: String,
    val previewId: String,
    @param:JsonProperty(required = true) val page: Int,
)

internal data class SyncSnapshot(
    val input: SyncInput,
    val raw: String,
    val document: RecruitmentExchangeDocument,
    val legacyHints: List<LegacyHint> = emptyList(),
)

internal data class LegacyHint(val eventId: String, val downloaded: Boolean, val historicalId: String?)

private data class LegacyArchive(
    val version: Int,
    val exportedAt: Instant,
    @param:JsonProperty(required = true) val baseline: Long,
    @param:JsonProperty(required = true) val currentPoolId: String?,
    val pools: List<LegacyPool>,
)

private data class LegacyPool(
    val poolId: String,
    val name: String,
    val catalogPoolId: String?,
    @param:JsonProperty(required = true) val progress: Long?,
    @param:JsonProperty(required = true) val summaryOnlyCount: Int,
    val downloadedIndices: List<Int>,
    val rows: List<LegacyRow>,
)

private data class LegacyRow(
    val eventId: String? = null,
    val agentId: String,
    val name: String,
    @param:JsonProperty(required = true) val rarity: Int,
    @param:JsonProperty(required = true) val pullSpan: Long?,
    @param:JsonProperty(required = true) val uncertainSpan: Boolean,
    val upStatus: String,
    val acquiredDate: LocalDate? = null,
    val note: String? = null,
)

internal class RecruitmentSyncSnapshot(private val mapper: ObjectMapper) {
    private val reader = mapper.reader().with(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)
        .with(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
    private val decoder = RecruitmentRequestDecoder(mapper)
    private val validation = RecruitmentExchangeValidation(mapper)

    fun tree(bytes: ByteArray): JsonNode = try {
        reader.readTree(bytes) ?: throw recruitmentInvalid("同步报文不能为空")
    } catch (_: JsonProcessingException) {
        throw recruitmentInvalid("同步报文必须为完整 JSON，字段不得重复")
    }

    fun page(node: JsonNode): SyncPage {
        val page = decoder.read(node, SyncPage::class.java)
        if (page.protocol != SYNC_PROTOCOL || page.page < 0 ||
            listOf(page.previewId, page.pairId, page.bindingEpoch).any { !syncUuid.matches(it) }
        ) throw recruitmentInvalid("分页请求不正确")
        return page
    }

    fun commit(body: ByteArray): SyncCommit {
        val input = decoder.read(tree(body), SyncCommit::class.java)
        if (input.protocol != SYNC_PROTOCOL || input.expectedBaseGeneration < 0 || input.expectedHubRevision < 0 ||
            input.localRevision !in 0 until Long.MAX_VALUE ||
            listOf(input.requestId, input.pairId, input.bindingEpoch, input.previewId).any { !syncUuid.matches(it) }
        ) throw recruitmentInvalid("提交请求的标识或版本不正确")
        return input
    }

    fun ack(body: ByteArray): SyncAck {
        val input = decoder.read(tree(body), SyncAck::class.java)
        if (input.protocol != SYNC_PROTOCOL || input.outcome !in setOf("applied", "stale") ||
            (input.outcome == "applied") != (input.appliedLocalRevision != null) ||
            listOf(input.requestId, input.pairId, input.bindingEpoch, input.resultId).any { !syncUuid.matches(it) }
        ) throw recruitmentInvalid("回执确认参数不正确")
        return input
    }

    fun read(node: JsonNode, pairing: Boolean): SyncSnapshot {
        val input = decoder.read(node, SyncInput::class.java)
        if (input.protocol != SYNC_PROTOCOL || input.game !in setOf("如鸢", "代号鸢") ||
            !RECRUITMENT_EXCHANGE_ID.matches(input.localArchiveId) || input.localRevision !in 0 until Long.MAX_VALUE ||
            !syncUuid.matches(input.requestId) || !syncUuid.matches(input.replicaId) ||
            input.selectionIds.size > 42000 || input.selectionIds.any { !syncUuid.matches(it) } ||
            input.selectionIds.distinct().size != input.selectionIds.size
        ) throw recruitmentInvalid("同步协议、档案标识、版本或选项不正确")
        if (pairing) {
            if (input.direction != null || input.pairId != null || input.bindingEpoch != null ||
                input.previewId != null || input.selectionIds.isNotEmpty()
            ) throw recruitmentInvalid("配对请求不能包含计划")
        } else if (!syncUuid.matches(input.pairId.orEmpty()) || !syncUuid.matches(input.bindingEpoch.orEmpty()) ||
            (input.previewId != null && !syncUuid.matches(input.previewId)) ||
            (input.previewId == null && input.selectionIds.isNotEmpty()) ||
            input.direction !in setOf("upload", "download", "normalize") ||
            (input.direction == "normalize") != (input.format == "legacy")
        ) throw recruitmentInvalid("同步方向、配对或预览不正确")

        val raw = when (input.format) {
            RECRUITMENT_EXCHANGE_SCHEMA -> input.document?.takeIf { input.legacyPayload == null }
            "legacy" -> input.legacyPayload?.takeIf { input.document == null }
            else -> null
        } ?: throw recruitmentInvalid("需要且只能提供对应格式的原始文档")
        syncSize(raw.toByteArray().size)
        if (syncDigest(raw) != input.localDigest) syncConflict("sync_digest_mismatch", "原文摘要不一致")
        val data = tree(raw.toByteArray())
        if (input.format == "legacy") return normalize(input, raw, decoder.read(data, LegacyArchive::class.java))
        val doc = validation.read(data)
        if (doc.game != input.game || doc.sourceAccount?.accountId?.let { it != input.expectedAccountId } == true) {
            syncConflict("sync_target_mismatch", "招募档案与当前账号或游戏不符")
        }
        return SyncSnapshot(input, raw, doc)
    }

    private fun normalize(input: SyncInput, raw: String, old: LegacyArchive): SyncSnapshot {
        if (old.version != 1 || old.pools.size > 500 || old.pools.sumOf { it.rows.size } > RECRUITMENT_EXCHANGE_MAX_EVENTS) {
            throw recruitmentInvalid("旧档版本或条数不支持")
        }
        val events = mutableListOf<RecruitmentExchangeEvent>()
        val hints = mutableListOf<LegacyHint>()
        val pools = old.pools.map { pool ->
            val downloaded = pool.downloadedIndices.toSet()
            if (pool.summaryOnlyCount != 0 || pool.rows.any { it.uncertainSpan } ||
                downloaded.size != pool.downloadedIndices.size || downloaded.any { it !in pool.rows.indices }
            ) throw recruitmentInvalid("旧档存在无明细计数、存疑间隔或错误下载位置，请保留原档核对")
            val snapshot = RecruitmentPoolSnapshot(pool.name, input.game, pool.catalogPoolId)
            val oldPool = pool.catalogPoolId?.let { syncId(input.localArchiveId, it) }
            val occurrences = mutableMapOf<Pair<String, Long?>, Int>()
            pool.rows.forEachIndexed { index, row ->
                val id = row.eventId ?: syncId("normalize", input.localArchiveId, input.localDigest, pool.poolId, index.toString())
                val historical = if (index in downloaded || oldPool == null) null else {
                    val n = occurrences.merge(row.agentId to row.pullSpan, 1, Int::plus)
                    syncId(oldPool, row.agentId, row.pullSpan.toString(), n.toString())
                }
                hints.add(LegacyHint(id, index in downloaded, historical))
                events.add(
                    RecruitmentExchangeEvent(
                        id, pool.poolId, snapshot, RecruitmentAgentSnapshot(row.agentId, row.name, rarity = row.rarity),
                        row.pullSpan, events.size + 1L, row.upStatus, row.acquiredDate, row.note, "legacy",
                        createdAt = old.exportedAt, updatedAt = old.exportedAt,
                    ),
                )
            }
            RecruitmentPool(pool.poolId, snapshot, pool.progress)
        }
        val result = RecruitmentExchangeDocument(
            RECRUITMENT_EXCHANGE_SCHEMA, old.exportedAt, null, input.game, 0, old.baseline, old.currentPoolId,
            pools, emptyList(), events, emptyList(),
        )
        validation.validate(result)
        syncSize(mapper.writeValueAsBytes(result).size)
        return SyncSnapshot(input, raw, result, hints)
    }
}

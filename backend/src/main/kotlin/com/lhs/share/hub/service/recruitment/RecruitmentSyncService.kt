package com.lhs.share.hub.service.recruitment

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ArrayNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.controller.recruitment.request.RecruitmentExchangeDocument
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.RecruitmentSyncPairRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.RecruitmentArchive
import com.lhs.share.hub.repository.entity.RecruitmentSyncBase
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncPreview
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.openapi.OpenApiPrincipal
import com.lhs.share.openapi.OpenApiTokenService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.UUID

@Service
class RecruitmentSyncService(
    private val accounts: SubAccountRepository,
    private val recruitment: RecruitmentRepository,
    private val sync: RecruitmentSyncPairRepository,
    private val operators: OperatorCatalogRepository,
    private val mapper: ObjectMapper,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
    private val tokens: OpenApiTokenService,
    catalog: RecruitmentCatalog,
    private val events: AccountEventService,
    @param:Value("\${share.openapi.yuanassist-recruitment-sync-actions:$SYNC_ACTIONS}")
    actions: String = SYNC_ACTIONS,
) {
    private val snapshots = RecruitmentSyncSnapshot(mapper)
    private val merge = RecruitmentSyncMerge(mapper, catalog, actions)
    private val planner = RecruitmentSyncPlanner(mapper, merge.enabled.isNotEmpty())
    private val validation = RecruitmentExchangeValidation(mapper)
    private val receipts = RecruitmentSyncReceipts(sync, mapper)
    private val candidates = RecruitmentSyncCandidate(mapper)
    private val uploads = RecruitmentSyncUpload(accounts, recruitment, sync, catalog, mapper, events)
    private val undo = RecruitmentSyncUndo(accounts, recruitment, sync, mapper, events, ::readHub)

    fun batches(user: String, account: String, limit: Int): JsonNode {
        if (!RECRUITMENT_EXCHANGE_ID.matches(account) || limit !in 1..50) throw recruitmentInvalid("账号或记录条数不正确")
        return transaction { undo.batches(user, account, limit) }
    }

    fun undo(user: String, body: ByteArray, commit: Boolean): JsonNode {
        val node = snapshots.tree(body)
        return transaction { undo.execute(user, node, commit) }
    }

    fun pair(principal: OpenApiPrincipal, body: ByteArray): JsonNode {
        val snapshot = snapshots.read(snapshots.tree(body), true)
        val input = snapshot.input
        val hash = digest(input)
        return transaction {
            val account = account(principal)
            checkTarget(account, input)
            val existing = sync.paired(account.userId, account.accountId, input.requestId)
            val pair = if (existing != null) {
                checkOwner(principal, account, existing)
                if (existing.requestHash != hash) requestConflict()
                existing
            } else {
                if (principal.existingPairsOnly) mismatch()
                val pair = RecruitmentSyncPair(
                    UUID.randomUUID().toString(), account.userId, account.accountId, principal.connectionId ?: mismatch(),
                    account.game, epoch(account), input.localArchiveId, input.replicaId,
                    syncId(epoch(account), input.replicaId, input.localArchiveId),
                    input.requestId, hash, sync.pairSlot(account.userId) ?: quota(),
                )
                if (sync.bound(pair)) syncConflict("sync_repair_required", "该副本已配对，请恢复原配对或生成新副本标识")
                sync.insert(pair)
            }
            mapper.createObjectNode().put("protocol", SYNC_PROTOCOL).put("request_id", input.requestId)
                .put("pair_id", pair.pairId).put("binding_epoch", pair.bindingEpoch).put("base_generation", pair.baseGeneration)
                .put("account_id", account.accountId).put("account_name", account.name).put("game", account.game)
                .put("local_archive_id", input.localArchiveId).put("replica_id", input.replicaId)
        }
    }

    fun preview(principal: OpenApiPrincipal, body: ByteArray): JsonNode {
        val snapshot = snapshots.read(snapshots.tree(body), false)
        val input = snapshot.input
        val hash = digest(input)
        return transaction {
            val account = account(principal)
            checkTarget(account, input)
            val bound = owned(principal, account, input.pairId!!, input.bindingEpoch!!)
            if (bound.replicaId != input.replicaId || bound.localArchiveId != input.localArchiveId) mismatch()
            sync.previewed(account.userId, account.accountId, input.requestId)?.let {
                if (it.requestHash != hash || it.pairId != bound.pairId) requestConflict()
                return@transaction page(visiblePreview(principal, it, bound), 0)
            }
            val pair = receipts.available(bound)
            val original = input.previewId?.let { load(sync.preview(it), pair) }
            val slot = sync.previewSlot(account.userId) ?: quota()
            if (!sync.claimPreview(pair)) busy()
            val calculation = calculate(account, pair, snapshot, original)
            val expires = Instant.now().truncatedTo(ChronoUnit.MILLIS).plusSeconds(600)
            val id = UUID.randomUUID().toString()
            val response = mapper.valueToTree<ObjectNode>(calculation.plan)
                .put("protocol", SYNC_PROTOCOL).put("request_id", input.requestId).put("direction", input.direction)
                .put("pair_id", pair.pairId).put("binding_epoch", pair.bindingEpoch).put("base_generation", pair.baseGeneration)
                .put("local_revision", input.localRevision).put("local_digest", input.localDigest)
                .put("hub_revision", calculation.hubRevision).put("catalog_revision", calculation.catalogRevision)
                .put("preview_id", id).put("input_hash", calculation.binding).put("plan_hash", calculation.planHash)
                .put("expires_at", expires.toString())
                .put("can_commit", calculation.candidate != null ||
                    (calculation.upload != null || calculation.mergedUpload != null) && tokens.canUploadRecruitment(principal, pair.pairId))
            val json = mapper.writeValueAsString(response)
            syncSize(json.toByteArray().size + 256)
            sync.insert(
                RecruitmentSyncPreview(
                    id, pair.userId, pair.accountId, pair.pairId, input.requestId, hash, slot, snapshot.raw, json, expires,
                ),
            )
            page(response, 0)
        }
    }

    private data class Calculation(
        val hubRevision: Long,
        val catalogRevision: String,
        val binding: String,
        val plan: SyncPlan,
        val planHash: String,
        val candidate: SyncCandidate?,
        val upload: SyncUpload?,
        val mergedUpload: SyncMerge?,
    )

    private fun calculate(
        account: SubAccount,
        pair: RecruitmentSyncPair,
        snapshot: SyncSnapshot,
        original: ObjectNode?,
    ): Calculation {
        val input = snapshot.input
        pair.confirmedRevision?.let {
            if (input.format == "legacy" || input.localRevision < it ||
                input.localRevision == it && input.localDigest != pair.confirmedDigest
            ) syncConflict("sync_repair_required", "本机版本倒退或内容不一致，请重新配对")
        }
        val remote = readHub(account)
        val extended = merge.enabled.isNotEmpty() && input.direction != "normalize"
        val deductions = if (extended && remote.events.any { it.deletedAt != null && it.batchId != null }) {
            recruitment.exchangeEvents(account.userId, account.accountId, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1)
                .filter { it.batchCountDeducted }.mapTo(sortedSetOf()) { it.eventId }
        } else emptySet()
        val bases = readBases(pair)
        val directory = directory(snapshot.document, remote)
        val catalogRevision = digest(listOf(directory.pools.toSortedMap(), directory.rarities.toSortedMap(), directory.agentNames.toSortedMap()))
        val binding = digest(
            listOf(
                SYNC_PROTOCOL, pair.userId, pair.accountId, pair.connectionId, pair.game, pair.archiveEpoch,
                pair.pairId, pair.bindingEpoch, pair.localArchiveId, pair.replicaId, pair.baseGeneration,
                pair.confirmedRevision, pair.confirmedDigest, input.direction, input.localRevision, input.localDigest, input.format,
                digest(remote), catalogRevision, digest(bases), merge.enabled.sorted(), deductions,
            ),
        )
        if (original != null && original.path("input_hash").asText() != binding) {
            syncConflict("sync_preview_changed", "档案、目录或配对已变化，请重新预览")
        }
        val initial = planner.plan(snapshot, remote, bases, directory)
        if (extended) {
            val upload = input.direction == "upload"
            val plan = merge.describe(initial, upload)
            val nextOrder = if (upload) recruitment.archive(pair.userId, pair.accountId)?.nextEventOrder ?: 1L else 1L
            val result = merge.build(snapshot, remote, plan, directory, bases, deductions, nextOrder)
            val candidate = if (!upload && result != null) candidates.merged(snapshot, result) else null
            val hash = digest(listOf(binding, plan, candidate?.digest, result?.let(::digest)))
            return Calculation(remote.archiveRevision, catalogRevision, binding, plan, hash, candidate, null, result?.takeIf { upload })
        }
        val plan = initial
        val candidate = candidates.build(snapshot, remote, plan, directory, bases)
        val upload = if (input.direction == "upload") uploads.prepare(pair, remote, plan, directory, bases) else null
        val planHash = digest(listOf(binding, plan, candidate?.digest, upload?.let(::digest)))
        return Calculation(remote.archiveRevision, catalogRevision, binding, plan, planHash, candidate, upload, null)
    }

    fun commit(principal: OpenApiPrincipal, body: ByteArray): JsonNode {
        val input = snapshots.commit(body)
        val hash = digest(input)
        return transaction {
            val account = account(principal)
            val bound = owned(principal, account, input.pairId, input.bindingEpoch)
            receipts.current(bound, input.requestId) { requireWrite(principal, bound) }?.let {
                if (it.requestHash != hash) requestConflict()
                return@transaction receipts.response(bound, it)
            }
            val stored = sync.preview(input.previewId)
            val preview = load(stored, bound)
            if (sync.claimed(input.previewId)) syncConflict("sync_preview_claimed", "该预览已提交，请查询原请求")
            val direction = preview.path("direction").asText()
            if (direction == "upload") requireWrite(principal, bound)
            val pair = receipts.available(bound)
            if (input.expectedBaseGeneration != pair.baseGeneration ||
                input.expectedHubRevision != preview.path("hub_revision").asLong() ||
                input.expectedBaseGeneration != preview.path("base_generation").asLong()
            ) syncConflict("sync_revision_conflict", "档案或基线版本不符")
            if (input.localDigest != preview.path("local_digest").asText() ||
                input.localRevision != preview.path("local_revision").asLong() || input.planHash != preview.path("plan_hash").asText() ||
                input.requestId == stored?.requestId || direction !in setOf("download", "normalize", "upload")
            ) planMismatch()
            if (!preview.path("can_commit").asBoolean()) {
                if (direction == "upload") unsupportedUpload()
                planMismatch()
            }
            val raw = checkNotNull(stored).frozenInput
            val normalize = direction == "normalize"
            val snapshotInput = SyncInput(
                SYNC_PROTOCOL, stored.requestId, account.accountId, account.game, pair.localArchiveId, pair.replicaId,
                input.localRevision, input.localDigest, if (normalize) "legacy" else RECRUITMENT_EXCHANGE_SCHEMA,
                if (normalize) null else raw, if (normalize) raw else null, pair.pairId, pair.bindingEpoch, direction,
                preview.path("groups").mapNotNull { it.path("selected_id").textValue() }, stored.previewId,
            )
            val snapshot = snapshots.read(mapper.valueToTree(snapshotInput), false)
            val calculation = calculate(account, pair, snapshot, preview)
            if (calculation.planHash != input.planHash || calculation.hubRevision != input.expectedHubRevision) planMismatch()
            if (direction == "upload") {
                val receipt = calculation.mergedUpload?.let {
                    uploads.commitMerged(pair, input, hash, calculation.plan, it)
                } ?: uploads.commit(account, pair, input, hash, calculation.plan, calculation.upload ?: unsupportedUpload())
                return@transaction receipts.response(pair, receipt)
            }
            receipts.start(pair, input, hash, direction, calculation.plan, calculation.candidate ?: planMismatch())
        }
    }

    fun receipt(principal: OpenApiPrincipal, pairId: String, epoch: String, requestId: String): JsonNode = transaction {
        val pair = owned(principal, account(principal), pairId, epoch)
        val receipt = receipts.current(pair, requestId) { requireWrite(principal, pair) } ?: receipts.notFound()
        receipts.response(pair, receipt)
    }

    fun document(principal: OpenApiPrincipal, pairId: String, epoch: String, requestId: String, resultId: String): ByteArray =
        transaction {
            val pair = owned(principal, account(principal), pairId, epoch)
            val receipt = receipts.current(pair, requestId) ?: receipts.notFound()
            receipts.result(receipt, resultId).document.toByteArray()
        }

    fun ack(principal: OpenApiPrincipal, body: ByteArray): JsonNode {
        val input = snapshots.ack(body)
        return transaction {
            val pair = owned(principal, account(principal), input.pairId, input.bindingEpoch)
            receipts.ack(pair, input, digest(input))
        }
    }

    private fun requireWrite(principal: OpenApiPrincipal, pair: RecruitmentSyncPair) {
        if (!tokens.canUploadRecruitment(principal, pair.pairId)) {
            throw RecruitmentApiException(HttpStatus.FORBIDDEN, "sync_upload_disabled", "招募上传暂未开放")
        }
    }

    private fun unsupportedUpload(): Nothing = throw RecruitmentApiException(
        HttpStatus.FORBIDDEN, "sync_upload_unsupported", "当前选择未开放或依赖不一致，请重新核对",
    )

    private fun planMismatch(): Nothing = syncConflict("sync_plan_mismatch", "提交与可应用计划不符，请重新预览")

    fun page(principal: OpenApiPrincipal, body: ByteArray): JsonNode {
        val request = snapshots.page(snapshots.tree(body))
        return transaction {
            val pair = owned(principal, account(principal), request.pairId, request.bindingEpoch)
            page(visiblePreview(principal, sync.preview(request.previewId), pair), request.page)
        }
    }

    private fun page(response: ObjectNode, index: Int): ObjectNode {
        val groups = response.path("groups") as ArrayNode
        val count = maxOf(1, (groups.size() + 49) / 50)
        if (index !in 0 until count) throw recruitmentInvalid("预览页码越界")
        response.set<ArrayNode>("groups", mapper.createArrayNode().addAll(groups.drop(index * 50).take(50)))
        return response.put("page", index).put("page_count", count)
    }

    private fun visiblePreview(principal: OpenApiPrincipal, preview: RecruitmentSyncPreview?, pair: RecruitmentSyncPair) =
        load(preview, pair).apply {
            if (path("direction").asText() == "upload" && !tokens.canUploadRecruitment(principal, pair.pairId)) put("can_commit", false)
        }

    private fun load(preview: RecruitmentSyncPreview?, pair: RecruitmentSyncPair): ObjectNode {
        if (preview == null || preview.pairId != pair.pairId || preview.userId != pair.userId ||
            preview.accountId != pair.accountId || !preview.expiresAt.isAfter(Instant.now())
        ) syncConflict("sync_preview_expired", "预览已过期或不可用")
        return mapper.readTree(preview.responseJson) as ObjectNode
    }

    private fun readHub(account: SubAccount): RecruitmentExchangeDocument {
        val user = account.userId
        val id = account.accountId
        val archive = recruitment.archive(user, id) ?: RecruitmentArchive("$user:$id", user, id, account.game)
        if (archive.gameSnapshot != account.game) mismatch()
        val events = recruitment.exchangeEvents(user, id, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1)
        val batches = recruitment.exchangeBatches(user, id, RECRUITMENT_EXCHANGE_MAX_EVENTS + 1)
        // Stable timestamp, raw snapshots and tombstones. No display projection or write fence.
        val document = exchangeDocument(archive, events, batches, Instant.EPOCH)
        validation.validate(document)
        syncSize(mapper.writeValueAsBytes(document).size)
        return document
    }

    private fun readBases(pair: RecruitmentSyncPair): List<RecruitmentSyncBase> {
        val result = mutableListOf<RecruitmentSyncBase>()
        var bytes = 0
        sync.bases(pair.pairId, 42002).use { stream ->
            stream.forEach { base ->
                bytes += base.commonJson.toByteArray().size
                syncSize(bytes)
                if (result.size >= 42001) throw recruitmentInvalid("共同基线超过对象上限")
                result.add(base)
            }
        }
        if (pair.baseGeneration > 0 && result.isEmpty()) syncConflict("sync_repair_required", "共同基线失效，请重新配对")
        return result.sortedWith(compareBy({ it.objectType }, { it.objectKey }))
    }

    private fun directory(local: RecruitmentExchangeDocument, hub: RecruitmentExchangeDocument): SyncDirectory {
        val pools = local.pools + hub.pools
        val ids = pools.mapNotNullTo(mutableSetOf()) { it.catalogId() }
        val definitions = if (ids.isEmpty()) emptyMap() else sync.catalog(local.game, ids).associateBy { it.poolId }
        val operatorsNeeded = (local.events + hub.events).mapTo(mutableSetOf()) { it.agentSnapshot.agentId }
        pools.forEach {
            operatorsNeeded.addAll(it.wishAgentIds)
            operatorsNeeded.addAll(it.cumulativeChoices())
        }
        definitions.values.forEach { pool ->
            pool.upAgents.filter { it.id in operatorsNeeded }.mapNotNullTo(operatorsNeeded) { it.operatorId }
        }
        val available = if (operatorsNeeded.isEmpty()) emptyList() else {
            operators.findAllByOperatorIdIn(operatorsNeeded).filter { local.game in it.games }
        }
        return SyncDirectory(definitions, available.associate { it.operatorId to it.rarity }, available.associate { it.operatorId to it.name })
    }

    private fun digest(value: Any) = syncDigest(mapper.writeValueAsString(value))
    private fun epoch(account: SubAccount) = digest(listOf(account.id, account.createdAt))

    private fun account(principal: OpenApiPrincipal) =
        accounts.findByUserIdAndAccountId(principal.userId, principal.accountId) ?: mismatch()

    private fun checkTarget(account: SubAccount, input: SyncInput) {
        if (account.game != input.game || account.accountId != input.expectedAccountId) mismatch()
    }

    private fun owned(principal: OpenApiPrincipal, account: SubAccount, id: String, binding: String): RecruitmentSyncPair {
        val pair = sync.pair(id) ?: mismatch()
        checkOwner(principal, account, pair)
        if (pair.bindingEpoch != binding) mismatch()
        return pair
    }

    private fun checkOwner(principal: OpenApiPrincipal, account: SubAccount, pair: RecruitmentSyncPair) {
        if (pair.userId != principal.userId || pair.accountId != principal.accountId || pair.connectionId != principal.connectionId ||
            pair.game != account.game || pair.archiveEpoch != epoch(account) ||
            pair.bindingEpoch != syncId(pair.archiveEpoch, pair.replicaId, pair.localArchiveId)
        ) mismatch()
    }

    private fun <T : Any> transaction(block: () -> T): T = try {
        checkNotNull(transactions.execute { block() })
    } catch (error: RuntimeException) {
        if (RecruitmentService.isWriteConflict(error)) busy()
        throw error
    }

    private fun busy(): Nothing = syncConflict("sync_busy", "配对或预览正在变化，请原样重试")
    private fun mismatch(): Nothing = syncConflict("sync_target_mismatch", "同步目标、连接或配对不匹配")
    private fun requestConflict(): Nothing = syncConflict("sync_request_conflict", "请求标识已用于其他内容")
    private fun quota(): Nothing = throw RecruitmentApiException(HttpStatus.TOO_MANY_REQUESTS, "sync_quota", "配对或预览数量已达上限")
}

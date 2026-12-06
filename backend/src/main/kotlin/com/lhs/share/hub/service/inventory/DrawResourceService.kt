package com.lhs.share.hub.service.inventory

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.inventory.request.DrawResourceRequest
import com.lhs.share.hub.controller.inventory.response.DrawResourceContextResponse
import com.lhs.share.hub.repository.InventoryCurrentRepository
import com.lhs.share.hub.repository.InventoryDeletedRecordRepository
import com.lhs.share.hub.repository.InventoryRecordRepository
import com.lhs.share.hub.repository.InventoryRevisionRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.InventoryCurrent
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.ProducerInfo
import com.lhs.share.hub.repository.entity.RecordEntry
import com.lhs.share.hub.repository.entity.StockEntry
import com.lhs.share.hub.service.account.AccountEventService
import com.lhs.share.hub.service.operator.OperatorCatalogService
import com.mongodb.MongoException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.time.temporal.ChronoUnit

@Service
class DrawResourceService(
    private val accounts: SubAccountRepository,
    private val inventories: InventoryCurrentRepository,
    private val revisions: InventoryRevisionRepository,
    private val records: InventoryRecordRepository,
    private val deleted: InventoryDeletedRecordRepository,
    private val mapper: ObjectMapper,
    @param:Qualifier("hubTransactionTemplate") private val transactions: TransactionTemplate,
    private val catalog: OperatorCatalogService,
    private val events: AccountEventService? = null,
) {
    fun context(userId: String, accountId: String, agentIds: List<String>? = null): DrawResourceContextResponse = checkNotNull(
        transactions.execute {
            val account = requireAccount(userId, accountId)
            if (agentIds != null) {
                if (agentIds.size !in 1..DrawResourceRequest.MAX_AGENT_ENTRIES ||
                    agentIds.any { it.isBlank() || it.length > 128 } || agentIds.distinct().size != agentIds.size
                ) {
                    invalid("请选择 1–100 位不重复的密探")
                }
                agentIds.forEach { requireAgentName(it, account.game) }
            }
            val ids = agentIds ?: RESOURCE_NAMES.keys
            val stock = inventories.findByUserIdAndAccountIdAndEntityType(userId, accountId, if (agentIds == null) "item" else "agent")
            DrawResourceContextResponse(
                accountId,
                account.game,
                revisions.findByUserIdAndAccountId(userId, accountId)?.revision ?: 0L,
                ids.associateWith { id -> knownBalance(stock, id) },
                ids.associateWith { id -> earliestBackfillAt(userId, accountId, stock, id) },
            )
        },
    )

    fun execute(userId: String, request: DrawResourceRequest): InventoryRecord {
        requireAccount(userId, request.accountId)
        if (!Regex("[A-Za-z0-9._:-]{1,100}").matches(request.operationId) ||
            request.expectedInventoryRevision !in 0..9007199254740990L
        ) {
            invalid("操作编号或库存版本无效")
        }
        val identity = mapper.writeValueAsString(request)
        existing(userId, request, identity)?.let { return it }
        val entityType = request.entityType ?: "item"
        try {
            return checkNotNull(
                transactions.execute {
                    existing(userId, request, identity)?.let { return@execute it }
                    val account = requireAccount(userId, request.accountId)
                    if (account.game != request.game) conflict("account_state_stale", "游戏版本已变更，请重新读取")
                    val changes = changes(request)
                    fun resourceName(change: RecordEntry) = if (entityType == "agent") "${change.name}心纸" else checkNotNull(change.name)
                    if (!accounts.fenceRecruitmentWrite(userId, request.accountId, request.game)) {
                        conflict("account_state_stale", "游戏账号已变更，请重新读取")
                    }
                    if (deleted.findByUserIdAndAccountIdAndRecordId(userId, request.accountId, recordId(request)) != null) {
                        conflict("draw_resource_operation_deleted", "这笔操作已删除，请到操作历史恢复")
                    }
                    val stock = inventories.findByUserIdAndAccountIdAndEntityType(userId, request.accountId, entityType)
                    val now = Instant.now().truncatedTo(ChronoUnit.MILLIS)
                    request.occurredAt?.let { time ->
                        if (time.isAfter(now)) invalid("发生时间不能晚于现在")
                        val (change, cutoff) = changes.map { change ->
                            val cutoff = earliestBackfillAt(userId, request.accountId, stock, change.id)
                                ?: unknownBalance(resourceName(change))
                            change to cutoff
                        }.maxBy { it.second }
                        if (!time.isAfter(cutoff)) {
                            conflict("draw_resource_backfill_too_early", "${resourceName(change)}的发生时间须晚于 $cutoff（最近一次盘点或变动）")
                        }
                    }
                    val entries = stock?.entries.orEmpty().toMutableMap()
                    changes.forEach { change ->
                        val balance = knownBalance(stock, change.id)
                            ?: unknownBalance(resourceName(change))
                        val baseline = baselineAt(stock, change.id)
                        if (baseline != null && !now.isAfter(baseline)) {
                            val name = if (entityType == "agent") resourceName(change) else ""
                            conflict("draw_resource_baseline_ahead", "${name}库存盘点时间尚未过去，请核对后重试")
                        }
                        val next = balance + change.count
                        if (next < 0) conflict("insufficient_inventory", "${resourceName(change)}库存不足")
                        if (next > Int.MAX_VALUE) invalid("${resourceName(change)}库存超过支持上限")
                        entries[change.id] = (entries[change.id] ?: StockEntry()).copy(count = next)
                    }
                    if (revisions.compareAndIncrement(userId, request.accountId, request.expectedInventoryRevision, now) == null) {
                        stale()
                    }
                    inventories.save(checkNotNull(stock).copy(entries = entries, updatedAt = now))
                    records.insert(
                        InventoryRecord(
                            recordId = recordId(request), userId = userId, accountId = request.accountId,
                            recordType = if (request.action == "gain") "reward_delta" else "resource_delta", entityType = entityType,
                            acquisitionChannel = when (request.action) {
                                "use" -> when {
                                    entityType == "agent" -> "心纸使用 · ${request.channel.trim()}"
                                    request.ticketId == "baijinbi" -> "白金币使用 · ${request.channel.trim()}"
                                    request.ticketId == "jizhi" -> if (request.channel == "待办公务") "鸡炙使用 · 待办公务" else "鸡炙使用"
                                    else -> "符传使用"
                                }
                                "exchange" -> if (request.ticketId ==
                                    "zhuyu"
                                ) {
                                    "茱萸兑换白金币"
                                } else if (request.channel == "monthly-shop") {
                                    "月卡商店兑换"
                                } else {
                                    "白金币兑换"
                                }
                                else -> request.channel
                            },
                            effectiveAt = request.occurredAt ?: now, receivedAt = now,
                            producer = ProducerInfo(
                                "yuanhub",
                            ),
                            entries = changes, resourceRequestIdentity = identity,
                            resourceRevision = request.expectedInventoryRevision + 1,
                        ),
                    ).also { events?.publishChange(userId, request.accountId, "inventory_changed") }
                },
            )
        } catch (error: Exception) {
            val mongo = generateSequence<Throwable>(error) { it.cause }.filterIsInstance<MongoException>().toList()
            if (mongo.any { it.hasErrorLabel("UnknownTransactionCommitResult") }) {
                existing(userId, request, identity)?.let { return it }
                throw InventoryApiException(HttpStatus.SERVICE_UNAVAILABLE, "draw_resource_result_unknown", "结果尚未确认，请原样重试")
            }
            if (error is DuplicateKeyException || mongo.any { it.code == 112 || it.hasErrorLabel("TransientTransactionError") }) {
                existing(userId, request, identity)?.let { return it }
                stale()
            }
            throw error
        }
    }

    private fun changes(request: DrawResourceRequest): List<RecordEntry> {
        if (request.entityType == "agent") {
            if (request.action != "use") invalid("密探心纸仅支持记录使用")
            if (request.channel.trim().length !in 1..64) invalid("请填写 1–64 字的心纸用途")
            return checkNotNull(request.entries).map { entry ->
                val name = requireAgentName(entry.id, request.game)
                if (entry.quantity !in 1..Int.MAX_VALUE.toLong()) invalid("${name}心纸数量必须为有效正整数")
                RecordEntry(entry.id, name, -entry.quantity)
            }
        }
        val ticketId = checkNotNull(request.ticketId)
        val amount = checkNotNull(request.quantity)
        if (ticketId !in RESOURCE_NAMES ||
            amount !in 1..Int.MAX_VALUE.toLong() ||
            (ticketId == "baijinbi" && request.action != "use") ||
            (ticketId == "jizhi" && (request.action != "use" || request.channel !in setOf("use", "待办公务"))) ||
            (ticketId == "zhuyu" && (request.action != "exchange" || request.channel != "standard"))
        ) {
            invalid("请选择适用于该操作的资源，数量必须为有效正整数")
        }
        val ticket = RecordEntry(ticketId, RESOURCE_NAMES[ticketId], amount)
        return when (request.action) {
            "gain" -> {
                if (request.channel.isBlank() || request.channel.length > 64 || request.channel.contains("派遣")) invalid("请填写有效的奖励来源")
                listOf(ticket)
            }
            "use" -> {
                if (ticketId == "baijinbi") {
                    if (request.channel.isBlank() || request.channel.length > 64) invalid("请填写 1–64 字的白金币用途")
                } else if (ticketId != "jizhi" && request.channel != "use") {
                    invalid("符传使用渠道无效")
                }
                listOf(ticket.copy(count = -amount))
            }
            "exchange" -> {
                if (ticketId == "zhuyu") {
                    val coins = amount * 50L
                    if (coins > Int.MAX_VALUE) invalid("兑换所得超过支持上限")
                    return listOf(ticket.copy(count = -amount), RecordEntry("baijinbi", "白金币", coins))
                }
                val coins = when (request.channel) {
                    "standard" -> amount * 200L
                    "monthly-shop" -> {
                        if (ticketId != "fuchuan" || amount % 10 != 0L) invalid("月卡商店仅支持每份10张普通符传")
                        amount / 10 * 1600L
                    }
                    else -> invalid("兑换渠道无效")
                }
                if (coins > Int.MAX_VALUE) invalid("兑换花费超过支持上限")
                listOf(RecordEntry("baijinbi", "白金币", -coins), ticket)
            }
            else -> invalid("操作类型无效")
        }
    }

    private fun existing(userId: String, request: DrawResourceRequest, identity: String): InventoryRecord? =
        records.findByUserIdAndAccountIdAndRecordId(userId, request.accountId, recordId(request))?.also {
            if (it.resourceRequestIdentity != identity) conflict("record_conflict", "操作编号已用于其他内容，请核对操作历史")
        }

    private fun recordId(request: DrawResourceRequest) = "yuanhub:draw:${request.operationId}"
    private fun baselineAt(stock: InventoryCurrent?, id: String): Instant? =
        listOfNotNull(stock?.fullBaselineAt, stock?.entries?.get(id)?.listedBaselineAt).maxOrNull()

    private fun earliestBackfillAt(userId: String, accountId: String, stock: InventoryCurrent?, id: String): Instant? {
        if (stock == null) return null
        val baseline = baselineAt(stock, id) ?: return null
        // Full snapshots cover even missing IDs through the baseline. All other changes name the resource in entries.
        return records.findFirstByUserIdAndAccountIdAndEntityTypeAndEntriesIdAndEffectiveAtAfterOrderByEffectiveAtDesc(
            userId,
            accountId,
            stock.entityType,
            id,
            baseline,
        )?.effectiveAt ?: baseline
    }

    private fun requireAgentName(id: String, game: String): String {
        val agent = catalog.getOperatorReadOnly(id) ?: invalid("密探 $id 不在当前图鉴中")
        if (agent.games.isNotEmpty() && game !in agent.games) invalid("${agent.name}不适用于当前游戏")
        return agent.name
    }

    private fun unknownBalance(name: String): Nothing = conflict("draw_resource_inventory_unknown", "请先盘点${name}库存")
    private fun knownBalance(stock: InventoryCurrent?, id: String): Long? =
        if (baselineAt(stock, id) != null) stock?.entries?.get(id)?.count ?: 0L else null
    private fun requireAccount(userId: String, accountId: String) = accounts.findByUserIdAndAccountId(userId, accountId)
        ?: throw InventoryApiException(HttpStatus.NOT_FOUND, "account_not_found", "游戏账号不存在")
    private fun stale(): Nothing = conflict("inventory_state_stale", "库存已变更，请重新读取并核对")
    private fun conflict(code: String, message: String): Nothing = throw InventoryApiException(HttpStatus.CONFLICT, code, message)
    private fun invalid(message: String): Nothing =
        throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "draw_resource_invalid_request", message)

    companion object {
        private val RESOURCE_NAMES =
            linkedMapOf("baijinbi" to "白金币", "fuchuan" to "符传", "tianjifuchuan" to "天机符传", "zhuyu" to "茱萸", "jizhi" to "鸡炙")
    }
}

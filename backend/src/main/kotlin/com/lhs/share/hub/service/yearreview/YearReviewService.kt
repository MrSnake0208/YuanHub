package com.lhs.share.hub.service.yearreview

import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.yearreview.response.ReviewAccount
import com.lhs.share.hub.controller.yearreview.response.ReviewCoins
import com.lhs.share.hub.controller.yearreview.response.ReviewGold
import com.lhs.share.hub.controller.yearreview.response.ReviewHeart
import com.lhs.share.hub.controller.yearreview.response.ReviewJourney
import com.lhs.share.hub.controller.yearreview.response.ReviewOperators
import com.lhs.share.hub.controller.yearreview.response.ReviewPool
import com.lhs.share.hub.controller.yearreview.response.ReviewRecruitment
import com.lhs.share.hub.controller.yearreview.response.ReviewSection
import com.lhs.share.hub.controller.yearreview.response.YearReviewResponse
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.YearReviewRepository
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.inventory.InventoryService
import com.lhs.share.hub.service.operator.OperatorCatalogService
import com.lhs.share.hub.service.recruitment.RecruitmentCatalog
import org.slf4j.LoggerFactory
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.web.server.ResponseStatusException
import java.time.Clock
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit

@Service
class YearReviewService(
    private val accounts: SubAccountRepository,
    private val operators: OperatorCurrentRepository,
    private val catalog: OperatorCatalogService,
    private val inventory: InventoryService,
    private val recruitment: RecruitmentRepository,
    private val pools: RecruitmentCatalog,
    private val repository: YearReviewRepository,
    private val mapper: ObjectMapper,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val zone = ZoneId.of("Asia/Shanghai")
    private val logger = LoggerFactory.getLogger(javaClass)

    fun review(userId: String, accountId: String, year: Int): YearReviewResponse {
        val now = clock.instant()
        val today = now.atZone(zone).toLocalDate()
        if (year !in 1000..today.year) throw ResponseStatusException(HttpStatus.BAD_REQUEST, "请选择已开始的四位数年份")
        val account = accounts.findByUserIdAndAccountId(userId, accountId)
            ?.takeIf { it.game in SubAccountService.SUPPORTED_GAMES }
            ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "游戏账号不存在")
        val from = LocalDate.of(year, 1, 1)
        val through = minOf(today, LocalDate.of(year, 12, 31))
        fun rewards(type: String) = inventory.acquiredSummary(userId, accountId, type, from, through.plusDays(1), zone.id)
        return YearReviewResponse(
            year, zone.id, from, through, now, ReviewAccount(accountId, account.name, account.game),
            journey = section("journey") {
                repository.firstCreatedAt(userId)?.atZone(zone)?.toLocalDate()?.takeUnless { it.isAfter(through) }
                    ?.let { ReviewJourney(it, ChronoUnit.DAYS.between(it, through)) }
            },
            operators = section("operators") { currentOperators(account) },
            baijinbi = section("baijinbi") {
                val summary = rewards("item")
                ReviewCoins(safeCount(summary.items["baijinbi"]?.acquired ?: 0L), spent(account, summary.from, summary.to))
            },
            hearts = section("hearts") {
                rewards("agent").items.map { (id, item) -> ReviewHeart(id, safeCount(item.acquired)) }
                    .sortedWith(compareByDescending<ReviewHeart> { it.count }.thenBy { it.operatorId }).take(3)
            },
            recruitment = section("recruitment") {
                val events = recruitment.yearGolds(userId, accountId, account.game, from, through)
                val temporary = recruitment.archive(userId, accountId)?.temporaryAgents.orEmpty()
                val mappings = temporary.associate { it.agentId to it.mappedAgentId }
                val ordered = pools.projectEvents(events, temporary)
                    .sortedWith(compareBy<RecruitmentEvent>({ it.sortOrder }, { it.eventId }))
                // groupBy 保留首次出现的顺序，密探和卡池次数并列时都优先取排在前面的记录。
                val golds = ordered.groupBy { it.agentSnapshot.agentId }.map { (id, draws) ->
                    val first = draws.first()
                    val operator = first.poolSnapshot.upAgents.find { it.id == id }?.operatorId ?: mappings[id]
                    ReviewGold(id, operator, first.agentSnapshot.name, draws.size)
                }.sortedByDescending { it.count }
                val topPool = ordered.groupBy { it.poolId }.values.maxByOrNull { it.size }?.let { draws ->
                    val ids = draws.mapTo(mutableSetOf()) { it.agentSnapshot.agentId }
                    val avatars = golds.asSequence().map { it.agentId }.filter { it in ids }.take(4).toList()
                    ReviewPool(draws.first().poolSnapshot.name, draws.size, avatars)
                }
                ReviewRecruitment(ordered.size, golds, golds.firstOrNull()?.takeIf { it.count >= 2 }, topPool)
            },
        )
    }

    private fun currentOperators(account: SubAccount): ReviewOperators {
        val entries = operators.findByUserIdAndAccountIdAndGame(account.userId, account.accountId, account.game)?.entries.orEmpty()
        val recent = entries.values.all { it.updatedAt != null }
        val order = if (recent) {
            compareByDescending<String> { entries.getValue(it).updatedAt }.thenBy { it }
        } else {
            val rarity = catalog.catalogReadOnly().associate { it.operatorId to it.rarity }
            compareByDescending<String> { rarity[it] ?: 0 }.thenBy { it }
        }
        return ReviewOperators(entries.size, entries.keys.sortedWith(order).take(12), if (recent) "recent" else "catalog")
    }

    private fun spent(account: SubAccount, from: Instant, until: Instant): Long {
        val changes = repository.coinChanges(account.userId, account.accountId, from, until)
        val upgrades = changes.mapNotNull { it.transactionId?.takeIf { id -> id.startsWith("upgrade_") } }.toSet()
        val active = repository.upgradeStates(account.userId, account.accountId, upgrades)
        return changes.fold(0L) { total, record ->
            val count = record.entries.firstOrNull { it.id == "baijinbi" }?.count ?: return@fold total
            val transaction = record.transactionId
            val amount = when {
                transaction?.startsWith("reset_") == true -> 0L
                record.recordType == "consumption_delta" -> when {
                    count <= 0 -> 0L
                    // 旧版升级可能没有交易编号或回执，只有明确撤销的升级才扣除。
                    transaction.isNullOrBlank() -> count
                    transaction.startsWith("upgrade_") -> if (active[transaction] == false) 0L else count
                    transaction.startsWith("star_completion_") -> count
                    else -> 0L
                }
                count >= 0 || transaction?.startsWith("upgrade_") == true -> 0L
                record.recordId.startsWith("yuanhub:draw:") && isCoinPayment(record) -> Math.negateExact(count)
                else -> 0L // Other adjustments are not user payments.
            }
            safeCount(Math.addExact(total, amount))
        }
    }

    private fun isCoinPayment(record: InventoryRecord): Boolean {
        val identity = record.resourceRequestIdentity
        if (identity.isNullOrBlank()) return false
        val command = try {
            mapper.readTree(identity) ?: return false
        } catch (_: JsonProcessingException) {
            return false
        }
        val channel = command.path("channel").asText()
        val ticket = command.path("ticket_id").asText()
        val operation = command.path("operation_id").asText()
        if (record.transactionId != null || operation.isBlank() || record.recordId != "yuanhub:draw:$operation" ||
            command.path("account_id").asText() != record.accountId
        ) return false
        return when (command.path("action").asText()) {
            "use" -> ticket == "baijinbi" && channel.isNotBlank() && record.acquisitionChannel == "白金币使用 · ${channel.trim()}"
            "exchange" -> when (channel) {
                "standard" -> ticket in setOf("fuchuan", "tianjifuchuan") && record.acquisitionChannel == "白金币兑换"
                "monthly-shop" -> ticket == "fuchuan" && record.acquisitionChannel == "月卡商店兑换"
                else -> false
            }
            else -> false
        }
    }

    private fun safeCount(value: Long) = value.also { check(it in 0L..9007199254740991L) }

    private fun <T> section(name: String, read: () -> T?): ReviewSection<T> = try {
        ReviewSection("ready", read())
    } catch (error: Exception) {
        logger.warn("Year review section {} unavailable ({})", name, error.javaClass.simpleName)
        ReviewSection("unavailable", null, "${name}_unavailable")
    }
}

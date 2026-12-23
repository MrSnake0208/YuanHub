package com.lhs.share.hub.service.yearreview

import com.fasterxml.jackson.core.JsonProcessingException
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.yearreview.response.ReviewAccount
import com.lhs.share.hub.controller.yearreview.response.ReviewCoins
import com.lhs.share.hub.controller.yearreview.response.ReviewDay
import com.lhs.share.hub.controller.yearreview.response.ReviewHeart
import com.lhs.share.hub.controller.yearreview.response.ReviewInventory
import com.lhs.share.hub.controller.yearreview.response.ReviewJourney
import com.lhs.share.hub.controller.yearreview.response.ReviewModule
import com.lhs.share.hub.controller.yearreview.response.ReviewOperators
import com.lhs.share.hub.controller.yearreview.response.ReviewRecords
import com.lhs.share.hub.controller.yearreview.response.ReviewSection
import com.lhs.share.hub.controller.yearreview.response.ReviewSpending
import com.lhs.share.hub.controller.yearreview.response.YearReviewResponse
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.RecruitmentRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.YearReviewRepository
import com.lhs.share.hub.repository.entity.AdminRole
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.operator.OperatorCatalogService
import com.lhs.share.hub.service.operator.OperatorHuajiRules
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
    private val recruitment: RecruitmentRepository,
    private val pools: RecruitmentCatalog,
    private val repository: YearReviewRepository,
    private val mapper: ObjectMapper,
    private val authorization: AdminAuthorizationService,
    private val clock: Clock = Clock.systemUTC(),
) {
    private val zone = ZoneId.of("Asia/Shanghai")
    private val logger = LoggerFactory.getLogger(javaClass)

    fun review(userId: String, accountId: String, year: Int): YearReviewResponse? {
        val now = clock.instant()
        val today = now.atZone(zone).toLocalDate()
        val playerWindowOpen = year == today.year && today.monthValue == 12 && today.dayOfMonth >= 24
        if (!playerWindowOpen) {
            val roles = authorization.rolesFor(userId)
            if (AdminRole.SUPER_ADMIN !in roles && AdminRole.PLATFORM_ADMIN !in roles) return null
        }
        if (year !in 1000..today.year) throw ResponseStatusException(HttpStatus.BAD_REQUEST, "请选择已开始的四位数年份")
        val account = accounts.findByUserIdAndAccountId(userId, accountId)
            ?.takeIf { it.game in SubAccountService.SUPPORTED_GAMES }
            ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "游戏账号不存在")
        val from = LocalDate.of(year, 1, 1)
        val through = minOf(today, LocalDate.of(year, 12, 31))
        val start = from.atStartOfDay(zone).toInstant()
        val until = through.plusDays(1).atStartOfDay(zone).toInstant()
        val directory by lazy { catalog.catalogReadOnly().associateBy { it.operatorId } }
        val archive by lazy { recruitment.archive(userId, accountId)?.takeIf { it.gameSnapshot == account.game } }
        val accountPools by lazy { archive?.pools.orEmpty().filter { (it.mappedSnapshot ?: it.snapshot).game == account.game } }
        val draws by lazy {
            val projected = pools.projectPools(accountPools)
            val result = YearReviewDraws(projected, archive?.temporaryAgents.orEmpty(), from..through, zone, year == today.year)
            if (result.poolIds.isNotEmpty()) {
                repository.drawBatches(account, result.poolIds).use { it.forEach(result::addBatch) }
                repository.drawEvents(account, result.poolIds).use { it.forEach(result::addEvent) }
            }
            result
        }
        return YearReviewResponse(
            year, zone.id, from, through, now, ReviewAccount(accountId, account.name, account.game),
            journey = section("journey") {
                repository.firstCreatedAt(userId)?.atZone(zone)?.toLocalDate()?.takeUnless { it.isAfter(through) }
                    ?.let { ReviewJourney(it, ChronoUnit.DAYS.between(it, through)) }
            },
            records = section("records") {
                val ids = accountPools.mapTo(mutableSetOf()) { it.poolId }
                records(repository.recordDays(account, start, until, zone, ids))
            },
            operators = section("operators") { currentOperators(account, directory) },
            baijinbi = section("baijinbi") { coins(account, start, until) },
            inventory = section("inventory") { inventory(account, until) },
            hearts = section("hearts") { hearts(account, start, until, directory) },
            recruitment = section("recruitment") { draws.recruitment() },
            pulls = section("pulls") { draws.pulls() },
        )
    }

    private fun inventory(account: SubAccount, until: Instant): ReviewInventory? {
        val snapshot = repository.latestCoinSnapshot(account, until) ?: return null
        var value = safeCount(snapshot.entries.first { it.id == "baijinbi" }.count)
        var latest = snapshot.effectiveAt
        repository.coinMovements(account, latest, until).use { rows ->
            rows.forEach { row ->
                val count = row.entries.first { it.id == "baijinbi" }.count
                safeCount(kotlin.math.abs(count))
                value = Math.addExact(value, if (row.recordType == "consumption_delta") -count else count)
                latest = maxOf(latest, row.effectiveAt)
            }
        }
        if (value < 0) return null
        return ReviewInventory(latest.atZone(zone).toLocalDate(), safeCount(value), value / 200)
    }

    private fun records(sources: Map<String, Map<LocalDate, Long>>): ReviewRecords {
        val days = sortedMapOf<LocalDate, Long>()
        val months = LongArray(12)
        val modules = sources.map { (key, counts) ->
            counts.forEach { (date, count) ->
                days.merge(date, count, Math::addExact)
                months[date.monthValue - 1] += count
            }
            ReviewModule(key, counts.values.sum())
        }.filter { it.n > 0 }
        val busiest = days.maxByOrNull { it.value }?.let { ReviewDay(it.key, it.value) }
        return ReviewRecords(safeCount(months.sum()), days.size, days.keys.firstOrNull(), months.toList(), modules, busiest)
    }

    private fun currentOperators(account: SubAccount, directory: Map<String, OperatorCatalogEntity>): ReviewOperators {
        val entries = operators.findByUserIdAndAccountIdAndGame(account.userId, account.accountId, account.game)?.entries.orEmpty()
        val recent = entries.values.all { it.updatedAt != null }
        val byRarity = compareByDescending<String> { directory[it]?.rarity ?: 0 }.thenBy { it }
        val order = if (recent) {
            compareByDescending<String> { entries.getValue(it).updatedAt }.thenBy { it }
        } else {
            byRarity
        }
        val owned = entries.filterKeys { directory[it]?.games?.contains(account.game) == true }
            .mapValues { (id, entry) -> OperatorHuajiRules.read(entry, directory[id]) }.filterValues { it.owned }
        val awakened = owned.filterValues { it.awakened == true }
        return ReviewOperators(
            entries.size, entries.keys.sortedWith(order).take(12), if (recent) "recent" else "catalog",
            owned = owned.size,
            ownedIds = owned.keys.sortedWith(byRarity).take(6),
            awakened = awakened.size,
            awakenedIds = awakened.keys.sortedWith(byRarity).take(6),
            fivePlus = owned.values.count { it.stage == 25 },
        )
    }

    private class StockReplay {
        private var balance: Long? = null
        private val pendingRefunds = mutableMapOf<String, Instant>()

        fun apply(record: InventoryRecord, count: Long, undoneAt: Instant?): Long {
            if (record.recordType == "stock_snapshot") {
                val expected = balance
                balance = safeCount(count)
                // 已撤销但缺少返还流水时，重新建立基准，避免把返还算作收入。
                if (pendingRefunds.values.removeIf { it <= record.effectiveAt } || expected == null) return 0L
                return count - expected
            }
            safeCount(if (count < 0) Math.negateExact(count) else count)
            val transaction = record.transactionId
            val consumption = record.recordType == "consumption_delta"
            if (transaction != null) {
                if (consumption && undoneAt != null) {
                    pendingRefunds[transaction] = undoneAt
                } else if (record.recordType == "resource_delta" && count > 0) {
                    pendingRefunds.remove(transaction)
                }
            }
            balance = balance?.let {
                val next = if (consumption) it - count else it + count
                if (next < 0) null else safeCount(next)
            }
            return 0L
        }
    }

    private fun replayInventory(
        account: SubAccount,
        entity: String,
        from: Instant,
        until: Instant,
        applyBatch: (List<InventoryRecord>, Map<String, Instant>) -> Unit,
    ) {
        repository.stockChanges(account, entity, from, until).use { stream ->
            stream.iterator().asSequence().chunked(256).forEach { changes ->
                val ids = changes.filter { it.recordType == "consumption_delta" }
                    .mapNotNull { it.transactionId?.takeIf { id -> id.startsWith("upgrade_") } }.toSet()
                val undone = repository.undoneUpgrades(account, ids)
                applyBatch(changes, undone)
            }
        }
    }

    private fun hearts(
        account: SubAccount,
        from: Instant,
        until: Instant,
        directory: Map<String, OperatorCatalogEntity>,
    ): List<ReviewHeart> {
        val balances = mutableMapOf<String, StockReplay>()
        val totals = mutableMapOf<String, Long>()
        replayInventory(account, "agent", from, until) { changes, undone ->
            for (record in changes) {
                val undoneAt = record.transactionId?.let { undone[it] }
                for (entry in record.entries) {
                    if (directory[entry.id]?.rarity != 5) continue
                    val stock = balances.getOrPut(entry.id) { StockReplay() }
                    val delta = stock.apply(record, entry.count, undoneAt)
                    val gain = if (record.recordType == "reward_delta") entry.count else delta
                    if (gain > 0) totals[entry.id] = safeCount((totals[entry.id] ?: 0L) + gain)
                }
            }
        }
        return totals.map { (id, count) -> ReviewHeart(id, count) }
            .sortedWith(compareByDescending<ReviewHeart> { it.count }.thenBy { it.operatorId }).take(3)
    }

    private fun coins(account: SubAccount, from: Instant, until: Instant): ReviewCoins {
        val income = LongArray(12)
        val spent = LongArray(12)
        val parts = linkedMapOf("exchange" to 0L, "growth" to 0L, "other" to 0L, "unspecified" to 0L)
        val stock = StockReplay()
        var adjustedIn = 0L
        var tickets = 0L
        replayInventory(account, "item", from, until) { changes, undone ->
            for (record in changes) {
                val count = record.entries.first { it.id == "baijinbi" }.count
                val month = record.effectiveAt.atZone(zone).monthValue - 1
                val delta = stock.apply(record, count, record.transactionId?.let { undone[it] })
                if (record.recordType == "stock_snapshot") {
                    if (delta >= 0) {
                        income[month] = safeCount(income[month] + delta)
                        adjustedIn = safeCount(adjustedIn + delta)
                    } else {
                        spent[month] = safeCount(spent[month] - delta)
                        parts["unspecified"] = safeCount(parts.getValue("unspecified") - delta)
                    }
                    continue
                }
                val amount = kotlin.math.abs(count)
                val transaction = record.transactionId
                val consumption = record.recordType == "consumption_delta"
                val zhuyu = record.acquisitionChannel == "茱萸兑换白金币"
                if (record.recordType == "reward_delta" || (count > 0 && zhuyu && matchesDraw(record))) {
                    if (count > 0) income[month] = safeCount(income[month] + count)
                    continue
                }
                val category = when {
                    transaction?.startsWith("reset_") == true -> continue
                    consumption -> when {
                        count <= 0 || (transaction != null && transaction in undone) -> continue
                        // 兼容没有交易编号或回执的旧升级。
                        transaction.isNullOrBlank() || transaction.startsWith("upgrade_") -> "growth"
                        transaction.startsWith("star_completion_") -> "other"
                        else -> continue
                    }
                    count >= 0 || zhuyu || !matchesDraw(record) -> continue
                    record.acquisitionChannel == "白金币兑换" || record.acquisitionChannel == "月卡商店兑换" -> {
                        for (entry in record.entries) {
                            if (entry.count > 0 && entry.id in setOf("fuchuan", "tianjifuchuan")) {
                                tickets = safeCount(Math.addExact(tickets, entry.count))
                            }
                        }
                        "exchange"
                    }
                    else -> "other"
                }
                spent[month] = safeCount(Math.addExact(spent[month], amount))
                parts[category] = safeCount(Math.addExact(parts.getValue(category), amount))
            }
        }
        val breakdown = parts.filterValues { it > 0 }.map { (key, value) ->
            ReviewSpending(key, value, tickets.takeIf { key == "exchange" && it > 0 })
        }
        return ReviewCoins(
            safeCount(income.sum()), safeCount(spent.sum()), income.toList(), spent.toList(), breakdown,
            adjustedIn, parts.getValue("unspecified"),
        )
    }

    private fun matchesDraw(record: InventoryRecord): Boolean {
        val identity = record.resourceRequestIdentity
        if (record.recordType != "resource_delta" || record.transactionId != null || identity.isNullOrBlank()) return false
        val command = try {
            mapper.readTree(identity) ?: return false
        } catch (_: JsonProcessingException) {
            return false
        }
        val channel = command.path("channel").asText()
        val ticket = command.path("ticket_id").asText()
        val operation = command.path("operation_id").asText()
        if (operation.isBlank() || record.recordId != "yuanhub:draw:$operation" ||
            command.path("account_id").asText() != record.accountId
        ) return false
        return when (command.path("action").asText()) {
            "use" -> ticket == "baijinbi" && channel.isNotBlank() && record.acquisitionChannel == "白金币使用 · ${channel.trim()}"
            "exchange" -> when (channel) {
                "standard" -> when (ticket) {
                    "zhuyu" -> record.acquisitionChannel == "茱萸兑换白金币"
                    "fuchuan", "tianjifuchuan" -> record.acquisitionChannel == "白金币兑换"
                    else -> false
                }
                "monthly-shop" -> ticket == "fuchuan" && record.acquisitionChannel == "月卡商店兑换"
                else -> false
            }
            else -> false
        }
    }

    private fun <T> section(name: String, read: () -> T?): ReviewSection<T> = try {
        ReviewSection("ready", read())
    } catch (error: Exception) {
        logger.warn("Year review section {} unavailable ({})", name, error.javaClass.simpleName)
        ReviewSection("unavailable", null, "${name}_unavailable")
    }
}

internal fun safeCount(value: Long) = value.also { check(it in 0L..9007199254740991L) }

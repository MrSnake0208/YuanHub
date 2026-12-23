package com.lhs.share.hub.service.yearreview

import com.lhs.share.hub.controller.yearreview.response.ReviewDrawPool
import com.lhs.share.hub.controller.yearreview.response.ReviewGold
import com.lhs.share.hub.controller.yearreview.response.ReviewGoldEvent
import com.lhs.share.hub.controller.yearreview.response.ReviewPool
import com.lhs.share.hub.controller.yearreview.response.ReviewPulls
import com.lhs.share.hub.controller.yearreview.response.ReviewRecruitment
import com.lhs.share.hub.repository.entity.RecruitmentBatch
import com.lhs.share.hub.repository.entity.RecruitmentEvent
import com.lhs.share.hub.repository.entity.RecruitmentPool
import com.lhs.share.hub.repository.entity.RecruitmentTemporaryAgent
import com.lhs.share.hub.service.recruitment.isPermanentRecruitmentPool
import java.time.LocalDate
import java.time.ZoneId
import kotlin.math.roundToLong

// 一个请求内共用归年结果。批次里的事件只贡献出货，不能再累加抽数。
internal class YearReviewDraws(
    projected: List<RecruitmentPool>,
    agents: List<RecruitmentTemporaryAgent>,
    private val dates: ClosedRange<LocalDate>,
    private val zone: ZoneId,
    currentYear: Boolean,
) {
    private class Pool(val source: RecruitmentPool, currentYear: Boolean) {
        val snapshot = source.mappedSnapshot ?: source.snapshot
        val permanent = isPermanentRecruitmentPool(snapshot)
        var pulls = if (permanent && !currentYear) 0L else source.progress ?: 0L
        var unknown = 0
        var fourStars = 0
        var golds = 0
    }

    private data class Gold(val event: ReviewGoldEvent, val order: Long)

    private val pools = projected.map { Pool(it, currentYear) }.filter { pool ->
        pool.permanent || pool.snapshot.startDate?.let { it in dates } == true
    }.associateBy { it.source.poolId }
    val poolIds get() = pools.keys
    private val temporary = agents.associateBy { it.agentId }
    private val batches = mutableMapOf<String, String>()
    private var knownPulls = 0L
    private var knownGolds = 0L
    private val golds = mutableListOf<Gold>()

    fun addBatch(batch: RecruitmentBatch) {
        val pool = pools[batch.poolId] ?: return
        if (pool.permanent && batch.createdAt.atZone(zone).toLocalDate() !in dates) return
        batches[batch.batchId] = batch.poolId
        pool.pulls = Math.addExact(pool.pulls, batch.totalPullCount)
    }

    fun addEvent(event: RecruitmentEvent) {
        val pool = pools[event.poolId] ?: return
        if (event.batchId != null) {
            if (batches[event.batchId] != event.poolId) return
        } else if (pool.permanent && (event.acquiredDate ?: event.createdAt.atZone(zone).toLocalDate()) !in dates) {
            return
        }
        if (event.agentSnapshot.rarity == 4) {
            pool.fourStars++
            return
        }
        if (event.agentSnapshot.rarity != 5) return
        pool.golds++
        if (event.pullSpan != null && event.pullSpan > 0) {
            knownPulls = Math.addExact(knownPulls, event.pullSpan)
            knownGolds++
        }
        if (event.pullSpan == null) {
            pool.unknown++
        } else if (event.batchId == null) {
            pool.pulls = Math.addExact(pool.pulls, event.pullSpan)
        }

        val agent = event.agentSnapshot
        val slot = pool.snapshot.upAgents.find { it.id == agent.agentId }
        val mapped = temporary[agent.agentId]
        val operatorId = slot?.operatorId ?: mapped?.mappedAgentId
        val name = slot?.name ?: mapped?.mappedName ?: agent.name
        // 归年依据不是获得日，未填写日期时不为海报编造日期。
        val row = ReviewGoldEvent(event.eventId, agent.agentId, operatorId, name, event.acquiredDate, event.poolId)
        golds.add(Gold(row, event.sortOrder))
    }

    fun pulls(): ReviewPulls {
        val rows = pools.values.filter { it.pulls > 0 || it.golds > 0 || it.fourStars > 0 }
            .sortedWith(compareBy({ it.permanent }, { it.snapshot.startDate }, { it.source.poolId }))
            .map { pool ->
                val snapshot = pool.snapshot
                ReviewDrawPool(
                    pool.source.poolId, snapshot.name, snapshot.startDate, snapshot.endDate,
                    if (pool.permanent) "permanent" else snapshot.poolType, safeCount(pool.pulls), pool.unknown,
                )
            }
        val unknown = rows.sumOf { it.unknownSpanCount }
        val total = rows.fold(0L) { n, row -> safeCount(Math.addExact(n, row.pulls)) }
        val average = if (knownGolds == 0L) null else (knownPulls.toDouble() / knownGolds * 100).roundToLong() / 100.0
        return ReviewPulls(total, golds.size, pools.values.sumOf { it.fourStars }, unknown, unknown > 0, rows, average)
    }

    fun recruitment(): ReviewRecruitment {
        val events = golds.sortedWith(compareBy<Gold>({ it.event.date == null }, { it.event.date }, { it.order }, { it.event.eventId }))
            .map { it.event }
        val grouped = events.groupBy { it.operatorId ?: it.agentId }.map { (id, rows) ->
            val first = rows.first()
            ReviewGold(id, first.operatorId, first.name, rows.size)
        }.sortedByDescending { it.count }
        val topPool = events.groupBy { it.poolId }.maxByOrNull { it.value.size }?.let { (id, rows) ->
            val ids = rows.mapTo(mutableSetOf()) { it.operatorId ?: it.agentId }
            val avatars = grouped.asSequence().map { it.agentId }.filter { it in ids }.take(4).toList()
            ReviewPool(pools.getValue(id).snapshot.name, rows.size, avatars)
        }
        return ReviewRecruitment(
            events.size, grouped, grouped.firstOrNull()?.takeIf { it.count >= 2 }, topPool, events, events.firstOrNull(),
        )
    }
}

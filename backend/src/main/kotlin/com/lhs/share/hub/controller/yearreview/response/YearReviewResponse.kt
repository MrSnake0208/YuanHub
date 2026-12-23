package com.lhs.share.hub.controller.yearreview.response

import java.time.Instant
import java.time.LocalDate

data class YearReviewResponse(
    val year: Int,
    val timezone: String,
    val fromDate: LocalDate,
    val throughDate: LocalDate,
    val generatedAt: Instant,
    val account: ReviewAccount,
    val journey: ReviewSection<ReviewJourney>,
    val records: ReviewSection<ReviewRecords>,
    val operators: ReviewSection<ReviewOperators>,
    val baijinbi: ReviewSection<ReviewCoins>,
    val inventory: ReviewSection<ReviewInventory>,
    val hearts: ReviewSection<List<ReviewHeart>>,
    val recruitment: ReviewSection<ReviewRecruitment>,
    val pulls: ReviewSection<ReviewPulls>,
)

data class ReviewAccount(val id: String, val name: String, val game: String)
data class ReviewSection<T>(val status: String, val data: T?, val errorCode: String? = null)
data class ReviewJourney(val startDate: LocalDate, val days: Long)
data class ReviewModule(val key: String, val n: Long)
data class ReviewDay(val date: LocalDate, val n: Long)
data class ReviewRecords(
    val total: Long,
    val days: Int,
    val firstRecordDate: LocalDate?,
    val months: List<Long>,
    val modules: List<ReviewModule>,
    val busiestDay: ReviewDay?,
)

data class ReviewOperators(
    val currentRecordedCount: Int,
    val featuredIds: List<String>,
    val sort: String,
    val owned: Int,
    val ownedIds: List<String>,
    val awakened: Int,
    val awakenedIds: List<String>,
    val fivePlus: Int,
)

data class ReviewCoins(
    val rewardAcquired: Long,
    val recordedSpent: Long,
    val monthsIn: List<Long>,
    val monthsOut: List<Long>,
    val spentParts: List<ReviewSpending>,
    val adjustedIn: Long,
    val adjustedOut: Long,
)
data class ReviewSpending(val key: String, val value: Long, val tickets: Long? = null)
data class ReviewInventory(val snapshotDate: LocalDate, val baijinbi: Long, val tickets: Long)
data class ReviewHeart(val operatorId: String, val count: Long)

data class ReviewPulls(
    val total: Long,
    val golds: Int,
    val fourStars: Int,
    val unknownSpanCount: Int,
    val incomplete: Boolean,
    val pools: List<ReviewDrawPool>,
    val averageGoldPulls: Double?,
)
data class ReviewDrawPool(
    val id: String,
    val name: String,
    val start: LocalDate?,
    val end: LocalDate?,
    val type: String?,
    val pulls: Long,
    val unknownSpanCount: Int,
)
data class ReviewGoldEvent(
    val eventId: String,
    val agentId: String,
    val operatorId: String?,
    val name: String,
    val date: LocalDate?,
    val poolId: String,
)
data class ReviewGold(val agentId: String, val operatorId: String?, val name: String, val count: Int)
data class ReviewPool(val name: String, val count: Int, val agentIds: List<String>)
data class ReviewRecruitment(
    val goldCount: Int,
    val golds: List<ReviewGold>,
    val topGold: ReviewGold?,
    val topPool: ReviewPool?,
    val goldEvents: List<ReviewGoldEvent>,
    val firstGold: ReviewGoldEvent?,
)

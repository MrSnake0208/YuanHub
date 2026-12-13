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
    val operators: ReviewSection<ReviewOperators>,
    val baijinbi: ReviewSection<ReviewCoins>,
    val hearts: ReviewSection<List<ReviewHeart>>,
    val recruitment: ReviewSection<ReviewRecruitment>,
)

data class ReviewAccount(val id: String, val name: String, val game: String)
data class ReviewSection<T>(val status: String, val data: T?, val errorCode: String? = null)
data class ReviewJourney(val startDate: LocalDate, val days: Long)
data class ReviewOperators(val currentRecordedCount: Int, val featuredIds: List<String>, val sort: String)
data class ReviewCoins(val rewardAcquired: Long, val recordedSpent: Long)
data class ReviewHeart(val operatorId: String, val count: Long)
data class ReviewGold(val agentId: String, val operatorId: String?, val name: String, val date: LocalDate)
data class ReviewDay(val date: LocalDate, val count: Int, val agents: List<ReviewGold>)
data class ReviewRecruitment(
    val datedGoldCount: Int,
    val golds: List<ReviewGold>,
    val firstGold: ReviewGold?,
    val busiestDay: ReviewDay?,
)

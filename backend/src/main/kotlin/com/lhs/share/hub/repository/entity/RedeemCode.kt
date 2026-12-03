package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("redeem_codes")
data class RedeemCode(
    @Id val id: String,
    val game: String,
    val code: String,
    val rewards: String,
    val sourceNote: String?,
    val sourceUrl: String?,
    val startAt: Instant?,
    val expireAt: Instant?,
    val enabled: Boolean,
    val createdBy: String,
    val createdAt: Instant,
    val updatedBy: String,
    val updatedAt: Instant,
    @Version val version: Long? = null,
    val eventId: String? = null,
)

@Document("redeem_code_records")
data class RedeemCodeRecord(
    @Id val id: String,
    val userId: String,
    val accountId: String,
    val game: String,
    val codeId: String,
    val redeemedAt: Instant,
)

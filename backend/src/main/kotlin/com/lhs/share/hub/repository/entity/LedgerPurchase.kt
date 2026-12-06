package com.lhs.share.hub.repository.entity

import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("hub_ledger_purchases")
data class LedgerPurchase(
    val userId: String,
    val accountId: String,
    val game: String,
    val contentId: Long,
    val quotaKey: String,
    val purchasedQty: Int,
    val updatedAt: Instant,
)

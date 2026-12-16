package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.TrainingRunReceipt
import org.springframework.data.mongodb.repository.MongoRepository

interface TrainingRunReceiptRepository : MongoRepository<TrainingRunReceipt, String> {
    fun findByIdAndUserIdAndAccountId(id: String, userId: String, accountId: String): TrainingRunReceipt?
    fun findByUserIdAndAccountIdAndTicketHash(userId: String, accountId: String, ticketHash: String): TrainingRunReceipt?
    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String)
}

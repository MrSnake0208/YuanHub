package com.lhs.share.hub.repository.entity

import com.fasterxml.jackson.annotation.JsonIgnore
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.annotation.JsonNaming
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class OperatorTrainingRun(
    val runId: String,
    val status: String,
    val reservePlanId: String,
    val planName: String,
    val createdAt: Instant,
    val updatedAt: Instant,
    val entries: List<TrainingRunEntry>,
    val openBatch: TrainingRunBatch? = null,
    @get:JsonIgnore val connectionId: String? = null,
    @get:JsonIgnore val authorizationVersion: Long? = null,
    @get:JsonIgnore val gameEpoch: Long? = null,
    @get:JsonIgnore val reserveRevision: Long? = null,
    @get:JsonIgnore val lastExecutionId: String? = null,
)

@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TrainingRunEntry(val groupId: String, val stageLevel: Int, val plannedRuns: Int, val completedRuns: Int = 0)

@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TrainingRunBatch(
    val executionId: String,
    val instanceId: String,
    val groupId: String,
    val stageLevel: Int,
    val runs: Int,
    val status: String,
    val claimedAt: Instant,
)

@Document("operator_training_receipts")
@CompoundIndex(name = "training_receipt_owner", def = "{'userId':1,'accountId':1}")
data class TrainingRunReceipt(
    @Id val id: String,
    val userId: String,
    val accountId: String,
    val result: String? = null,
    val actualRuns: Int? = null,
    val runId: String? = null,
    val connectionId: String? = null,
    val authorizationVersion: Long? = null,
    val gameEpoch: Long? = null,
    val ticketHash: String? = null,
    val expiresAt: Instant? = null,
    val manual: Boolean = false,
    val uncertain: Boolean = false,
)

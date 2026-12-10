package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.index.Indexed
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

/** 心纸统计自己的化极目标，与养成规划目标分开保存。 */
@Document("operator_heart_target")
@CompoundIndex(
    name = "idx_operator_heart_target_owner_unique",
    def = "{'userId': 1, 'accountId': 1, 'operatorId': 1}",
    unique = true,
)
data class OperatorHeartTarget(
    @Id val id: String? = null,
    @Indexed val userId: String,
    val accountId: String,
    val operatorId: String,
    /** 化极阶段：(星 - 1) * 6 + 节点 + 1，25 表示 5 星。 */
    val targetStage: Int,
    /** 目标为觉醒，此时 targetStage 固定为 25。 */
    val awakening: Boolean = false,
    val revision: Long = 1,
    val createdAt: Instant = Instant.now(),
    val updatedAt: Instant = Instant.now(),
)

package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.InventoryRecord
import org.springframework.data.domain.Page
import org.springframework.data.domain.Pageable
import org.springframework.data.mongodb.repository.Aggregation
import org.springframework.data.mongodb.repository.Meta
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query
import java.time.Instant
import java.util.stream.Stream

/**
 * 库存/奖励流水仓储(HubBackend.inventory_records)
 *
 * 由 [com.lhs.share.config.mongo.HubMongoConfig] 路由到 hubMongoTemplate。
 * 铁律:本接口必须位于 com.lhs.share.hub.repository 顶层包,否则不被
 * HubMongoConfig 扫描而落入主库(MaaBackend)。
 *
 * 幂等键为 (userId, recordId),由唯一复合索引 idx_user_record_unique 保证,
 * 实体中因此不单独 @Indexed recordId。时段获得量由服务层通过聚合
 * record_type = "reward_delta" 完成,这里只提供归属安全的读写原语。
 */
interface InventoryRecordRepository : MongoRepository<InventoryRecord, String> {
    /**
     * 按用户 + 幂等 id 查询;不存在时返回 null(幂等校验用)
     */
    fun findByUserIdAndAccountIdAndRecordId(userId: String, accountId: String, recordId: String): InventoryRecord?

    fun findFirstByUserIdAndAccountIdAndEntityTypeAndEntriesIdAndEffectiveAtAfterOrderByEffectiveAtDesc(
        userId: String,
        accountId: String,
        entityType: String,
        entryId: String,
        baseline: Instant,
    ): InventoryRecordTime?

    /**
     * 按用户查询流水,按生效时间降序(排查导入结果用)
     */
    fun findByUserIdAndAccountIdOrderByEffectiveAtDesc(userId: String, accountId: String): List<InventoryRecord>

    /**
     * 按用户与账号读取历史流水，供库存重放。
     */
    fun findByUserIdAndAccountIdOrderByEffectiveAtAsc(userId: String, accountId: String): List<InventoryRecord>

    @Query(
        value = "{'userId': ?0, 'accountId': ?1, 'entityType': ?2, 'recordType': 'resource_delta', 'transactionId': /^upgrade_/}",
        fields = "{'transactionId': 1, '_id': 0}",
    )
    fun replayUndoIds(userId: String, accountId: String, entityType: String): List<InventoryUndoId>

    // Sort only keys, then fetch each indexed document in replay order; never buffer the account's snapshot bodies.
    @Meta(cursorBatchSize = 32, allowDiskUse = true)
    @Aggregation(
        "{'\$match': {'userId': ?0, 'accountId': ?1, 'entityType': ?2}}",
        "{'\$project': {'effectiveAt': 1, 'resourceRevision': 1, 'rank': {'\$switch': { 'branches': [" +
            "{'case': {'\$in': ['\$recordType', ['reward_delta', 'resource_delta']]}, 'then': 0}," +
            "{'case': {'\$eq': ['\$recordType', 'stock_snapshot']}, 'then': 1}], 'default': 2}}}}",
        "{'\$sort': {'effectiveAt': 1, 'rank': 1, 'resourceRevision': 1, '_id': 1}}",
        "{'\$lookup': {'from': 'inventory_records', 'localField': '_id', 'foreignField': '_id', 'as': 'record'}}",
        "{'\$unwind': '\$record'}",
        "{'\$replaceRoot': {'newRoot': '\$record'}}",
    )
    fun streamForReplay(userId: String, accountId: String, entityType: String): Stream<InventoryRecord>

    @Query(
        "{'userId': ?0, 'accountId': ?1, 'recordType': 'reward_delta', 'effectiveAt': {'\$gte': ?2, '\$lte': ?3}}",
        sort = "{'effectiveAt': 1}",
    )
    fun findRewardsForExport(userId: String, accountId: String, first: Instant, last: Instant): List<InventoryRecord>

    fun findFirstByUserIdAndAccountIdAndEntityTypeOrderByEffectiveAtDesc(
        userId: String,
        accountId: String,
        entityType: String,
    ): InventoryRecord?

    /**
     * 按用户 + 记录类型 + 生效时间区间分页查询(时段统计用,区间 [from, to))
     */
    fun findByUserIdAndAccountIdAndRecordTypeAndEffectiveAtGreaterThanEqualAndEffectiveAtLessThan(
        userId: String,
        accountId: String,
        recordType: String,
        from: Instant,
        to: Instant,
        pageable: Pageable,
    ): Page<InventoryRecord>

    fun findFirstByUserIdAndAccountIdAndSourceConnectionIdAndStockEffectOrderByReceivedAtAsc(
        userId: String,
        accountId: String,
        sourceConnectionId: String,
        stockEffect: String,
    ): InventoryRecord?

    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String)
}

data class InventoryRecordTime(val effectiveAt: Instant)

data class InventoryUndoId(val transactionId: String)

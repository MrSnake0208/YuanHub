package com.lhs.share.hub.controller.inventory.response

import com.fasterxml.jackson.annotation.JsonInclude
import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.RecordEntry
import io.swagger.v3.oas.annotations.media.Schema
import java.time.Instant

/**
 * 导入记录列表项(记录排查与删除入口)
 *
 * Jackson SNAKE_CASE 序列化:record_id / record_type / entity_type /
 * acquisition_channel / stamina_cost / dispatch_hours / effective_at / received_at / stock_effect。
 */
data class InventoryRecordListItemDto(
    val accountId: String,
    val recordId: String,
    val recordType: String,
    val entityType: String,
    val acquisitionChannel: String?,
    @field:JsonInclude(JsonInclude.Include.NON_NULL)
    val staminaCost: Long?,
    @field:JsonInclude(JsonInclude.Include.NON_NULL)
    val dispatchHours: Long? = null,
    val effectiveAt: Instant,
    val receivedAt: Instant,
    val stockEffect: String,
    val transactionId: String?,
    val entries: List<InventoryRecordEntryDto>,
    val resourceRevision: Long? = null,
    val snapshotScope: String? = null,
    @field:Schema(description = "同一笔升级中对应的消耗或撤销返还记录；需要 details=true")
    val pairedRecordId: String? = null,
    @field:Schema(description = "用于比较数量的上一条盘点的生效时间；需要 details=true")
    val previousSnapshotAt: Instant? = null,
) {
    companion object {
        fun of(
            record: InventoryRecord,
            previousCounts: Map<String, Long> = emptyMap(),
            pairedRecordId: String? = null,
            previousSnapshotAt: Instant? = null,
        ): InventoryRecordListItemDto = InventoryRecordListItemDto(
            accountId = record.accountId,
            recordId = record.recordId,
            recordType = record.recordType,
            entityType = record.entityType,
            acquisitionChannel = record.acquisitionChannel,
            staminaCost = record.staminaCost,
            dispatchHours = record.dispatchHours,
            effectiveAt = record.effectiveAt,
            receivedAt = record.receivedAt,
            stockEffect = record.stockEffect,
            transactionId = record.transactionId,
            entries = record.entries.map { entry ->
                InventoryRecordEntryDto.of(entry, previousCounts[entry.id])
            },
            resourceRevision = record.resourceRevision,
            snapshotScope = record.snapshotScope,
            pairedRecordId = pairedRecordId,
            previousSnapshotAt = previousSnapshotAt,
        )
    }
}

/**
 * 记录条目
 */
data class InventoryRecordEntryDto(
    val id: String,
    val name: String?,
    val count: Long,
    val originalCount: Long? = null,
    @field:Schema(description = "上一条匹配的库存快照中的数量；需要 details=true，未观测时为空")
    val previousCount: Long? = null,
) {
    val corrected: Boolean get() = originalCount != null

    companion object {
        fun of(entry: RecordEntry, previousCount: Long? = null) =
            InventoryRecordEntryDto(entry.id, entry.name, entry.count, entry.originalCount, previousCount)
    }
}

data class InventoryEntryCorrectionResponse(val entry: InventoryRecordEntryDto, val inventoryRevision: Long)

data class InventoryEntriesCorrectionResponse(val entries: List<InventoryRecordEntryDto>, val inventoryRevision: Long)

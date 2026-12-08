package com.lhs.share.hub.controller.inventory.response

import com.lhs.share.hub.repository.entity.InventoryRecord
import com.lhs.share.hub.repository.entity.RecordEntry
import io.swagger.v3.oas.annotations.media.Schema
import java.time.Instant

/**
 * 导入记录列表项(记录排查与删除入口)
 *
 * Jackson SNAKE_CASE 序列化:record_id / record_type / entity_type /
 * acquisition_channel / stamina_cost / effective_at / received_at / stock_effect。
 */
data class InventoryRecordListItemDto(
    val accountId: String,
    val recordId: String,
    val recordType: String,
    val entityType: String,
    val acquisitionChannel: String?,
    val staminaCost: Long?,
    val effectiveAt: Instant,
    val receivedAt: Instant,
    val stockEffect: String,
    val transactionId: String?,
    val entries: List<InventoryRecordEntryDto>,
    val resourceRevision: Long? = null,
    val snapshotScope: String? = null,
    @field:Schema(description = "同一笔升级中对应的消耗或撤销返还记录；需要 details=true")
    val pairedRecordId: String? = null,
) {
    companion object {
        fun of(
            record: InventoryRecord,
            previousCounts: Map<String, Long> = emptyMap(),
            pairedRecordId: String? = null,
        ): InventoryRecordListItemDto = InventoryRecordListItemDto(
            accountId = record.accountId,
            recordId = record.recordId,
            recordType = record.recordType,
            entityType = record.entityType,
            acquisitionChannel = record.acquisitionChannel,
            staminaCost = record.staminaCost,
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
    @field:Schema(description = "同账号、同对象类型的上一次库存快照中的数量；需要 details=true，未观测时为空")
    val previousCount: Long? = null,
) {
    val corrected: Boolean get() = originalCount != null

    companion object {
        fun of(entry: RecordEntry, previousCount: Long? = null) =
            InventoryRecordEntryDto(entry.id, entry.name, entry.count, entry.originalCount, previousCount)
    }
}

data class InventoryEntryCorrectionResponse(val entry: InventoryRecordEntryDto, val inventoryRevision: Long)

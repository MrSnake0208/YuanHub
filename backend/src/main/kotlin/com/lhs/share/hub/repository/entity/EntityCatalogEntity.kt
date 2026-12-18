package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.index.Indexed
import org.springframework.data.mongodb.core.mapping.Document
import java.io.Serializable
import java.time.Instant

/**
 * 对象目录条目(HubBackend.entity_catalog)
 *
 * 跨平台主键为 (entityType, entityId)；名称、分类与图标是可维护的展示信息。
 */
@Document("entity_catalog")
@CompoundIndex(
    name = "idx_catalog_entity_unique",
    def = "{'entityType': 1, 'entityId': 1}",
    unique = true,
)
data class EntityCatalogEntity(
    @Id
    val id: String? = null,
    /**
     * 对象类型: item | agent
     */
    @Indexed
    val entityType: String,
    /**
     * 跨平台稳定的密探或物品 ID。
     */
    val entityId: String,
    /**
     * 展示名称
     */
    val name: String,
    /**
     * 可选分类，仅适用于 item。
     */
    val category: String? = null,
    /**
     * 加载目录时的 catalog_version，便于排查版本差异。
     */
    val catalogVersion: String,
    val createdAt: Instant = Instant.now(),
    val aliases: Set<String> = emptySet(),
    val iconRevision: String? = null,
    val iconBytes: ByteArray? = null,
    val updatedBy: String? = null,
    val updatedAt: Instant? = null,
    val iconLink: String? = null,
) : Serializable

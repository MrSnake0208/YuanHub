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
     * 跨平台稳定 id(operators.json 的 formal id 或 items.json 的 id)
     */
    val entityId: String,
    /**
     * 展示名称
     */
    val name: String,
    /**
     * 可选目录分类；item 使用 MaaYuan 道具目录分类，agent 当前不提供。
     */
    val category: String? = null,
    /**
     * 目录版本(来源于加载时的 catalog_version,便于排查)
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

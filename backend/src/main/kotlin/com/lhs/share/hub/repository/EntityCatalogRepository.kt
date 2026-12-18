package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.EntityCatalogEntity
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query
import org.springframework.data.mongodb.repository.Update

/**
 * 对象目录仓储(HubBackend.entity_catalog)
 *
 * 由 [com.lhs.share.config.mongo.HubMongoConfig] 路由到 hubMongoTemplate。
 * 铁律:本接口必须位于 com.lhs.share.hub.repository 顶层包,否则不被
 * HubMongoConfig 扫描而落入主库(MaaBackend)。
 *
 * (entityType, entityId) 由唯一复合索引保证；目录读取不加载图标二进制。
 */
interface EntityCatalogRepository : MongoRepository<EntityCatalogEntity, String> {
    @Query("{ 'entityType': 'item', 'entityId': ?0, 'iconLink': null }")
    @Update("{ '\$set': { 'iconLink': ?1 } }")
    fun fillIconLink(entityId: String, link: String)

    /**
     * 按对象类型 + 稳定 id 查询;不存在时返回 null(导入校验用)
     */
    @Query(value = "{ 'entityType': ?0, 'entityId': ?1 }", fields = "{ 'iconBytes': 0 }")
    fun findByEntityTypeAndEntityId(entityType: String, entityId: String): EntityCatalogEntity?

    /**
     * 列出某对象类型的全部目录条目(目录查询/加载用)
     */
    @Query(value = "{ 'entityType': ?0 }", fields = "{ 'iconBytes': 0 }", sort = "{ 'entityId': 1 }")
    fun findByEntityTypeOrderByEntityIdAsc(entityType: String): List<EntityCatalogEntity>
}

package com.lhs.share.hub.service.inventory

import com.lhs.share.hub.controller.inventory.request.ItemCatalogWriteRequest
import com.lhs.share.hub.controller.inventory.response.AdminItemCatalogEntry
import com.lhs.share.hub.controller.inventory.response.AdminItemCatalogResponse
import com.lhs.share.hub.repository.EntityCatalogRepository
import com.lhs.share.hub.repository.entity.EntityCatalogEntity
import com.lhs.share.hub.service.CatalogImageLinks
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.web.multipart.MultipartFile
import java.time.Instant
import java.util.UUID

@Service
class ItemCatalogAdminService(
    private val catalog: EntityCatalogService,
    private val repository: EntityCatalogRepository,
    private val imageLinks: CatalogImageLinks,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
) {
    fun list(): AdminItemCatalogResponse {
        val rows = catalog.itemRows()
        return AdminItemCatalogResponse(catalog.itemCategories(rows), rows.map(::response))
    }

    fun create(request: ItemCatalogWriteRequest, file: MultipartFile?, actor: String): AdminItemCatalogEntry {
        val name = validate(request)
        if (repository.findByEntityTypeAndEntityId("item", request.id) != null) duplicateId()
        val icon = file?.let(ItemCatalogIcon::read)
        val now = Instant.ofEpochMilli(System.currentTimeMillis())
        val row = try {
            repository.insert(
                EntityCatalogEntity(
                    entityType = "item",
                    entityId = request.id,
                    name = name,
                    category = request.category,
                    catalogVersion = now.toString(),
                    iconRevision = icon?.let { UUID.randomUUID().toString() },
                    iconBytes = icon,
                    iconLink = request.iconLink?.trim(),
                    updatedBy = actor,
                    updatedAt = now,
                ),
            )
        } catch (_: DuplicateKeyException) {
            duplicateId()
        }
        catalog.itemChanged()
        return response(row)
    }

    fun update(id: String, request: ItemCatalogWriteRequest, file: MultipartFile?, actor: String): AdminItemCatalogEntry {
        if (id != request.id) invalid("道具 ID 创建后不可修改")
        val name = validate(request)
        val existing = repository.findByEntityTypeAndEntityId("item", id)
            ?: throw InventoryApiException(HttpStatus.NOT_FOUND, "item_not_found", "道具不存在")
        val icon = file?.let(ItemCatalogIcon::read)
        val now = maxOf(Instant.ofEpochMilli(System.currentTimeMillis()), existing.updatedAt?.plusMillis(1) ?: Instant.EPOCH)
        val query = Query.query(itemCriteria(id).and("updatedAt").`is`(request.updatedAt))
        query.fields().exclude("iconBytes")
        val update = Update()
            .set("name", name)
            .set("category", request.category)
            .set("catalogVersion", now.toString())
            .set("updatedBy", actor)
            .set("updatedAt", now)
        if (name != existing.name) update.addToSet("aliases", existing.name)
        request.iconLink?.let { update.set("iconLink", it.trim()) }
        if (icon != null) {
            update.set("iconRevision", UUID.randomUUID().toString()).set("iconBytes", icon)
        }

        val row = mongo.findAndModify(query, update, FindAndModifyOptions.options().returnNew(true), EntityCatalogEntity::class.java)
            ?: throw InventoryApiException(HttpStatus.CONFLICT, "item_changed", "道具已被修改，请返回列表，刷新目录后再编辑")
        catalog.itemChanged()
        return response(row)
    }

    fun icon(id: String, revision: String): ByteArray? {
        val query = Query.query(itemCriteria(id).and("iconRevision").`is`(revision))
        return mongo.findOne(query, EntityCatalogEntity::class.java)?.iconBytes
    }

    private fun validate(request: ItemCatalogWriteRequest): String {
        if (request.id.length > 64 || !EntityCatalogService.ITEM_ID.matches(request.id)) {
            invalid("道具 ID 只能包含小写字母、数字和下划线，最多 64 字符")
        }
        val link = request.iconLink?.trim()
        if (!link.isNullOrEmpty() && !imageLinks.allowed(link)) invalid("请填写允许域名下的 HTTPS 图片链接")
        val name = request.name.trim()
        if (name.isEmpty() || name.length > 80 || name.any(Char::isISOControl)) invalid("道具名称须为 1–80 个字符")
        if (request.category !in catalog.itemCategories()) invalid("请从现有道具分类中选择")
        return name
    }

    private fun response(row: EntityCatalogEntity): AdminItemCatalogEntry {
        val item = catalog.publicItem(row)
        return AdminItemCatalogEntry(
            item.id,
            item.name,
            requireNotNull(item.category),
            item.aliases.orEmpty(),
            item.iconUrl,
            row.updatedBy,
            row.updatedAt,
            item.iconLink,
        )
    }

    private fun itemCriteria(id: String): Criteria = Criteria.where("entityType").`is`("item").and("entityId").`is`(id)

    private fun invalid(message: String): Nothing =
        throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "invalid_item_catalog_entry", message)

    private fun duplicateId(): Nothing = throw InventoryApiException(HttpStatus.CONFLICT, "item_id_conflict", "此道具 ID 已存在")
}

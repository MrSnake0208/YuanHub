package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.BattleDraft
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.index.Index
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Repository
import java.time.Instant

enum class BattleDraftKind(val collection: String) {
    TEAM("battle_drafts"),
    PANEL("battle_panel_drafts"),
}

@Repository
class BattleDraftRepository(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    private val panelIndex by lazy {
        template.indexOps(BattleDraftKind.PANEL.collection).ensureIndex(
            Index().on("userId", Sort.Direction.ASC).on("accountId", Sort.Direction.ASC).on("slot", Sort.Direction.ASC)
                .unique().named("battle_panel_draft_slot"),
        )
    }
    private fun owner(userId: String, accountId: String) = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)

    fun list(userId: String, accountId: String, kind: BattleDraftKind = BattleDraftKind.TEAM): List<BattleDraft> = template.find(
        Query(owner(userId, accountId)).with(Sort.by(Sort.Direction.DESC, "updatedAt")),
        BattleDraft::class.java,
        kind.collection,
    )

    fun find(userId: String, accountId: String, id: String, kind: BattleDraftKind = BattleDraftKind.TEAM): BattleDraft? =
        template.findOne(Query(owner(userId, accountId).and("_id").`is`(id)), BattleDraft::class.java, kind.collection)

    /** 依次尝试空闲槽位；唯一索引冲突说明被并发请求占用，继续下一个。全部占满返回 null。 */
    fun insert(
        userId: String,
        accountId: String,
        limit: Int,
        kind: BattleDraftKind = BattleDraftKind.TEAM,
        build: (slot: Int) -> BattleDraft,
    ): BattleDraft? {
        if (kind == BattleDraftKind.PANEL) panelIndex
        val used = list(userId, accountId, kind).map { it.slot }.toSet()
        for (slot in 0 until limit) {
            if (slot in used) continue
            try {
                return template.insert(build(slot), kind.collection)
            } catch (_: DuplicateKeyException) {
                continue
            }
        }
        return null
    }

    fun replace(
        userId: String,
        accountId: String,
        id: String,
        expected: Long,
        title: String,
        game: String,
        payload: String,
        now: Instant,
        kind: BattleDraftKind = BattleDraftKind.TEAM,
    ): BattleDraft? = template.findAndModify(
        Query(owner(userId, accountId).and("_id").`is`(id).and("revision").`is`(expected)),
        Update().set("title", title).set("game", game).set("payloadJson", payload).set("updatedAt", now).inc("revision", 1L),
        FindAndModifyOptions.options().returnNew(true),
        BattleDraft::class.java,
        kind.collection,
    )

    fun delete(userId: String, accountId: String, id: String, kind: BattleDraftKind = BattleDraftKind.TEAM): Boolean =
        template.remove(Query(owner(userId, accountId).and("_id").`is`(id)), BattleDraft::class.java, kind.collection).deletedCount > 0
}

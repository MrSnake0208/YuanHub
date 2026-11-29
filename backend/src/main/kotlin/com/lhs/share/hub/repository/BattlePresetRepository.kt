package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.BattlePreset
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.stereotype.Repository

@Repository
class BattlePresetRepository(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) {
    private fun owner(userId: String, accountId: String) = Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId)

    private fun item(userId: String, accountId: String, id: String) = owner(userId, accountId).and("_id").`is`(id)

    fun list(userId: String, accountId: String): List<BattlePreset> =
        template.find(Query(owner(userId, accountId)).with(Sort.by(Sort.Direction.DESC, "updatedAt")), BattlePreset::class.java)

    fun find(userId: String, accountId: String, id: String): BattlePreset? =
        template.findOne(Query(item(userId, accountId, id)), BattlePreset::class.java)

    private fun nameTaken(preset: BattlePreset): Boolean =
        template.exists(
            Query(owner(preset.userId, preset.accountId).and("game").`is`(preset.game).and("name").`is`(preset.name)),
            BattlePreset::class.java,
        )

    /** 只有槽位被并发创建抢占时才尝试下一个槽位，重名交给调用方处理。 */
    fun insert(preset: BattlePreset, limit: Int): BattlePreset? {
        val existing = list(preset.userId, preset.accountId)
        if (existing.any { it.game == preset.game && it.name == preset.name }) {
            throw DuplicateKeyException("Battle preset name already exists")
        }
        val used = existing.mapTo(mutableSetOf()) { it.slot }
        for (slot in 0 until limit) {
            if (slot in used) continue
            try {
                return template.insert(preset.copy(slot = slot))
            } catch (conflict: DuplicateKeyException) {
                if (nameTaken(preset)) throw conflict
            }
        }
        return null
    }

    fun update(preset: BattlePreset): BattlePreset? = template.findAndModify(
        Query(item(preset.userId, preset.accountId, preset.id).and("revision").`is`(preset.revision)),
        Update().set("name", preset.name).set("membersJson", preset.membersJson).set("updatedAt", preset.updatedAt).inc("revision", 1L),
        FindAndModifyOptions.options().returnNew(true),
        BattlePreset::class.java,
    )

    fun delete(userId: String, accountId: String, id: String): Boolean =
        template.remove(Query(item(userId, accountId, id)), BattlePreset::class.java).deletedCount > 0
}

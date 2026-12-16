package com.lhs.share.openapi

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.repository.entity.RecruitmentSyncPair
import com.lhs.share.hub.repository.entity.RecruitmentSyncReceipt
import com.lhs.share.hub.service.recruitment.syncDigest
import com.lhs.share.hub.service.recruitment.syncId
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.stereotype.Service

/** 仅延续历史上已经绑定的招募副本，不据此签发新配对或扩展其他权限。 */
@Service
class LegacyRecruitmentAccess(
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    private val accounts: SubAccountRepository,
    private val mapper: ObjectMapper,
) {
    internal fun evidence(token: OpenApiToken, pairId: String? = null): List<Int> {
        // 旧网页在双向同步上线时提交的完整直接权限。旧标签或任意三项基础权限不足以证明用途。
        if (token.id == null || token.presetKind != "YUANASSIST" ||
            !token.scope.containsAll(listOf(10001, 10002, 20004, 20001, 20007, 30004, 30005))
        ) return emptyList()
        val account = accounts.findByUserIdAndAccountId(token.userId, token.accountId) ?: return emptyList()
        if (account.id == null || account.gameChangedAt?.isAfter(token.createTime) == true) return emptyList()
        val epoch = syncDigest(mapper.writeValueAsString(listOf(account.id, account.createdAt)))
        fun owner() = Criteria.where("userId").`is`(token.userId).and("accountId").`is`(token.accountId)
            .and("connectionId").`is`(token.id)
        val criteria = owner().and("game").`is`(account.game).and("archiveEpoch").`is`(epoch)
        if (pairId != null) criteria.and("_id").`is`(pairId)
        val pairs = mongo.find(Query.query(criteria).limit(33), RecruitmentSyncPair::class.java)
        if (pairs.isEmpty() || pairs.size > 32 || pairs.any {
                it.bindingEpoch != syncId(epoch, it.replicaId, it.localArchiveId)
            }
        ) return emptyList()
        val uploaded = mongo.exists(
            Query.query(
                owner().and("direction").`is`("upload").and("status").`is`("COMMITTED")
                    .orOperator(pairs.map { Criteria.where("pairId").`is`(it.pairId).and("bindingEpoch").`is`(it.bindingEpoch) }),
            ),
            RecruitmentSyncReceipt::class.java,
        )
        return buildList {
            add(OpenApiPermission.RECRUITMENT_SYNC_READ.code)
            if (uploaded) add(OpenApiPermission.RECRUITMENT_SYNC_WRITE.code)
        }
    }
}

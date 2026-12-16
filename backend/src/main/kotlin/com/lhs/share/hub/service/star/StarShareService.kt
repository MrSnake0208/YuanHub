package com.lhs.share.hub.service.star

import com.lhs.share.hub.controller.star.response.StarShareEntry
import com.lhs.share.hub.controller.star.response.StarShareResponse
import com.lhs.share.hub.controller.star.response.StarWorkspaceBagResponse
import com.lhs.share.hub.controller.star.response.StarWorkspaceExperienceResponse
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.notShared
import org.springframework.stereotype.Service

internal fun StarStateCurrent.belongsToGame(account: SubAccount): Boolean =
    userId == account.userId && accountId == account.accountId && shareGameSince == account.gameChangedAt

internal fun catalogStone(kind: String, name: String?): String? = when (kind) {
    "main" -> name?.takeIf { it in StarStoneCatalog.MAIN_NAMES }
    "support" -> name?.takeIf { it in StarStoneCatalog.SUPPORT_NAMES }
    else -> null
}

internal fun StarStateEntry.validShareStone(): Boolean =
    kind in setOf("main", "support") && quality in setOf("orange", "purple", "blue", "green", "white") &&
        level in 1..StarBreakthroughRules.maximumLevel(quality)

@Service
class StarShareService(private val policy: SharePolicy, private val states: StarStateCurrentRepository) {
    fun view(code: String): StarShareResponse {
        val grant = policy.authorized(code, "star")
        val account = grant.account
        val state = states.findByUserIdAndAccountId(account.userId, account.accountId)
        if (state != null && (state.userId != account.userId || state.accountId != account.accountId ||
                !state.belongsToGame(account))
        ) notShared()
        val inventory = state?.inventory.orEmpty().filter { it.validShareStone() }.map {
            StarShareEntry(
                it.kind, catalogStone(it.kind, it.name) ?: "未收录星石", it.quality, it.level,
                it.breakthroughStage?.takeIf { stage -> stage in StarBreakthroughRules.allowed(it.level, it.quality) },
            )
        }
        val response = StarShareResponse(
            account.game, grant.availableViews, state != null, state?.updatedAt, inventory,
            state?.bag?.let {
                val count = it.currentCount
                val capacity = it.capacity
                if (count != null && capacity != null && count in 0..capacity && capacity > 0) {
                    StarWorkspaceBagResponse(count, capacity)
                } else null
            },
            state?.experience?.let {
                StarWorkspaceExperienceResponse(
                    it.orange?.takeIf { n -> n >= 0 }, it.purple?.takeIf { n -> n >= 0 }, it.white?.takeIf { n -> n >= 0 },
                )
            },
        )
        policy.recheck(grant, "star")
        return response
    }
}

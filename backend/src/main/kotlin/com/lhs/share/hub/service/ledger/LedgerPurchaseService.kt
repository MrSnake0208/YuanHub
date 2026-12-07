package com.lhs.share.hub.service.ledger

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.LedgerCatalogRepository
import com.lhs.share.hub.repository.LedgerPurchaseRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.service.recruitment.RecruitmentService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant

data class LedgerPurchaseWrite(val accountId: String, val game: String, val contentId: Long, val quotaKey: String, val purchasedQty: Int)

data class LedgerPurchaseResponse(val contentId: Long, val quotaKey: String, val purchasedQty: Int, val updatedAt: Instant?)

@Service
class LedgerPurchaseService(
    private val purchases: LedgerPurchaseRepository,
    private val catalog: LedgerCatalogRepository,
    private val accounts: SubAccountRepository,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
) {
    fun list(userId: String, accountId: String, game: String): List<LedgerPurchaseResponse> {
        requireAccountGame(userId, accountId, game)
        val currentKeys = catalog.packages().filter { it.enabled && it.game == game }
            .associate { it.contentId to it.quotaBatch.orEmpty() }
        return purchases.list(userId, accountId, game).mapNotNull {
            if (it.quotaKey == currentKeys[it.contentId]) {
                LedgerPurchaseResponse(it.contentId, it.quotaKey, it.purchasedQty, it.updatedAt)
            } else {
                null
            }
        }
    }

    fun setQuantity(userId: String, input: LedgerPurchaseWrite): LedgerPurchaseResponse = try {
        checkNotNull(
            transaction.execute {
                val (accountId, game, contentId, expectedKey, quantity) = input
                val accountGame = requireAccountGame(userId, accountId, game)
                val pkg = catalog.findPackage("$game:$contentId")?.takeIf { it.enabled && it.game == game && it.contentId == contentId }
                    ?: fail(HttpStatus.NOT_FOUND, "公共礼包不存在或已停用")
                val quotaKey = pkg.quotaBatch.orEmpty()
                if (expectedKey != quotaKey) fail(HttpStatus.CONFLICT, "礼包限购批次已变化，请重新读取目录")
                if (quantity !in 0..pkg.limit) fail(HttpStatus.BAD_REQUEST, "已购数量必须为 0 至 ${pkg.limit} 的整数")
                // 与账号删除和改游戏使用同一事务写栅栏，避免并发留下孤立记录。
                if (!accounts.fenceRecruitmentWrite(userId, accountId, accountGame)) accountChanged()
                val updatedAt = purchases.setQuantity(userId, accountId, game, contentId, quotaKey, quantity)
                LedgerPurchaseResponse(contentId, quotaKey, quantity, updatedAt)
            },
        )
    } catch (error: RuntimeException) {
        if (RecruitmentService.isWriteConflict(error)) accountChanged()
        throw error
    }

    private fun requireAccountGame(userId: String, accountId: String, game: String): String {
        val account = accounts.findByUserIdAndAccountId(userId, accountId) ?: fail(HttpStatus.NOT_FOUND, "账号不存在")
        val expectedGame = when (game) {
            "daihao" -> "代号鸢"
            "ru" -> "如鸢"
            else -> fail(HttpStatus.BAD_REQUEST, "游戏仅支持 daihao 或 ru")
        }
        if (account.game != expectedGame) fail(HttpStatus.BAD_REQUEST, "游戏与子账号所属游戏不一致")
        return expectedGame
    }

    private fun accountChanged(): Nothing = fail(HttpStatus.CONFLICT, "账号或已购记录正在修改，请重试")

    private fun fail(status: HttpStatus, message: String): Nothing = throw ApiResultException(status.value(), message)
}

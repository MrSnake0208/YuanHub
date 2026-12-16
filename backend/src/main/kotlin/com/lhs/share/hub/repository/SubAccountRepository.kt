package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.MailboxReserve
import com.lhs.share.hub.repository.entity.OperatorOrganization
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.hasShareAuthorization
import java.security.MessageDigest
import java.util.HexFormat
import org.springframework.transaction.annotation.Transactional
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.data.mongodb.repository.MongoRepository
import java.time.Instant

internal fun shareCodeDigest(code: String): String =
    HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(code.toByteArray()))

/**
 * 统一子账号仓储(HubBackend.sub_accounts)
 *
 * 由 HubMongoConfig 路由到 hubMongoTemplate。铁律:本接口必须位于
 * com.lhs.share.hub.repository 顶层包,否则不被扫描而落入主库(MaaBackend)。
 */
interface SubAccountRepository : MongoRepository<SubAccount, String>, SubAccountRepositoryCustom {
    fun countByUserId(userId: String): Long

    fun findByUserIdAndAccountId(userId: String, accountId: String): SubAccount?

    fun findByShareToken(shareToken: String): SubAccount?

    fun findAllByUserIdOrderByCreatedAtAsc(userId: String): List<SubAccount>

    fun findAllByUserIdAndAccountIdIn(userId: String, accountIds: Collection<String>): List<SubAccount>
}

interface SubAccountRepositoryCustom {
    fun replaceMailboxReserve(userId: String, accountId: String, expected: Long, reserve: MailboxReserve): SubAccount?
    fun fenceRecruitmentWrite(userId: String, accountId: String, expectedGame: String): Boolean
    fun updateDetails(userId: String, accountId: String, name: String, game: String, now: Instant)
    fun updateOperatorPanelAutoFill(userId: String, accountId: String, enabled: Boolean)
    fun updateDailyZhuyuPreference(userId: String, accountId: String, game: String, expected: String?, value: String): SubAccount?
    fun switchDailyZhuyuPreference(userId: String, accountId: String, preferences: Map<String, String>, current: String?)
    fun compareAndSetShare(expected: SubAccount, next: SubAccount, now: Instant): SubAccount?
    fun isRetiredShare(codeDigest: String): Boolean
    fun changeGame(expected: SubAccount, name: String, game: String, now: Instant): Boolean
}

open class SubAccountRepositoryImpl(@param:Qualifier("hubMongoTemplate") private val template: MongoTemplate) : SubAccountRepositoryCustom {
    override fun switchDailyZhuyuPreference(userId: String, accountId: String, preferences: Map<String, String>, current: String?) {
        template.updateFirst(
            owner(userId, accountId),
            Update().set("dailyZhuyuPreferencesByGame", preferences).set("dailyZhuyuPreference", current),
            SubAccount::class.java,
        )
    }

    override fun updateDailyZhuyuPreference(
        userId: String,
        accountId: String,
        game: String,
        expected: String?,
        value: String,
    ): SubAccount? = template.findAndModify(
        owner(userId, accountId).addCriteria(Criteria.where("dailyZhuyuPreference").`is`(expected)).addCriteria(
            if (game == "代号鸢") {
                Criteria().orOperator(Criteria.where("game").`is`(game), Criteria.where("game").`is`(null))
            } else {
                Criteria.where("game").`is`(game)
            },
        ),
        Update().set("dailyZhuyuPreference", value),
        FindAndModifyOptions.options().returnNew(true),
        SubAccount::class.java,
    )
    override fun replaceMailboxReserve(userId: String, accountId: String, expected: Long, reserve: MailboxReserve): SubAccount? {
        val version = if (expected == 0L) {
            Criteria().orOperator(Criteria.where("mailboxReserve").`is`(null), Criteria.where("mailboxReserve.version").`is`(0L))
        } else {
            Criteria.where("mailboxReserve.version").`is`(expected)
        }
        return template.findAndModify(
            owner(userId, accountId).addCriteria(version),
            Update().set("mailboxReserve", reserve),
            FindAndModifyOptions.options().returnNew(true),
            SubAccount::class.java,
        )
    }

    override fun updateOperatorPanelAutoFill(userId: String, accountId: String, enabled: Boolean) {
        template.updateFirst(owner(userId, accountId), Update().set("operatorPanelAutoFill", enabled), SubAccount::class.java)
    }

    override fun fenceRecruitmentWrite(userId: String, accountId: String, expectedGame: String): Boolean = template.updateFirst(
        owner(userId, accountId).addCriteria(
            if (expectedGame ==
                "代号鸢"
            ) {
                Criteria().orOperator(Criteria.where("game").`is`(expectedGame), Criteria.where("game").`is`(null))
            } else {
                Criteria.where("game").`is`(expectedGame)
            },
        ),
        Update().inc("recruitmentFence", 1),
        SubAccount::class.java,
    ).matchedCount == 1L

    override fun updateDetails(userId: String, accountId: String, name: String, game: String, now: Instant) {
        // Renaming or changing preferences must never write back a stale game or share snapshot.
        template.updateFirst(
            owner(userId, accountId).addCriteria(gameMatches(game)),
            Update().set("name", name).set("updatedAt", now),
            SubAccount::class.java,
        )
    }

    private fun gameMatches(game: String) = if (game == "代号鸢") {
        Criteria.where("game").`in`(game, null)
    } else {
        Criteria.where("game").`is`(game)
    }

    private fun shareQuery(old: SubAccount): Query {
        require(old.shareRevision in 0 until Long.MAX_VALUE)
        val revision = Criteria.where("shareRevision")
        val query = owner(old.userId, old.accountId)
            .addCriteria(gameMatches(old.game))
            .addCriteria(Criteria.where("shareToken").`is`(old.shareToken))
            .addCriteria(Criteria.where("shareScopes").`is`(old.shareScopes))
            .addCriteria(Criteria.where("shareGame").`is`(old.shareGame))
            .addCriteria(Criteria.where("shareContent").`is`(old.shareContent))
            .addCriteria(if (old.shareRevision == 0L) revision.`in`(0L, null) else revision.`is`(old.shareRevision))
        val grants = Criteria.where("shareViewGrants")
        query.addCriteria(if (old.shareViewGrants.isEmpty()) grants.`in`(old.shareViewGrants, null) else grants.`is`(old.shareViewGrants))
        old.id?.let { query.addCriteria(Criteria.where("_id").`is`(it)) }
        return query
    }

    override fun changeGame(expected: SubAccount, name: String, game: String, now: Instant): Boolean {
        require(!expected.hasShareAuthorization() && expected.game != game)
        val query = shareQuery(expected).addCriteria(Criteria.where("name").`is`(expected.name))
        return template.updateFirst(
            query,
            Update().set("name", name).set("game", game).set("updatedAt", now)
                .set("gameChangedAt", now).set("shareRevision", expected.shareRevision + 1),
            SubAccount::class.java,
        ).matchedCount == 1L
    }

    override fun isRetiredShare(codeDigest: String): Boolean =
        template.exists(Query.query(Criteria.where("_id").`is`(codeDigest)), "retired_share_codes")

    @Transactional("hubTransactionManager")
    override fun compareAndSetShare(expected: SubAccount, next: SubAccount, now: Instant): SubAccount? {
        require(expected.accountId == next.accountId && expected.userId == next.userId && expected.game == next.game)
        require(next.shareRevision == expected.shareRevision + 1)
        next.shareContent?.let { approval ->
            // 将预览版本的最后一次校验放在写授权的同一事务快照中。
            val organization = owner(expected.userId, expected.accountId)
                .addCriteria(Criteria.where("revision").`is`(approval.organizationRevision))
            if (!template.exists(organization, OperatorOrganization::class.java)) return null
        }
        val update = Update().set("updatedAt", now).set("shareRevision", next.shareRevision)
            .set("shareScopes", next.shareScopes.orEmpty())
        if (next.shareToken == null) {
            update.unset("shareToken").unset("shareGame").unset("shareViewGrants").unset("shareContent")
        } else {
            if (isRetiredShare(shareCodeDigest(next.shareToken))) return null
            update.set("shareToken", next.shareToken).set("shareGame", next.shareGame)
                .set("shareViewGrants", next.shareViewGrants)
            if (next.shareContent == null) update.unset("shareContent") else update.set("shareContent", next.shareContent)
        }
        val saved = template.findAndModify(
            shareQuery(expected), update, FindAndModifyOptions.options().returnNew(true), SubAccount::class.java,
        ) ?: return null
        if (!expected.shareToken.isNullOrBlank() && expected.shareToken != saved.shareToken) {
            val digest = shareCodeDigest(expected.shareToken)
            template.upsert(Query.query(Criteria.where("_id").`is`(digest)), Update().setOnInsert("retiredAt", now), "retired_share_codes")
        }
        return saved
    }

    private fun owner(userId: String, accountId: String) =
        Query.query(Criteria.where("userId").`is`(userId).and("accountId").`is`(accountId))
}

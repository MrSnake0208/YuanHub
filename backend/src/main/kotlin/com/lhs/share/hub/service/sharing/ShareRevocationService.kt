package com.lhs.share.hub.service.sharing

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.shareCodeDigest
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.service.jwt.JwtAuthToken
import com.lhs.share.service.jwt.LoginSessions
import com.mongodb.client.model.IndexOptions
import com.mongodb.client.model.Indexes
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.security.crypto.password.PasswordEncoder
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.security.SecureRandom
import java.time.Instant
import java.util.Base64
import java.util.concurrent.TimeUnit

data class RevocationChoice(val name: String, val game: String, val selection: String)
data class RevocationPrompt(val name: String, val game: String, val confirmation: String, val request: String, val validSeconds: Long)
data class RevocationResult(val status: String)

private const val COLLECTION = "share_revocations"

internal data class RevocationTarget(val hash: String, val entity: String, val identity: String)

@Document(COLLECTION)
internal data class Revocation(
    @Id val id: String,
    val binding: String,
    val choices: List<RevocationTarget>,
    val verifiedUntil: Instant,
    val expires: Instant,
    val selected: RevocationTarget? = null,
    val version: String? = null,
    val confirmation: String? = null,
    val request: String? = null,
    val deadline: Instant? = null,
    val status: String = "verified",
    val completedAt: Instant? = null,
)

@Service
class ShareRevocationService(
    private val accounts: SubAccountRepository,
    private val sessions: LoginSessions,
    private val passwords: PasswordEncoder,
    private val versions: ShareVersions,
    private val states: ShareStateStore,
    private val properties: ShareProperties,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
) {
    private val random = SecureRandom()
    private fun reference() = Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(random::nextBytes))
    private fun absent(): Nothing = throw OperatorApiException(HttpStatus.NOT_FOUND, "revocation_not_found", "请重新验证身份")
    private fun unauthorized(): Nothing = throw OperatorApiException(HttpStatus.UNAUTHORIZED, "login_required", "请重新登录并验证身份")
    private fun hash(vararg fields: Any?) = shareCodeDigest(fields.joinToString("") { "${it.toString().length}:$it" })

    private val indexes by lazy {
        val collection = mongo.getCollection(COLLECTION)
        collection.createIndex(Indexes.ascending("expires"), IndexOptions().expireAfter(0L, TimeUnit.SECONDS))
        collection.createIndex(Indexes.ascending("binding"))
    }

    private fun binding(token: JwtAuthToken, password: String? = null): String {
        val user = sessions.freshUser(token) ?: unauthorized()
        if (password != null && !passwords.matches(password, user.password)) {
            throw OperatorApiException(HttpStatus.FORBIDDEN, "verification_failed", "身份验证未通过")
        }
        return hash(properties.info.publicBaseUrl, properties.info.domain, token.subject, token.jwtId,
            token.refreshIssuedAt, token.issuedAt, user.pwdUpdateTime, user.password)
    }

    private fun profiles(token: JwtAuthToken): List<SubAccount> {
        val rows = accounts.findAllByUserIdOrderByCreatedAtAsc(token.subject)
        if (rows.any { it.id.isNullOrBlank() || it.userId != token.subject || it.name.isBlank() || it.game.isBlank() } ||
            rows.distinctBy { it.game.trim() to it.name.trim() }.size != rows.size ||
            rows.distinctBy { it.accountId }.size != rows.size
        ) throw OperatorApiException(HttpStatus.CONFLICT, "ambiguous_profile", "暂时无法确认档案，请刷新后再试")
        return rows
    }

    private fun identity(row: SubAccount) = hash(row.id, row.accountId, row.createdAt, row.game, row.name)

    private fun owned(token: JwtAuthToken, target: RevocationTarget, expected: String? = null): SubAccount {
        val row = profiles(token).singleOrNull { it.id == target.entity } ?: absent()
        if (expected != null) versions.check(expected, version(row))
        if (identity(row) != target.identity) shareConflict()
        return row
    }

    private fun version(row: SubAccount): String {
        if (row.shareRevision !in 0 until Long.MAX_VALUE) shareConflict()
        return versions.issue(row, states.snapshot(), "emergency", row.name, row.createdAt.toString())
    }

    fun verify(token: JwtAuthToken, password: String): List<RevocationChoice> {
        val owner = binding(token, password)
        val rows = profiles(token)
        val choices = rows.map { RevocationChoice(it.name, it.game, reference()) }
        if (rows.isEmpty()) return choices
        val targets = rows.zip(choices) { row, choice ->
            RevocationTarget(hash(choice.selection), requireNotNull(row.id), identity(row))
        }
        indexes
        if (owner != binding(token)) unauthorized()
        val now = Instant.now()
        mongo.insert(Revocation(reference(), owner, targets, minOf(token.expiresAt, now.plusSeconds(300)),
            minOf(token.expiresAt, now.plusSeconds(86400))))
        return choices
    }

    fun prepare(token: JwtAuthToken, selection: String): RevocationPrompt {
        val owner = binding(token)
        val digest = hash(selection)
        val query = Query.query(Criteria.where("binding").`is`(owner).and("choices.hash").`is`(digest)
            .and("verifiedUntil").gt(Instant.now()).and("status").`in`("verified", "ready"))
        val flow = mongo.findOne(query, Revocation::class.java) ?: absent()
        val target = flow.choices.singleOrNull { it.hash == digest } ?: absent()
        val row = owned(token, target)
        val confirmation = reference()
        val request = reference()
        if (owner != binding(token)) unauthorized()
        val now = Instant.now()
        val deadline = minOf(flow.verifiedUntil, now.plusSeconds(120))
        val valid = deadline.epochSecond - now.epochSecond - 1
        if (valid <= 0) absent()
        // 重新选择替换同一次重验下的旧凭证。已受理的操作不可被覆盖。
        val update = Update().set("selected", target).set("confirmation", hash(confirmation))
            .set("request", hash(request)).set("version", version(row)).set("deadline", deadline).set("status", "ready")
        if (mongo.updateFirst(query, update, Revocation::class.java).matchedCount != 1L) absent()
        return RevocationPrompt(row.name, row.game, confirmation, request, valid)
    }

    fun confirm(token: JwtAuthToken, confirmation: String): RevocationResult {
        val owner = binding(token)
        fun credential() = Criteria.where("binding").`is`(owner).and("confirmation").`is`(hash(confirmation))
            .and("deadline").gt(Instant.now())
        val query = Query.query(credential().and("status").`is`("ready"))
        // 先公布受理状态，防止查询回执把在途事务误判成未提交。只有事务提交才核销。
        val flow = mongo.findAndModify(query, Update().set("status", "processing"),
            FindAndModifyOptions.options().returnNew(true), Revocation::class.java)
        if (flow == null) {
            val prior = mongo.findOne(Query.query(credential()), Revocation::class.java) ?: absent()
            // 重复请求只核对原操作，不能按当前授权重新执行。
            val result = resultForOwner(token, prior)
            if (result.status == "completed") return result
            throw OperatorApiException(HttpStatus.SERVICE_UNAVAILABLE, "receipt_required", "请核对本次结果")
        }
        transaction.executeWithoutResult {
            val row = owned(token, flow.selected ?: absent(), flow.version ?: absent())
            if (owner != binding(token)) unauthorized()
            val now = Instant.now()
            if (flow.deadline?.isAfter(now) != true) absent()
            val next = row.copy(shareToken = null, shareScopes = emptyList(), shareRevision = row.shareRevision + 1,
                shareViewGrants = emptyMap(), shareGame = null, shareContent = null)
            accounts.compareAndSetShare(row, next, now) ?: shareConflict()
            if (owner != binding(token)) unauthorized()
            val claim = Query.query(Criteria.where("_id").`is`(flow.id).and("status").`is`("processing")
                .and("confirmation").`is`(hash(confirmation)).and("deadline").gt(Instant.now()))
            val done = Update().set("status", "completed").set("completedAt", Instant.now()).set("choices", emptyList<RevocationTarget>())
                .unset("version")
            if (mongo.updateFirst(claim, done, Revocation::class.java).matchedCount != 1L) shareConflict()
        }
        return RevocationResult("completed")
    }

    fun receipt(token: JwtAuthToken, request: String): RevocationResult {
        val query = Query.query(Criteria.where("binding").`is`(binding(token)).and("request").`is`(hash(request))
            .and("expires").gt(Instant.now()))
        return resultForOwner(token, mongo.findOne(query, Revocation::class.java) ?: absent())
    }

    private fun resultForOwner(token: JwtAuthToken, flow: Revocation): RevocationResult {
        val target = flow.selected ?: absent()
        if (accounts.findAllByUserIdOrderByCreatedAtAsc(token.subject).none { it.id == target.entity && it.userId == token.subject }) absent()
        return RevocationResult(when {
            flow.status == "completed" && flow.completedAt != null -> "completed"
            flow.deadline?.isAfter(Instant.now()) != true || flow.confirmation == null || flow.version == null -> "unknown"
            flow.status == "processing" -> "processing"
            flow.status == "ready" -> "not_submitted"
            else -> "unknown"
        })
    }
}

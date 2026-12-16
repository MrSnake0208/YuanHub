package com.lhs.share.service.jwt

import com.lhs.share.config.LocalReadCache
import com.lhs.share.controller.response.user.MaaUserInfo
import com.lhs.share.repository.UserRepository
import com.mongodb.client.model.Filters.and
import com.mongodb.client.model.Filters.eq
import com.mongodb.client.model.IndexOptions
import com.mongodb.client.model.Indexes
import com.mongodb.client.model.UpdateOptions
import com.mongodb.client.model.Updates.combine
import com.mongodb.client.model.Updates.max
import com.mongodb.client.model.Updates.set
import com.mongodb.client.model.Updates.setOnInsert
import io.github.oshai.kotlinlogging.KotlinLogging
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.beans.factory.annotation.Value
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.stereotype.Service
import java.time.Instant
import java.util.Date
import java.util.UUID
import java.util.concurrent.TimeUnit

@Service
class LoginSessions(
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
    private val users: UserRepository,
    private val jwt: JwtService,
    @param:Value("\${share.perf.auth-cache-ttl-seconds:30}") ttlSeconds: Long = 0,
) {
    private data class Account(val info: MaaUserInfo, val passwordChangedAt: Instant)

    private val accounts = LocalReadCache<String, Account>(ttlSeconds, 10_000)
    private val activeSessions = LocalReadCache<String, Document>(ttlSeconds, 20_000)

    fun invalidateUser(userId: String) = accounts.invalidate(userId)

    private val log = KotlinLogging.logger { }
    private val sessions by lazy {
        mongo.getCollection("login_session").also {
            it.createIndex(Indexes.ascending("expires"), IndexOptions().expireAfter(0L, TimeUnit.SECONDS))
        }
    }

    fun start(userId: String, startedAt: Instant): JwtRefreshToken {
        val token = jwt.issueRefreshToken(userId, UUID.randomUUID().toString())
        sessions.insertOne(
            Document("_id", token.jwtId).append("user", userId).append("start", startedAt.toEpochMilli())
                .append("current", token.issuedAt.toEpochMilli()).append("expires", Date.from(token.expiresAt)),
        )
        activeSessions.invalidate(requireNotNull(token.jwtId))
        return token
    }

    private fun sessionId(token: JwtRefreshToken) = token.jwtId ?: "legacy-refresh:${token.subject}:${token.issuedAt.toEpochMilli()}"

    fun refresh(old: JwtRefreshToken, passwordChangedAt: Instant, at: Instant = Instant.now()): JwtRefreshToken {
        val id = old.jwtId ?: throw JwtInvalidException()
        val issued = old.issuedAt.toEpochMilli()
        val now = at.toEpochMilli()
        val next = jwt.issueRefreshToken(old.subject, id, Instant.ofEpochMilli(now))
        val owner = and(eq("_id", id), eq("user", old.subject))
        if (now - issued >= RETRY_WINDOW_MS) {
            sessions.updateOne(
                and(owner, eq("current", issued), eq("revoked", null)),
                combine(
                    set("previous", issued),
                    set("current", now),
                    set("acknowledged", false),
                    set("expires", Date.from(next.expiresAt)),
                ),
            )
        } else {
            sessions.updateOne(and(owner, eq("current", issued)), set("acknowledged", true))
        }
        activeSessions.invalidate(id)
        val session = sessions.find(owner).first() ?: throw JwtInvalidException()
        if (session.getBoolean("revoked", false) || Instant.ofEpochMilli(session.getLong("start")).isBefore(passwordChangedAt)) {
            throw JwtInvalidException()
        }
        val current = session.getLong("current")
        // A lost rotation response can be retried until the successor is used or the signed old token expires.
        val retired = session.getBoolean("acknowledged", false) && now - current >= RETRY_WINDOW_MS
        if (issued != current && (session["previous"] != issued || retired)) {
            log.warn { "Rejected stale refresh token" }
            throw JwtInvalidException()
        }
        return jwt.issueRefreshToken(old.subject, id, Instant.ofEpochMilli(current))
    }

    private fun activeSession(id: String, userId: String): Document {
        val session = activeSessions.get(id) {
            sessions.find(and(eq("_id", id), eq("user", userId), eq("revoked", null))).first() ?: throw JwtInvalidException()
        }
        if (session.getString("user") != userId) throw JwtInvalidException()
        return session
    }

    fun requireAccess(token: JwtAuthToken): MaaUserInfo {
        val id = token.jwtId ?: throw JwtInvalidException()
        val account = accounts.get(token.subject) {
            val user = users.findByUserId(token.subject) ?: throw JwtInvalidException()
            Account(MaaUserInfo(user), user.pwdUpdateTime)
        }
        var session = activeSession(id, token.subject)
        // Another instance may already have rotated this credential since our cached read.
        if ((token.refreshIssuedAt ?: Long.MIN_VALUE) > session.getLong("current")) {
            activeSessions.invalidate(id)
            session = activeSession(id, token.subject)
        }
        val current = session.getLong("current")
        if (session["previous"] != null && !session.getBoolean("acknowledged", false) && token.refreshIssuedAt == current) {
            val result = sessions.updateOne(
                and(eq("_id", id), eq("user", token.subject), eq("revoked", null), eq("current", current)),
                set("acknowledged", true),
            )
            if (result.matchedCount == 1L) {
                activeSessions.replaceIfCurrent(id, session, Document(session).append("acknowledged", true))
            } else {
                activeSessions.invalidate(id)
                activeSession(id, token.subject)
            }
        }
        val start = Instant.ofEpochMilli(session.getLong("start"))
        if (!account.info.activated || start.isBefore(account.passwordChangedAt)) throw JwtInvalidException()
        return account.info
    }

    /** 分享投影和本人高风险操作重新查证会话。不能用旧缓存、已轮换或已撤销的凭据增强结果。 */
    fun freshUser(token: JwtAuthToken): com.lhs.share.repository.entity.MaaUser? {
        val id = token.jwtId ?: return null
        val now = Instant.now()
        if (now < token.notBefore || !now.isBefore(token.expiresAt)) return null
        val session = sessions.find(and(eq("_id", id), eq("user", token.subject), eq("revoked", null))).first() ?: return null
        if (session.getLong("current") != token.refreshIssuedAt || !session.getDate("expires").toInstant().isAfter(now)) return null
        val user = users.findByUserId(token.subject) ?: return null
        return user.takeIf { it.status > 0 && it.userId == token.subject && !Instant.ofEpochMilli(session.getLong("start")).isBefore(it.pwdUpdateTime) }
    }

    fun logout(refresh: JwtRefreshToken, access: JwtAuthToken?) {
        // Keep a tombstone until the legacy credential expires so lazy adoption cannot resurrect it.
        sessions.updateOne(
            eq("_id", sessionId(refresh)),
            combine(set("revoked", true), setOnInsert("user", refresh.subject), max("expires", Date.from(refresh.expiresAt))),
            UpdateOptions().upsert(true),
        )
        activeSessions.invalidate(sessionId(refresh))
        if (access != null && access.jwtId == null && access.subject == refresh.subject) {
            val legacyId = legacyAccessId(access)
            sessions.updateOne(eq("_id", legacyId), set("expires", Date.from(access.expiresAt)), UpdateOptions().upsert(true))
            activeSessions.invalidate(legacyId)
        }
    }

    private fun legacyAccessId(token: JwtAuthToken) = "legacy-access:${token.subject}:${token.issuedAt.toEpochMilli()}"

    private companion object {
        const val RETRY_WINDOW_MS = 300_000L
    }
}

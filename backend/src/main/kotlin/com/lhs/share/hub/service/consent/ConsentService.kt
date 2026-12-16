package com.lhs.share.hub.service.consent

import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.annotation.JsonDeserialize
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.jwt.JwtAuthToken
import com.lhs.share.service.jwt.LoginSessions
import com.mongodb.client.model.Indexes
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DataAccessException
import org.springframework.dao.DuplicateKeyException
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.security.MessageDigest
import java.security.SecureRandom
import java.time.Instant
import java.util.Base64
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

internal val actionKey = Regex("[a-zA-Z0-9_-]{16,80}")

data class NoticeProof(val terms: String, val privacy: String, val challenge: String)
data class NoticeReceipt(val terms: String, val privacy: String, val receipt: String)
data class ChoiceCommand(
    val action: String,
    val requestId: String,
    val notice: NoticeReceipt? = null,
    @field:JsonDeserialize(using = StrictChoice::class) val adult: Boolean? = null,
    @field:JsonDeserialize(using = StrictChoice::class) val acceptTerms: Boolean? = null,
)

data class ChoiceStatus(
    val enabled: Boolean,
    val restricted: Boolean,
    val adult: Boolean = false,
    val accepted: Boolean = false,
    val acceptedVersion: String? = null,
    val noticeVersion: String? = null,
    val upcomingAccepted: Boolean = false,
    val review: List<String> = emptyList(),
    val revision: Long = 0,
    val version: String? = null,
    val changedAt: Instant? = null,
    val continuing: Boolean = false,
    val needsAge: Boolean = false,
)

@Document("yuanhub_choices")
internal data class AccountChoice(
    @Id val id: String,
    val revision: Long = 0,
    val adult: Boolean = false,
    val generation: Long? = null,
    val accepted: String? = null,
    val notified: String? = null,
    val purposes: Map<String, Long> = emptyMap(),
    val upcoming: String? = null,
    val upcomingGeneration: Long? = null,
    val paused: Boolean = false,
    val changedAt: Instant? = null,
    val existingAccount: Boolean = false,
    val ageCorrected: Boolean = false,
)

@Document("yuanhub_choice_events")
internal data class ChoiceEvent(
    @Id val id: String,
    val owner: String,
    val revision: Long,
    val action: String,
    val at: Instant,
    val terms: String?,
    val privacy: String?,
    val termsDigest: String?,
    val privacyDigest: String?,
    val declaredAdult: Boolean?,
    val requestDigest: String,
)

@Service
class ConsentService(
    internal val catalog: DocumentCatalog,
    @param:Qualifier("mongoTemplate") internal val mongo: MongoTemplate,
    private val sessions: LoginSessions,
    properties: ShareProperties,
) {
    // Account creation and its evidence use one Mongo transaction on the existing identity database.
    internal val transaction by lazy {
        // Build before the first write, outside the transaction. Legacy reads must stay read-only.
        mongo.getCollection(mongo.getCollectionName(ChoiceEvent::class.java)).createIndex(Indexes.ascending("owner"))
        TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    }
    private val json = ObjectMapper()
    private val secret = properties.jwt.secret.let {
        require(!catalog.enabled || it.isNotBlank()) { "启用文档确认需要有效的本站签名配置" }
        SecretKeySpec(if (it.isBlank()) SecureRandom().generateSeed(32) else it.toByteArray(), "HmacSHA256")
    }
    internal fun sign(vararg fields: Any?): String {
        val hmac = Mac.getInstance(secret.algorithm)
        hmac.init(secret)
        return Base64.getUrlEncoder().withoutPadding().encodeToString(
            hmac.doFinal(json.writeValueAsBytes(listOf("yuanhub-choice-v1", catalog.site, fields))),
        )
    }

    internal fun owner(user: String) = catalog.site + ":" + user
    private fun record(user: String): AccountChoice = try {
        val id = owner(user)
        val active = Query.query(Criteria.where("_id").`is`(user).and("status").gt(0))
        if (!mongo.exists(active, MaaUser::class.java)) unavailable()
        mongo.findById(id, AccountChoice::class.java) ?: run {
            // Registration always writes the account and its evidence together. A missing summary
            // with an existing choice event is a storage fault, never permission to undo a withdrawal.
            if (mongo.exists(Query.query(Criteria.where("owner").`is`(id)), ChoiceEvent::class.java)) unavailable()
            AccountChoice(id, existingAccount = true)
        }
    } catch (_: DataAccessException) {
        unavailable()
    }

    private fun checkSession(token: JwtAuthToken): String {
        if (sessions.freshUser(token) == null) throw ConsentException(HttpStatus.UNAUTHORIZED, "login_required", "请重新登录。")
        return sign("actor", token.subject, token.jwtId, token.refreshIssuedAt)
    }

    private fun version(value: AccountChoice, index: DocumentIndex): String =
        "\"" + sign("state", value.id, value.revision, index.terms.generation, index.privacy.purposes.toSortedMap(), index.upcoming?.id) + "\""

    private fun status(value: AccountChoice, index: DocumentIndex): ChoiceStatus {
        val preaccepted = value.upcoming != null && value.upcomingGeneration == index.terms.generation &&
            index.history.any { it.kind == "S" && it.id == value.upcoming && it.withdrawnAt == null && it.effectiveAt <= index.terms.effectiveAt }
        val accepted = value.generation == index.terms.generation || preaccepted
        // Continuing an existing account is not an acceptance or an age declaration.
        val originalTerms = index.history.last { it.kind == "S" && it.withdrawnAt == null }
        val originalNotice = index.history.last { it.kind == "P" && it.withdrawnAt == null }
        val continuing = value.existingAccount && !value.paused && value.generation == null && !preaccepted &&
            originalTerms.generation == index.terms.generation
        val needsAge = !value.adult && (!value.existingAccount || value.ageCorrected)
        val restricted = value.paused || (index.enforcementActive && ((!accepted && !continuing) || needsAge))
        val scopes = if (value.existingAccount && value.notified == null) originalNotice.purposes else value.purposes
        val review = index.privacy.purposes.filter { (key, required) -> scopes[key] != required }.keys.sorted()
        return ChoiceStatus(
            true, restricted, value.adult, accepted, if (preaccepted) value.upcoming else value.accepted, value.notified,
            index.upcoming?.id != null && index.upcoming.id == value.upcoming,
            review, value.revision, version(value, index), value.changedAt, continuing, needsAge,
        )
    }

    fun status(user: String): ChoiceStatus {
        if (!catalog.enabled) return ChoiceStatus(false, false)
        return status(record(user), catalog.index())
    }

    fun choices(token: JwtAuthToken): ChoiceStatus {
        checkSession(token)
        return status(token.subject)
    }

    fun requireAccount(userId: String, purpose: String? = null) {
        val state = status(userId)
        if (state.restricted) throw ConsentException(HttpStatus.CONFLICT, "account_confirmation_required", "请先核对账号使用条件。")
        if (purpose != null && purpose in state.review) {
            throw ConsentException(HttpStatus.CONFLICT, "purpose_review_required", "请先查看这项用途的最新说明。")
        }
    }

    fun requireTools(userId: String) = requireAccount(userId, "tools")

    fun mayShare(userId: String): Boolean = status(userId).let { !it.restricted && "sharing" !in it.review }

    internal fun notice(actor: String, upcoming: Boolean): NoticeProof {
        val index = catalog.index()
        val terms = if (upcoming) index.upcoming ?: changed() else index.terms
        return NoticeProof(terms.id, index.privacy.id, proof("notice", actor, terms, index.privacy))
    }

    private fun proof(stage: String, actor: String, terms: DocumentVersion, privacy: DocumentVersion, at: Long = Instant.now().epochSecond): String =
        "$at." + sign(stage, actor, terms.id, terms.sha256, terms.summary, privacy.id, privacy.sha256, privacy.summary, at)

    internal fun validateProof(stage: String, actor: String, termsId: String, privacyId: String, value: String): Pair<DocumentVersion, DocumentVersion> {
        val index = catalog.index()
        val terms = index.history.firstOrNull { it.kind == "S" && it.id == termsId && it.withdrawnAt == null } ?: changed()
        val privacy = index.history.firstOrNull { it.kind == "P" && it.id == privacyId && it.withdrawnAt == null } ?: changed()
        if (terms.id != index.upcoming?.id && (terms.generation != index.terms.generation || terms.effectiveAt > index.terms.effectiveAt)) changed()
        if (privacy.purposes != index.privacy.purposes || privacy.effectiveAt > index.privacy.effectiveAt) changed()
        val at = value.substringBefore('.').toLongOrNull() ?: missing()
        val now = Instant.now().epochSecond
        if (at !in (now - 900)..now ||
            !MessageDigest.isEqual(value.toByteArray(), proof(stage, actor, terms, privacy, at).toByteArray())
        ) missing()
        return terms to privacy
    }

    internal fun display(actor: String, input: NoticeProof): NoticeReceipt {
        val (terms, privacy) = validateProof("notice", actor, input.terms, input.privacy, input.challenge)
        return NoticeReceipt(terms.id, privacy.id, proof("display", actor, terms, privacy))
    }

    fun start(token: JwtAuthToken, upcoming: Boolean): NoticeProof {
        val actor = checkSession(token)
        if (upcoming && !status(token.subject).let { !it.restricted && (it.accepted || it.continuing) && !it.needsAge }) conflict()
        return notice(actor, upcoming)
    }

    fun display(token: JwtAuthToken, input: NoticeProof) = display(checkSession(token), input)

    internal fun recordRegistration(user: String, terms: DocumentVersion, privacy: DocumentVersion, requestId: String) {
        val index = catalog.index()
        if (terms.generation != index.terms.generation || terms.effectiveAt > index.terms.effectiveAt || privacy.purposes != index.privacy.purposes) changed()
        val now = Instant.now()
        val choice = AccountChoice(owner(user), 1, true, terms.generation, terms.id, privacy.id, privacy.purposes, changedAt = now)
        mongo.insert(choice)
        mongo.insert(ChoiceEvent(sign("register", user, requestId), choice.id, 1, "register", now, terms.id, privacy.id,
            terms.sha256, privacy.sha256, true, sign("register-evidence", requestId)))
    }

    fun decide(token: JwtAuthToken, expected: String?, command: ChoiceCommand): ChoiceStatus {
        val actor = checkSession(token)
        if (!actionKey.matches(command.requestId) || expected == null) missing()
        if (command.action in setOf("withdraw", "underage", "cancel_upcoming") &&
            (command.adult != null || command.acceptTerms != null || command.notice != null)) missing()
        if (command.action == "accept_upcoming" && command.adult != null) missing()
        val user = token.subject
        val id = sign("decision", user, command.requestId)
        val request = sign("intent", actor, expected, command.action, command.adult, command.acceptTerms, command.notice)
        try {
            transaction.executeWithoutResult {
                val previous = mongo.findById(id, ChoiceEvent::class.java)
                if (previous != null) {
                    if (previous.requestDigest != request) conflict()
                    return@executeWithoutResult
                }
                val index = catalog.index()
                val old = record(user)
                if (expected != version(old, index)) conflict()
                val current = status(old, index)
                val proof = command.notice?.let { validateProof("display", actor, it.terms, it.privacy, it.receipt) }
                val now = Instant.now()
                val next = when (command.action) {
                    "notice_displayed" -> {
                        val (terms, privacy) = proof ?: missing()
                        if (command.adult != null || command.acceptTerms != null) missing()
                        if (current.restricted || current.needsAge || current.review.isEmpty() ||
                            !current.accepted && !current.continuing) conflict()
                        if (terms.effectiveAt > index.terms.effectiveAt || terms.generation != index.terms.generation) changed()
                        // A display is not an acceptance, age declaration, or change to any business grant.
                        old.copy(notified = privacy.id, purposes = privacy.purposes)
                    }
                    "confirm" -> {
                        val (terms, privacy) = proof ?: missing()
                        if (terms.effectiveAt > index.terms.effectiveAt || terms.generation != index.terms.generation) changed()
                        if (current.needsAge && command.adult != true) missing()
                        if (!current.accepted && !current.continuing && command.acceptTerms != true) missing()
                        if (command.adult == false || command.acceptTerms == false) missing()
                        old.copy(
                            adult = old.adult || command.adult == true, paused = false, ageCorrected = false,
                            generation = if (current.accepted || command.acceptTerms == true) index.terms.generation else null,
                            accepted = if (command.acceptTerms == true) terms.id else current.acceptedVersion,
                            notified = privacy.id, purposes = privacy.purposes,
                            upcoming = if (current.upcomingAccepted) old.upcoming else null,
                            upcomingGeneration = if (current.upcomingAccepted) old.upcomingGeneration else null,
                        )
                    }
                    "accept_upcoming" -> {
                        val terms = proof?.first ?: missing()
                        if ((!current.accepted && !current.continuing) || current.restricted || current.needsAge || terms.id != index.upcoming?.id ||
                            command.acceptTerms != true) conflict()
                        old.copy(upcoming = terms.id, upcomingGeneration = terms.generation)
                    }
                    "cancel_upcoming" -> {
                        if (!current.upcomingAccepted) conflict()
                        old.copy(upcoming = null, upcomingGeneration = null)
                    }
                    "withdraw", "underage" -> old.copy(
                        adult = old.adult && command.action != "underage", ageCorrected = old.ageCorrected || command.action == "underage",
                        generation = null, accepted = null,
                        paused = true, upcoming = null, upcomingGeneration = null,
                    )
                    else -> missing()
                }.copy(revision = old.revision + 1, changedAt = now)
                if (old.revision == 0L) mongo.insert(next) else {
                    val condition = Query.query(Criteria.where("_id").`is`(old.id).and("revision").`is`(old.revision))
                    if (mongo.findAndReplace(condition, next) == null) conflict()
                }
                val shownTerms = proof?.first?.takeUnless { command.action == "notice_displayed" }
                mongo.insert(ChoiceEvent(id, old.id, next.revision, command.action, now, shownTerms?.id, proof?.second?.id,
                    shownTerms?.sha256, proof?.second?.sha256, command.adult, request))
                if (catalog.index() != index) changed()
                checkSession(token)
            }
        } catch (_: DuplicateKeyException) {
            conflict()
        } catch (e: RuntimeException) {
            if (com.lhs.share.hub.service.recruitment.RecruitmentService.isWriteConflict(e)) conflict()
            throw e
        }
        return status(user)
    }
}

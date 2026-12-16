package com.lhs.share.hub.service.consent

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.core.JsonToken
import com.fasterxml.jackson.databind.DeserializationContext
import com.fasterxml.jackson.databind.JsonDeserializer
import com.fasterxml.jackson.databind.annotation.JsonDeserialize
import com.lhs.share.controller.request.user.RegisterDTO
import com.lhs.share.controller.response.user.MaaUserInfo
import com.lhs.share.service.AuthAttempts
import com.lhs.share.service.EmailCodePurpose
import com.lhs.share.service.UserService
import com.mongodb.client.model.IndexOptions
import com.mongodb.client.model.Indexes
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.mapping.Document
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.security.SecureRandom
import java.time.Instant
import java.util.Base64
import java.util.concurrent.TimeUnit

class StrictChoice : JsonDeserializer<Boolean>() {
    override fun deserialize(parser: JsonParser, context: DeserializationContext): Boolean = when (parser.currentToken) {
        JsonToken.VALUE_TRUE -> true
        JsonToken.VALUE_FALSE -> false
        else -> context.reportInputMismatch(Boolean::class.java, "明确选择须为布尔值")
    }
}

data class RegistrationCommand(
    val flow: String,
    val generation: Long,
    val notice: NoticeReceipt,
    @field:JsonDeserialize(using = StrictChoice::class) val adult: Boolean,
    @field:JsonDeserialize(using = StrictChoice::class) val acceptTerms: Boolean? = null,
    val requestId: String,
)
data class RegistrationStart(val flow: String, val lookup: String, val notice: NoticeProof, val expiresAt: Instant)
data class RegistrationDisplay(val flow: String, val notice: NoticeProof)
data class RegistrationLookup(val lookup: String)
data class RegistrationCancel(val flow: String)

@Document("yuanhub_registration")
private data class Registration(
    @Id val id: String,
    val lookup: String,
    val validUntil: Instant,
    val expires: Instant,
    val generation: Long = 0,
    val emailHash: String? = null,
    val delivery: String? = null,
    val submitted: Boolean = false,
    val cancelled: Boolean = false,
)

@Service
class RegistrationService(
    private val consent: ConsentService,
    private val attempts: AuthAttempts,
    private val users: UserService,
) {
    val enabled get() = consent.catalog.enabled
    private val mongo get() = consent.mongo
    private val random = SecureRandom()
    private fun reference() = Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(32).also(random::nextBytes))
    private fun identity(flow: String) = consent.sign("flow", flow)
    private val indexes by lazy {
        val table = mongo.getCollection("yuanhub_registration")
        table.createIndex(Indexes.ascending("lookup"), IndexOptions().unique(true))
        table.createIndex(Indexes.ascending("expires"), IndexOptions().expireAfter(0L, TimeUnit.SECONDS))
    }

    fun start(): RegistrationStart {
        val flow = reference()
        val lookup = reference()
        val id = identity(flow)
        val notice = consent.notice(id, false)
        val now = Instant.now()
        val record = Registration(id, consent.sign("lookup", lookup), now.plusSeconds(900), now.plusSeconds(86400))
        indexes
        mongo.insert(record)
        return RegistrationStart(flow, lookup, notice, record.validUntil)
    }

    private fun active(id: String) = Query.query(
        Criteria.where("_id").`is`(id).and("submitted").`is`(false).and("cancelled").`is`(false)
            .and("validUntil").gt(Instant.now()),
    )

    fun display(input: RegistrationDisplay): NoticeReceipt {
        val id = identity(input.flow)
        if (!mongo.exists(active(id), Registration::class.java)) missing()
        return consent.display(id, input.notice)
    }

    private fun validate(command: RegistrationCommand): Pair<DocumentVersion, DocumentVersion> {
        if (!command.adult || !actionKey.matches(command.requestId) || command.generation !in 0..100) missing()
        val notice = command.notice
        val pair = consent.validateProof("display", identity(command.flow), notice.terms, notice.privacy, notice.receipt)
        if (pair.first.effectiveAt > consent.catalog.index().terms.effectiveAt) changed()
        return pair
    }

    fun send(email: String, command: RegistrationCommand?) {
        if (command == null) missing()
        validate(command)
        val id = identity(command.flow)
        val emailHash = consent.sign("mail", email)
        val delivery = consent.sign("send", id, command.requestId)
        val record = mongo.findOne(active(id), Registration::class.java) ?: missing()
        if (record.emailHash != null && record.emailHash != emailHash) conflict()
        if (record.delivery == delivery && record.generation == command.generation + 1) return
        if (record.generation != command.generation || record.delivery == delivery) conflict()
        if (!attempts.reserveDelivery(email, EmailCodePurpose.REGISTER)) {
            throw ConsentException(HttpStatus.TOO_MANY_REQUESTS, "delivery_limited", "请稍后再获取验证码。")
        }
        val query = active(id).addCriteria(Criteria.where("generation").`is`(record.generation))
        val change = Update().inc("generation", 1L).set("emailHash", emailHash).set("delivery", delivery)
        if (mongo.updateFirst(query, change, Registration::class.java).matchedCount != 1L) conflict()
        users.deliverCode(email, EmailCodePurpose.REGISTER, "$id:${record.generation + 1}")
    }

    fun register(input: RegisterDTO): MaaUserInfo {
        val command = input.confirmation ?: missing()
        if (command.acceptTerms != true || command.generation == 0L) missing()
        val (terms, privacy) = validate(command)
        val id = identity(command.flow)
        val emailHash = consent.sign("mail", input.email)
        val query = active(id).addCriteria(Criteria.where("generation").`is`(command.generation).and("emailHash").`is`(emailHash))
        if (!mongo.exists(query, Registration::class.java)) conflict()
        attempts.check("code", input.email)
        return consent.transaction.execute {
            if (mongo.updateFirst(query, Update().set("submitted", true).unset("emailHash").unset("delivery"),
                    Registration::class.java).matchedCount != 1L) conflict()
            val user = users.register(input, "$id:${command.generation}")
            consent.recordRegistration(user.id, terms, privacy, command.requestId)
            user
        } ?: unavailable()
    }

    fun cancel(flow: String) {
        mongo.updateFirst(active(identity(flow)), Update().set("cancelled", true).unset("emailHash").unset("delivery"), Registration::class.java)
    }

    fun result(lookup: String): Map<String, String> {
        val query = Query.query(Criteria.where("lookup").`is`(consent.sign("lookup", lookup)).and("expires").gt(Instant.now()))
        val record = mongo.findOne(query, Registration::class.java)
        val status = when {
            record == null -> "unknown"
            record.submitted -> "completed"
            record.cancelled || !record.validUntil.isAfter(Instant.now()) -> "expired"
            else -> "not_confirmed"
        }
        return mapOf("status" to status)
    }
}

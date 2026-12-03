package com.lhs.share.hub.service.redeem

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.controller.redeem.AdminRedeemCode
import com.lhs.share.hub.controller.redeem.BatchRedeemCodeResult
import com.lhs.share.hub.controller.redeem.BatchRedeemCodesRequest
import com.lhs.share.hub.controller.redeem.CreateRedeemCodeRequest
import com.lhs.share.hub.controller.redeem.PlayerRedeemCode
import com.lhs.share.hub.controller.redeem.RedeemCodeState
import com.lhs.share.hub.controller.redeem.SetRedeemCodeEnabledRequest
import com.lhs.share.hub.controller.redeem.UpdateRedeemCodeRequest
import com.lhs.share.hub.repository.RedeemCodeRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.RedeemCode
import com.lhs.share.hub.repository.entity.RedeemCodeRecord
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.calendar.ActivityCalendarService
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.recruitment.RecruitmentService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.net.URI
import java.time.Clock
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.temporal.ChronoUnit
import java.util.UUID

private val earliestCodeTime = Instant.parse("0001-01-01T00:00:00Z")
private val latestCodeTime = Instant.parse("9999-12-31T15:59:59.999Z")
private val calendarZone = ZoneId.of("Asia/Shanghai")

@Service
class RedeemCodeService(
    private val repository: RedeemCodeRepository,
    private val accounts: SubAccountService,
    private val accountRepository: SubAccountRepository,
    private val calendar: ActivityCalendarService,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
    private val clock: Clock = Clock.systemUTC(),
) {
    fun list(game: String, userId: String?, accountId: String?, eventId: String? = null): List<PlayerRedeemCode> {
        validateGame(game)
        val owner = if (userId != null && accountId != null) accounts.requireAccount(userId, accountId) else null
        if (owner != null && owner.game != game) invalid("兑换码与当前账号游戏不符")
        val now = clock.instant()
        val items = repository.available(game, now, eventId?.let(::eventKey))
        val ids = items.mapNotNull { it.eventId }.toSet()
        val events = if (ids.isEmpty()) emptyMap() else calendar.subscribedItems(game, ids).items.associateBy { it.id }
        val today = LocalDate.ofInstant(now, calendarZone)
        val redeemed = owner?.let {
            repository.redeemedIds(it.userId, it.accountId, game, items.map { item -> item.id })
        }
        return items.sortedWith(compareBy<RedeemCode> { it.expireAt ?: Instant.MAX }.thenBy { it.code }).map {
            val eventDate = it.eventId?.let { id -> events[id] }?.let { event ->
                today.coerceAtLeast(event.startDate).coerceAtMost(event.endDate ?: LocalDate.MAX)
            }
            PlayerRedeemCode(it.id, it.game, it.code, it.rewards, it.expireAt, redeemed?.contains(it.id), it.eventId, eventDate)
        }
    }

    fun setRedeemed(userId: String, accountId: String, codeId: String, redeemed: Boolean): RedeemCodeState = try {
        checkNotNull(
            transaction.execute {
                val owner = accounts.requireAccount(userId, accountId)
                if (!accountRepository.fenceRecruitmentWrite(owner.userId, owner.accountId, owner.game)) throw conflict()
                if (redeemed) {
                    val now = clock.instant()
                    val item = repository.find(codeId)?.takeIf { it.game == owner.game && status(it, now) == "available" }
                        ?: throw InventoryApiException(HttpStatus.NOT_FOUND, "redeem_code_unavailable", "该兑换码当前不可用")
                    repository.mark(RedeemCodeRecord("rcr_${UUID.randomUUID()}", owner.userId, owner.accountId, owner.game, item.id, now))
                } else {
                    repository.unmark(owner.userId, owner.accountId, owner.game, codeId)
                }
                RedeemCodeState(codeId, redeemed)
            },
        )
    } catch (e: RuntimeException) {
        if (e is DuplicateKeyException || RecruitmentService.isWriteConflict(e)) throw conflict()
        throw e
    }

    fun adminList(game: String?): List<AdminRedeemCode> {
        game?.let(::validateGame)
        val now = clock.instant()
        return repository.list(game).map { adminItem(it, now) }
    }

    fun create(actor: String, request: CreateRedeemCodeRequest): AdminRedeemCode {
        validateGame(request.game)
        val code = request.code.trim()
        codeError(code, request.rewards)?.let { invalid(it) }
        val details = details(request.sourceNote, request.sourceUrl, request.startAt, request.expireAt)
        val now = clock.instant()
        val eventId = linkedEvent(request.game, request.eventId)
        val item = newCode(actor, request.game, code, request.rewards.trim(), details, requireEnabled(request.enabled), now, eventId)
        return try {
            adminItem(repository.insert(item), now)
        } catch (_: DuplicateKeyException) {
            throw InventoryApiException(HttpStatus.CONFLICT, "duplicate_redeem_code", "该游戏已有相同兑换码")
        }
    }

    fun batch(actor: String, request: BatchRedeemCodesRequest, commit: Boolean): List<BatchRedeemCodeResult> {
        validateGame(request.game)
        if (request.items.size !in 1..200) invalid("每批须包含 1 至 200 行")
        val details = details(request.sourceNote, request.sourceUrl, request.startAt, request.expireAt)
        val enabled = requireEnabled(request.enabled)
        val eventId = linkedEvent(request.game, request.eventId)
        val codes = request.items.map { it?.code?.trim().orEmpty() }
        val existing = repository.existingCodes(request.game, codes.filter { it.length in 1..120 })
        val seen = mutableSetOf<String>()
        val now = clock.instant()
        return request.items.mapIndexed { index, line ->
            val code = codes[index]
            val rewards = line?.rewards?.trim().orEmpty()
            fun result(status: String, id: String? = null, message: String? = null) =
                BatchRedeemCodeResult(index + 1, code, rewards, status, id, message)
            val error = codeError(code, rewards)
            when {
                code in existing -> result("duplicate", message = "该游戏已有相同兑换码")
                error != null -> result("invalid", message = error)
                !seen.add(code) -> result("duplicate", message = "本批前面已有相同兑换码")
                !commit -> result("ready")
                else -> try {
                    val item = repository.insert(newCode(actor, request.game, code, rewards, details, enabled, now, eventId))
                    result("created", id = item.id)
                } catch (_: DuplicateKeyException) {
                    result("duplicate", message = "该游戏已有相同兑换码")
                }
            }
        }
    }

    fun update(actor: String, id: String, request: UpdateRedeemCodeRequest): AdminRedeemCode {
        val current = editable(id, request.expectedVersion)
        val rewards = request.rewards.trim()
        if (rewards.length > 1000) invalid("奖励说明不能超过 1000 字")
        val details = details(request.sourceNote, request.sourceUrl, request.startAt, request.expireAt)
        val link = request.eventId
        val eventId = when {
            link == null || link.isNull -> null
            link.isMissingNode -> current.eventId
            link.isTextual -> linkedEvent(current.game, link.textValue())
            else -> invalid("event_id 必须为活动 ID 或 null")
        }
        val now = clock.instant()
        return save(
            current.copy(
                rewards = rewards,
                sourceNote = details.sourceNote,
                sourceUrl = details.sourceUrl,
                startAt = details.startAt,
                expireAt = details.expireAt,
                eventId = eventId,
                updatedBy = actor,
                updatedAt = now,
            ),
            now,
        )
    }

    fun setEnabled(actor: String, id: String, request: SetRedeemCodeEnabledRequest): AdminRedeemCode {
        val current = editable(id, request.expectedVersion)
        val now = clock.instant()
        return save(current.copy(enabled = requireEnabled(request.enabled), updatedBy = actor, updatedAt = now), now)
    }

    private fun editable(id: String, version: JsonNode?): RedeemCode {
        if (version == null || !version.isIntegralNumber || !version.canConvertToLong() || version.longValue() < 0) {
            invalid("需要有效的 expected_version")
        }
        val item = repository.find(id) ?: throw InventoryApiException(HttpStatus.NOT_FOUND, "redeem_code_not_found", "兑换码不存在")
        if (item.version != version.longValue()) throw conflict()
        return item
    }

    private fun save(item: RedeemCode, now: Instant): AdminRedeemCode = try {
        adminItem(repository.save(item), now)
    } catch (_: OptimisticLockingFailureException) {
        throw conflict()
    }

    private fun adminItem(item: RedeemCode, now: Instant) = AdminRedeemCode(item, status(item, now))

    private fun status(item: RedeemCode, now: Instant): String = when {
        !item.enabled -> "disabled"
        item.startAt?.let { it > now } == true -> "upcoming"
        item.expireAt?.let { it <= now } == true -> "expired"
        else -> "available"
    }

    private fun newCode(
        actor: String,
        game: String,
        code: String,
        rewards: String,
        details: Details,
        enabled: Boolean,
        now: Instant,
        eventId: String?,
    ) = RedeemCode(
        "rc_${UUID.randomUUID()}", game, code, rewards, details.sourceNote, details.sourceUrl,
        details.startAt, details.expireAt, enabled, actor, now, actor, now, eventId = eventId,
    )

    private fun eventKey(value: String): String = value.trim().takeIf { it.length in 1..256 }
        ?: invalid("event_id 不正确")

    private fun linkedEvent(game: String, value: String?): String? = value?.let {
        val id = eventKey(it)
        if (!calendar.containsEvent(game, id)) invalid("关联活动不存在或与兑换码游戏不符")
        id
    }

    private fun validateGame(game: String) {
        if (game !in SubAccountService.SUPPORTED_GAMES) invalid("game 只允许 代号鸢 或 如鸢")
    }

    private fun requireEnabled(value: Boolean?): Boolean = value ?: invalid("enabled 必须为布尔值")

    private fun codeError(code: String, rewards: String): String? = when {
        code.length !in 1..120 || code.any { it.isWhitespace() || it.isISOControl() } -> "兑换码须为 1 至 120 字，且不能包含空白"
        rewards.trim().length > 1000 -> "奖励说明不能超过 1000 字"
        else -> null
    }

    private data class Details(val sourceNote: String?, val sourceUrl: String?, val startAt: Instant?, val expireAt: Instant?)

    private fun details(sourceNote: String?, sourceUrl: String?, startAt: Instant?, expireAt: Instant?): Details {
        val note = sourceNote?.trim()?.takeIf(String::isNotEmpty)
        val url = sourceUrl?.trim()?.takeIf(String::isNotEmpty)
        if (note != null && note.length > 1000) invalid("来源备注不能超过 1000 字")
        if (url != null) {
            if (url.length > 2048) invalid("来源链接须为 http/https 地址")
            val uri = runCatching { URI(url) }.getOrNull()
            if (uri?.scheme?.lowercase() !in setOf("http", "https") || uri?.host.isNullOrBlank()) invalid("来源链接须为 http/https 地址")
        }
        if (listOfNotNull(startAt, expireAt).any { it < earliestCodeTime || it > latestCodeTime }) invalid("日期超出支持范围")
        val start = startAt?.truncatedTo(ChronoUnit.MILLIS)
        val end = expireAt?.truncatedTo(ChronoUnit.MILLIS)
        if (start != null && end != null && end <= start) invalid("过期时间须晚于开始时间")
        return Details(note, url, start, end)
    }

    private fun invalid(message: String): Nothing =
        throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    private fun conflict() = InventoryApiException(HttpStatus.CONFLICT, "redeem_code_conflict", "记录正在被修改，请刷新后重试")
}

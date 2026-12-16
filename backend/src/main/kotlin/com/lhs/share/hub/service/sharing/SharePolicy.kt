package com.lhs.share.hub.service.sharing

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.ShareMode
import com.lhs.share.config.feature.ShareState
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.config.feature.requireView
import com.lhs.share.config.feature.shareUnavailable
import com.lhs.share.config.feature.viewMode
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.effectiveShareScopes
import com.lhs.share.hub.repository.shareCodeDigest
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.repository.UserRepository
import com.lhs.share.service.jwt.JwtAuthToken
import com.lhs.share.service.jwt.LoginSessions
import org.springframework.dao.IncorrectResultSizeDataAccessException
import org.springframework.http.HttpStatus
import org.springframework.security.core.context.SecurityContextHolder
import org.springframework.stereotype.Service
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

internal val views = listOf("operator", "star")
internal val shareCodeFormat = Regex("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")

internal fun notShared(): Nothing = throw OperatorApiException(HttpStatus.NOT_FOUND, "share_not_found", "分享不存在或已失效")

/** 不能把数据库错误、查询参数或历史内容带到公开响应和默认异常日志中。 */
internal inline fun <T> publicShareRead(read: () -> T): T = try {
    read()
} catch (e: RuntimeException) {
    if (e is FeatureDisabledException) throw e
    if (e is OperatorApiException && e.status == HttpStatus.NOT_FOUND) notShared()
    shareUnavailable()
}

internal fun shareConflict(code: String = "share_revision_changed", message: String = "分享设置已变化，请刷新后重试"): Nothing =
    throw OperatorApiException(HttpStatus.CONFLICT, code, message)

internal fun shareInvalid(): Nothing = throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "share_scope_invalid", "请检查分享范围")

internal fun SubAccount.sameGrant(other: SubAccount): Boolean =
    userId == other.userId && accountId == other.accountId && id == other.id && game == other.game &&
        shareRevision == other.shareRevision && shareToken == other.shareToken && shareScopes == other.shareScopes &&
        shareGame == other.shareGame && shareViewGrants == other.shareViewGrants && shareContent == other.shareContent

internal fun SubAccount.hasView(view: String, state: ShareState): Boolean {
    if (view !in effectiveShareScopes() || state.mode(view) == "disabled" || shareRevision < 0) return false
    val legacy = shareRevision == 0L && shareGame == null && gameChangedAt == null && shareScopes?.isEmpty() != true
    if (!legacy && (shareGame != game || shareScopes == null)) return false
    val grant = shareViewGrants[view] ?: return legacy && state.closedAt(view) == 0L
    return shareGame == game && grant in state.closedAt(view)..state.epoch
}

/** Opaque strong validators. An old token and a changed revision have different conflict responses. */
@Service
class ShareVersions(properties: ShareProperties, private val settings: FeatureSettings) {
    private val key = SecretKeySpec(
        properties.jwt.secret.takeIf { it.isNotBlank() }?.toByteArray() ?: SecureRandom().generateSeed(32),
        "HmacSHA256",
    )
    private val mapper = ObjectMapper()
    private val instance = listOf(properties.info.publicBaseUrl, properties.info.domain)

    private fun sign(vararg values: Any?): String {
        val mac = Mac.getInstance(key.algorithm)
        mac.init(key)
        return Base64.getUrlEncoder().withoutPadding().encodeToString(mac.doFinal(mapper.writeValueAsBytes(values)))
    }

    fun issue(account: SubAccount, state: ShareState?, purpose: String = "settings", vararg extra: Any?): String {
        val code = sign("share-code-v2", instance, account.userId, account.accountId, account.id, account.shareToken)
        val version = sign(
            "share-version-v2", purpose, code, account.game, account.shareRevision, account.shareScopes, account.shareGame,
            account.shareViewGrants.toSortedMap(), account.shareContent, state, settings.releaseConfig.fullRevision, extra,
        )
        return "\"$code.$version\""
    }

    fun check(provided: String?, expected: String) {
        if (provided == null || !FORMAT.matches(provided)) shareConflict("share_refresh_required", "请刷新后使用新版分享设置")
        if (!MessageDigest.isEqual(provided.substringBefore('.').toByteArray(), expected.substringBefore('.').toByteArray())) {
            shareConflict("share_code_changed", "分享码已变化，请刷新后重试")
        }
        if (!MessageDigest.isEqual(provided.toByteArray(), expected.toByteArray())) shareConflict()
    }

    companion object {
        private val FORMAT = Regex("\"[a-zA-Z0-9_-]{43}\\.[a-zA-Z0-9_-]{43}\"")
    }
}

@Service
class ShareIdentity(
    private val users: UserRepository,
    private val sessions: LoginSessions,
    private val consent: com.lhs.share.hub.service.consent.ConsentService,
) {
    fun activeOwner(userId: String): Boolean = users.findByUserId(userId)?.let { it.userId == userId && it.status > 0 } == true &&
        consent.mayShare(userId)

    fun currentSession(): JwtAuthToken? = SecurityContextHolder.getContext().authentication as? JwtAuthToken

    fun validSession(userId: String): Boolean {
        val token = currentSession()?.takeIf { it.subject == userId } ?: return false
        return sessions.freshUser(token) != null
    }

    fun requireOwner(userId: String) {
        if (!validSession(userId)) throw OperatorApiException(HttpStatus.UNAUTHORIZED, "share_login_required", "请重新登录后操作")
    }
}

data class SharedAccount(val account: SubAccount, val state: ShareState) {
    val availableViews = views.filter { account.hasView(it, state) }
}

/** 两种视图必须在取数前和返回前核对同一份授权。 */
@Service
class SharePolicy(
    private val accounts: SubAccountRepository,
    val features: FeatureSettings,
    val states: ShareStateStore,
    val identity: ShareIdentity,
    val versions: ShareVersions,
) {
    fun validCode(account: SubAccount): Boolean {
        val code = account.shareToken ?: return false
        return shareCodeFormat.matches(code) && !accounts.isRetiredShare(shareCodeDigest(code))
    }

    fun visible(account: SubAccount, state: ShareState?): List<String> =
        if (state == null || !validCode(account)) emptyList() else views.filter { account.hasView(it, state) }

    fun authorized(code: String, view: String): SharedAccount {
        features.requireView(view)
        val state = states.active() ?: shareUnavailable()
        if (!shareCodeFormat.matches(code)) notShared()
        val account = try {
            accounts.findByShareToken(code)
        } catch (_: IncorrectResultSizeDataAccessException) {
            notShared()
        } ?: notShared()
        if (account.shareToken != code || account.game !in setOf("代号鸢", "如鸢") || !validCode(account) ||
            !identity.activeOwner(account.userId) || !account.hasView(view, state)
        ) notShared()
        return SharedAccount(account, state)
    }

    fun recheck(snapshot: SharedAccount, view: String) {
        val current = authorized(snapshot.account.shareToken ?: notShared(), view)
        if (snapshot.state != current.state || !snapshot.account.sameGrant(current.account) ||
            snapshot.account.operatorPanelAutoFill != current.account.operatorPanelAutoFill
        ) notShared()
    }

    fun stateOf(view: String, account: SubAccount, state: ShareState?, visible: List<String>): String = when {
        features.viewMode(view) == ShareMode.DISABLED -> "paused"
        state == null -> "unknown"
        view in visible -> "visible"
        view in account.effectiveShareScopes() -> "confirmation_required"
        else -> "off"
    }
}

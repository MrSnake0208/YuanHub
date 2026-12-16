package com.lhs.share.hub.service.operator

import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.ShareMode
import com.lhs.share.config.feature.ShareState
import com.lhs.share.config.feature.requireView
import com.lhs.share.config.feature.shareUnavailable
import com.lhs.share.hub.controller.account.response.AccountShareResponse
import com.lhs.share.hub.controller.account.response.ManagedShare
import com.lhs.share.hub.controller.account.response.ShareContentPreview
import com.lhs.share.hub.controller.operator.response.OperatorShareResponse
import com.lhs.share.hub.controller.operator.response.OperatorShareViewResponse
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.ShareContentApproval
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.effectiveShareScopes
import com.lhs.share.hub.repository.entity.hasShareAuthorization
import com.lhs.share.hub.repository.shareCodeDigest
import com.lhs.share.hub.service.recruitment.RecruitmentService
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.notShared
import com.lhs.share.hub.service.sharing.sameGrant
import com.lhs.share.hub.service.sharing.shareConflict
import com.lhs.share.hub.service.sharing.shareInvalid
import com.lhs.share.hub.service.sharing.views
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant
import java.util.UUID

@Service
class OperatorShareService(
    private val accounts: SubAccountRepository,
    private val policy: SharePolicy,
    private val projection: OperatorShareProjection,
) {
    fun view(shareCode: String, viewerId: String? = null): OperatorShareViewResponse {
        val grant = policy.authorized(shareCode, "operator")
        val account = grant.account
        val enhanced = viewerId != null && policy.identity.validSession(viewerId)
        val result = projection.view(account, enhanced, grant.availableViews)
        val tags = confirmed(account, grant.state, result.entries.keys)
        val checked = if (tags != null && tags == projection.tags(account)) tags.tags else emptyList()
        policy.recheck(grant, "operator")
        if (enhanced && !policy.identity.validSession(checkNotNull(viewerId))) notShared()
        return result.copy(tags = checked)
    }

    fun settings(userId: String, accountId: String): ManagedShare = settings(owned(userId, accountId))

    private fun settings(account: SubAccount): ManagedShare {
        val state = policy.states.active()
        val visible = policy.visible(account, state)
        val saved = account.effectiveShareScopes()
        return ManagedShare(
            account.accountId, account.game, visible.isNotEmpty(), account.shareToken?.takeIf { visible.isNotEmpty() },
            saved, visible, account.hasShareAuthorization(),
            views.associateWith { policy.stateOf(it, account, state, visible) },
            if (state == null) emptyMap() else views.associateWith { state.closedAt(it) },
            "operator" in visible && confirmed(account, checkNotNull(state)) != null,
            account.shareRevision, state?.epoch, policy.versions.issue(account, state),
        )
    }

    private fun confirmed(account: SubAccount, state: ShareState, members: Set<String>? = null): TagPreview? {
        val consent = account.shareContent ?: return null
        val scopes = account.effectiveShareScopes()
        val code = account.shareToken ?: return null
        if (state.operatorMode != "full" || "operator_tags" !in scopes || consent.scopes != scopes ||
            consent.revision != account.shareRevision || consent.epoch != state.epoch || consent.codeDigest != shareCodeDigest(code)
        ) return null
        return projection.tags(account, members)?.takeIf {
            it.revision == consent.organizationRevision && it.digest == consent.projectionDigest
        }
    }

    fun preview(userId: String, accountId: String, version: String?): ShareContentPreview {
        val account = owned(userId, accountId)
        val state = policy.states.active()
        policy.versions.check(version, policy.versions.issue(account, state))
        val preview = actualPreview(account, state)
        return ShareContentPreview(
            preview.tags, previewVersion(account, state, preview), account.effectiveShareScopes(), withTags(account),
        )
    }

    private fun actualPreview(account: SubAccount, state: ShareState?): TagPreview {
        policy.features.requireView("operator")
        if (policy.features.shareMode != ShareMode.FULL) throw FeatureDisabledException(Feature.ONLINE_SHARE)
        if (state == null) shareUnavailable()
        if ("operator" !in policy.visible(account, state)) shareConflict("share_view_required", "请先开启并确认密探 BOX 分享")
        return projection.tags(account) ?: shareConflict("share_tags_empty", "没有可公开的标签，请先为已持有的密探添加标签")
    }

    private fun withTags(account: SubAccount) = (account.effectiveShareScopes() + "operator_tags").distinct().sorted()

    private fun previewVersion(account: SubAccount, state: ShareState?, preview: TagPreview) =
        policy.versions.issue(account, state, "content", withTags(account), preview.revision, preview.digest)

    sealed interface Change {
        data class Scope(val scope: String, val enabled: Boolean, val acknowledged: Boolean = false) : Change
        data class ConfirmView(val view: String, val closedAt: Long) : Change
        data class ConfirmContent(val preview: String) : Change
        data object Rotate : Change
        data object Revoke : Change
    }

    fun change(userId: String, accountId: String, version: String?, command: Change): ManagedShare {
        val expanding = command is Change.ConfirmView || command is Change.ConfirmContent || command is Change.Scope && command.enabled
        val original = owned(userId, accountId)
        val state = policy.states.active()
        policy.versions.check(version, policy.versions.issue(original, state))
        return (if (expanding) policy.states.enter() else null).use {
            settings(commit(original, command, state, expanding))
        }
    }

    /** 每次重试都与首次所见授权比较，冲突不能被重分类为创建或无变化。 */
    private fun commit(original: SubAccount, command: Change, state: ShareState?, expanding: Boolean = false): SubAccount {
        var account = original
        repeat(3) {
            if (original.shareToken != account.shareToken) shareConflict("share_code_changed", "分享码已变化，请刷新后重试")
            if (!original.sameGrant(account) || account.shareRevision !in 0 until Long.MAX_VALUE) shareConflict()
            if (expanding && state != policy.states.active()) shareConflict()
            val next = applyChange(account, command, state)
            if (account.sameGrant(next)) return account
            policy.identity.requireOwner(account.userId)
            if (expanding && (state == null || state != policy.states.active())) shareUnavailable()
            try {
                accounts.compareAndSetShare(account, next, Instant.now())?.let { return it }
            } catch (_: DuplicateKeyException) {
                // 仅在原授权仍未变化时重试随机码碰撞。
            } catch (e: RuntimeException) {
                if (!RecruitmentService.isWriteConflict(e)) throw e
            }
            account = owned(original.userId, original.accountId)
        }
        if (account.shareToken != original.shareToken) shareConflict("share_code_changed")
        if (!original.sameGrant(account)) shareConflict()
        shareConflict("share_code_generation_failed", "无法更新分享码，请刷新后重试")
    }

    private fun applyChange(account: SubAccount, command: Change, state: ShareState?): SubAccount {
        val current = account.effectiveShareScopes()
        var scopes = current
        val grants = current.filter { it in views }.mapNotNull { view ->
            val previous = account.shareViewGrants[view]?.takeIf { account.shareGame == account.game }
                ?: 0L.takeIf { account.shareRevision == 0L && account.shareGame == null && account.gameChangedAt == null }
            previous?.let { view to it }
        }.toMap().toMutableMap()
        var preview: TagPreview? = null
        when (command) {
            Change.Revoke -> {
                if (!account.hasShareAuthorization()) return account
                scopes = emptyList()
            }
            Change.Rotate -> {
                if (current.isEmpty()) return account
                if (!policy.validCode(account)) shareConflict("share_revocation_required", "请先撤销失效的分享")
            }
            is Change.Scope -> {
                val scope = command.scope
                if (scope !in views && scope != "operator_tags") shareInvalid()
                if (command.enabled) {
                    if (scope == "operator_tags") shareConflict("share_preview_required", "请先预览并确认将公开的标签")
                    policy.features.requireView(scope)
                    if (!command.acknowledged) shareConflict("share_confirmation_required", "请确认分享范围和旧链接的影响")
                    if (state == null) shareUnavailable()
                    if (scope in current) {
                        if (scope !in policy.visible(account, state)) shareConflict("share_confirmation_required", "请重新确认该视图")
                        return account
                    }
                    if (current.isNotEmpty() && !policy.validCode(account)) shareConflict("share_revocation_required", "请先撤销失效的分享")
                    scopes = (current + scope).sorted()
                    grants[scope] = state.epoch
                } else {
                    if (scope !in current) return account
                    scopes = (current - scope).filterNot { scope == "operator" && it == "operator_tags" }
                    grants.remove(scope)
                }
            }
            is Change.ConfirmView -> {
                if (command.view !in views) shareInvalid()
                policy.features.requireView(command.view)
                if (state == null) shareUnavailable()
                if (state.closedAt(command.view) != command.closedAt || command.view !in current || !policy.validCode(account)) shareConflict()
                if (command.view in policy.visible(account, state)) return account
                grants[command.view] = state.epoch
            }
            is Change.ConfirmContent -> {
                preview = actualPreview(account, state)
                policy.versions.check(command.preview, previewVersion(account, state, preview))
                scopes = withTags(account)
            }
        }
        val token = when {
            scopes.isEmpty() -> null
            command == Change.Rotate || current.isEmpty() -> UUID.randomUUID().toString()
            else -> account.shareToken
        }
        val revision = account.shareRevision + 1
        return account.copy(
            shareToken = token, shareScopes = scopes, shareRevision = revision, shareGame = token?.let { account.game },
            shareViewGrants = grants.filterKeys { it in scopes },
            shareContent = preview?.let {
                ShareContentApproval(shareCodeDigest(checkNotNull(token)), scopes, checkNotNull(state).epoch, revision, it.revision, it.digest)
            },
        )
    }

    // 旧协议不具备版本条件和预览语义。只允许查看当前可见项、单向关闭或撤销。
    fun getAccountShare(userId: String, accountId: String): AccountShareResponse = legacy(settings(userId, accountId))

    fun setScope(userId: String, accountId: String, scope: String, enabled: Boolean): AccountShareResponse {
        val account = owned(userId, accountId)
        if (scope !in views && scope != "operator_tags") shareInvalid()
        if (enabled && scope == "operator_tags") shareConflict("share_preview_required", "请先预览并确认将公开的标签")
        if (enabled) refreshRequired()
        return legacy(settings(commit(account, Change.Scope(scope, false), policy.states.active())))
    }

    fun regenerateAccountShare(userId: String, accountId: String): AccountShareResponse {
        owned(userId, accountId)
        refreshRequired()
    }

    fun revokeAccountShare(userId: String, accountId: String): AccountShareResponse =
        legacy(settings(commit(owned(userId, accountId), Change.Revoke, policy.states.active())))

    fun get(userId: String, accountId: String): OperatorShareResponse = operator(getAccountShare(userId, accountId))

    fun create(userId: String, accountId: String): OperatorShareResponse =
        get(userId, accountId).takeIf { it.active } ?: refreshRequired()

    fun regenerate(userId: String, accountId: String): OperatorShareResponse {
        owned(userId, accountId)
        refreshRequired()
    }

    fun revoke(userId: String, accountId: String): OperatorShareResponse = operator(setScope(userId, accountId, "operator", false))

    private fun legacy(value: ManagedShare) = AccountShareResponse(
        value.accountId, value.active, value.shareCode,
        (value.availableViews + if (value.customConfirmed) listOf("operator_tags") else emptyList()).sorted(),
    )

    private fun operator(value: AccountShareResponse) = OperatorShareResponse(
        value.accountId, "operator" in value.scopes, value.shareCode?.takeIf { "operator" in value.scopes },
    )

    private fun refreshRequired(): Nothing = shareConflict("share_refresh_required", "请刷新后使用新版分享设置")

    private fun owned(userId: String, accountId: String): SubAccount {
        policy.identity.requireOwner(userId)
        return accounts.findByUserIdAndAccountId(userId, accountId)?.takeIf { it.userId == userId && it.accountId == accountId }
            ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "档案不存在")
    }
}

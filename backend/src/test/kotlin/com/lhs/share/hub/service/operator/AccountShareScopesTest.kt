package com.lhs.share.hub.service.operator

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareState
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.controller.operator.response.OperatorShareTag
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.repository.entity.hasShareAuthorization
import com.lhs.share.hub.service.operator.OperatorShareService.Change
import com.lhs.share.hub.service.sharing.ShareIdentity
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.ShareVersions
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import java.util.UUID

class AccountShareScopesTest {
    private val legacy = UUID.randomUUID().toString()
    private var current = SubAccount(userId = "u", accountId = "a", name = "Account", shareToken = legacy)
    private val repository = mockk<SubAccountRepository>()
    private val projection = mockk<OperatorShareProjection>()
    private val identity = mockk<ShareIdentity>(relaxUnitFun = true)
    private val states = mockk<ShareStateStore>()
    private var state: ShareState? = ShareState(1, 0, 0, false, "full", "full")
    private var tags = TagPreview(7, "safe", listOf(OperatorShareTag("1", "收藏", listOf("op"))))
    private var conflict: (() -> Unit)? = null

    init {
        every { states.active() } answers { state }
        every { states.enter() } returns AutoCloseable { }
        every { identity.activeOwner("u") } returns true
        every { projection.tags(any(), any()) } answers { tags }
        every { repository.isRetiredShare(any()) } returns false
        every { repository.findByUserIdAndAccountId(any(), any()) } answers {
            current.takeIf { it.userId == firstArg<String>() && it.accountId == secondArg<String>() }
        }
        every { repository.findByShareToken(any()) } answers { current.takeIf { it.shareToken == firstArg<String>() } }
        every { repository.compareAndSetShare(any(), any(), any()) } answers {
            conflict?.invoke()
            if (current != firstArg<SubAccount>()) null else secondArg<SubAccount>().also { current = it }
        }
    }

    private fun service(mode: String): OperatorShareService {
        val features = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_ONLINE_SHARE" to mode))
        val policy = SharePolicy(repository, features, states, identity, ShareVersions(ShareProperties(), features))
        return OperatorShareService(repository, policy, projection)
    }

    private val service = service("full")

    private fun settings() = service.settings("u", "a")
    private fun change(command: Change, version: String? = settings().version) = service.change("u", "a", version, command)
    private fun enable(scope: String) = change(Change.Scope(scope, true, true))
    private fun preview() = service.preview("u", "a", settings().version)
    private fun error(code: String, action: () -> Any?) = assertEquals(code, assertThrows<OperatorApiException> { action() }.code)

    @Test
    fun `identical account data and signing key cannot carry a confirmation to a different site`() {
        val features = FeatureSettings.resolve(emptyMap())
        fun site(domain: String) = ShareVersions(
            ShareProperties().apply {
                jwt.secret = "isolated-test-signing-key-1234567890"
                info.domain = domain
            },
            features,
        )
        val origin = site("one.example.com").issue(current, null)
        val target = site("two.example.com")
        error("share_code_changed") { target.check(origin, target.issue(current, null)) }
    }

    @Test
    fun `tags require visible box preview of the exact current content and are cleared with the box`() {
        current = current.copy(shareScopes = listOf("star"))
        error("share_preview_required") { service.setScope("u", "a", "operator_tags", true) }
        error("share_view_required") { preview() }
        error("share_refresh_required") { service.create("u", "a") }
        error("share_confirmation_required") { change(Change.Scope("operator", true)) }
        verify(exactly = 0) { repository.compareAndSetShare(any(), any(), any()) }
        enable("operator")
        error("share_preview_required") { enable("operator_tags") }
        val old = preview()
        tags = tags.copy(revision = 9)
        error("share_revision_changed") { change(Change.ConfirmContent(old.preview)) }
        val confirmed = change(Change.ConfirmContent(preview().preview))
        assertTrue(confirmed.customConfirmed)
        assertEquals(listOf("operator", "operator_tags", "star"), current.shareScopes)
        tags = tags.copy(digest = "changed")
        assertFalse(settings().customConfirmed)
        assertEquals(listOf("operator", "star"), service.getAccountShare("u", "a").scopes)
        change(Change.ConfirmContent(preview().preview))
        assertFalse(change(Change.Scope("operator_tags", false)).customConfirmed)
        assertTrue(settings().active)
        change(Change.ConfirmContent(preview().preview))
        assertEquals(listOf("star"), service.revoke("u", "a").let { current.shareScopes })
        assertNull(current.shareContent)
    }

    @Test
    fun `tag confirmation cannot reopen a concurrently closed box`() {
        enable("star")
        val before = preview()
        conflict = { current = current.copy(shareScopes = listOf("star"), shareRevision = current.shareRevision + 1) }
        error("share_revision_changed") { change(Change.ConfirmContent(before.preview)) }
        assertEquals(listOf("star"), current.shareScopes)
        verify(exactly = 1) { repository.compareAndSetShare(any(), match { it.shareContent != null }, any()) }
    }

    @Test
    fun `competing changes keep the winner and an ABA cannot accept a stale selection`() {
        val first = settings().version
        val consent = preview()
        conflict = { current = current.copy(shareRevision = 1, shareScopes = listOf("operator", "operator_tags"), shareGame = current.game,
            shareViewGrants = mapOf("operator" to 1L)) }
        error("share_revision_changed") { enable("star") }
        assertEquals(listOf("operator", "operator_tags"), current.shareScopes)
        conflict = null
        change(Change.Scope("operator_tags", false))
        error("share_revision_changed") { change(Change.ConfirmContent(consent.preview), first) }
        error("share_revision_changed") { change(Change.ConfirmContent(consent.preview)) }
        assertNull(current.shareContent)
    }

    @Test
    fun `legacy tokens grant only operator and revoking a single view keeps the other scope`() {
        assertEquals(listOf("operator"), settings().availableViews)
        assertEquals(legacy, enable("star").shareCode)
        assertEquals(listOf("operator", "star"), settings().availableViews)
        assertFalse(service.revoke("u", "a").active)
        assertEquals(listOf("star"), current.shareScopes)
        assertEquals(legacy, current.shareToken)
        assertNull(service.setScope("u", "a", "star", false).shareCode)
        assertFalse(current.hasShareAuthorization())
        val star = enable("star")
        assertEquals(listOf("star"), star.availableViews)
        assertNotEquals(legacy, star.shareCode)
        assertFalse(service.get("u", "a").active)
        val both = enable("operator")
        val rotated = change(Change.Rotate)
        assertNotEquals(both.shareCode, rotated.shareCode)
        assertEquals(both.availableViews, rotated.availableViews)
        error("share_code_changed") { change(Change.Revoke, both.version) }
        change(Change.Revoke)
        assertNull(change(Change.Rotate).shareCode)
    }

    @Test
    fun `a permanently closed view needs separate confirmation after reopening even on rotation`() {
        enable("star")
        change(Change.ConfirmContent(preview().preview))
        val before = settings()
        state = state!!.copy(epoch = 2, starMode = "disabled", star = 2)
        assertEquals(listOf("operator"), settings().availableViews)
        assertFalse(settings().customConfirmed)
        state = state!!.copy(starMode = "full")
        assertEquals("confirmation_required", settings().states["star"])
        error("share_revision_changed") { change(Change.ConfirmView("star", 2), before.version) }
        error("share_confirmation_required") { enable("star") }
        assertEquals(listOf("operator"), change(Change.Rotate).availableViews)
        error("share_revision_changed") { change(Change.ConfirmView("star", 0)) }
        assertEquals(listOf("operator", "star"), change(Change.ConfirmView("star", 2)).availableViews)
        assertFalse(settings().customConfirmed)
        state = state!!.copy(epoch = 3, operatorMode = "structured", starMode = "structured")
        val structured = service("structured")
        val saved = structured.settings("u", "a")
        assertEquals(before.availableViews, saved.availableViews)
        assertThrows<FeatureDisabledException> { structured.preview("u", "a", saved.version) }
    }

    @Test
    fun `disabled and unavailable deployments never prevent protective actions`() {
        enable("star")
        state = state!!.copy(epoch = 2, operator = 2, star = 2, operatorMode = "disabled", starMode = "disabled")
        val disabled = service("disabled")
        val paused = disabled.settings("u", "a")
        assertFalse(paused.active)
        assertTrue(paused.requiresRevocation)
        assertNull(paused.shareCode)
        assertThrows<FeatureDisabledException> { disabled.change("u", "a", paused.version, Change.Scope("operator", true, true)) }
        disabled.change("u", "a", paused.version, Change.Rotate)
        assertNotEquals(legacy, current.shareToken)
        state = null
        assertNull(settings().shareCode)
        error("share_unavailable") { enable("star") }
        service.setScope("u", "a", "star", false)
        assertFalse(change(Change.Revoke).requiresRevocation)
        assertNull(current.shareToken)
    }

    @Test
    fun `mid-flight revocation is a code conflict and never turns into creation`() {
        conflict = { current = current.copy(shareToken = null, shareRevision = 1) }
        error("share_code_changed") { enable("star") }
        verify(exactly = 1) { repository.compareAndSetShare(any(), any(), any()) }
        assertNull(current.shareToken)
    }

    @Test
    fun `residual codes are not reused and malformed validators or foreign accounts cannot write`() {
        current = current.copy(shareScopes = emptyList())
        assertFalse(settings().active)
        assertTrue(settings().requiresRevocation)
        error("account_not_found") { service.settings("other", "a") }
        error("share_scope_invalid") { enable("anything") }
        for (invalid in listOf(null, "*", "", settings().version + ", " + settings().version)) {
            error("share_refresh_required") { change(Change.Revoke, invalid) }
        }
        error("share_refresh_required") { service.regenerateAccountShare("u", "a") }
        verify(exactly = 0) { repository.compareAndSetShare(any(), any(), any()) }
        assertNotEquals(legacy, enable("operator").shareCode)
        current = current.copy(shareScopes = emptyList())
        service.revokeAccountShare("u", "a")
        assertFalse(current.hasShareAuthorization())
    }
}

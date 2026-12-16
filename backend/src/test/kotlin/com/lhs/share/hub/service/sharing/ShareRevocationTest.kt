package com.lhs.share.hub.service.sharing

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.controller.account.ShareRevocationController
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.jwt.JwtAuthToken
import com.lhs.share.service.jwt.LoginSessions
import com.mongodb.client.result.UpdateResult
import io.mockk.every
import io.mockk.mockk
import io.mockk.slot
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.springframework.data.mongodb.core.FindAndModifyOptions
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import org.springframework.mock.web.MockHttpServletRequest
import org.springframework.security.crypto.password.PasswordEncoder
import org.springframework.transaction.PlatformTransactionManager
import org.springframework.transaction.support.SimpleTransactionStatus
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant

class ShareRevocationTest {
    private val accounts = mockk<SubAccountRepository>()
    private val sessions = mockk<LoginSessions>()
    private val passwords = mockk<PasswordEncoder>()
    private val mongo = mockk<MongoTemplate>(relaxed = true)
    private lateinit var claimed: Revocation
    private val transaction = mockk<PlatformTransactionManager>(relaxed = true)
    private val properties = ShareProperties()
    private val settings = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_ONLINE_SHARE" to "disabled"))
    private val service = ShareRevocationService(accounts, sessions, passwords, ShareVersions(properties, settings),
        ShareStateStore(settings, null), properties, mongo, TransactionTemplate(transaction))
    private val token = mockk<JwtAuthToken>()
    private val profile = SubAccount("entity", "owner", "account", "name", shareToken = "leftover",
        shareScopes = emptyList(), shareRevision = 7, shareViewGrants = mapOf("star" to 1L))

    init {
        every { token.subject } returns "owner"
        every { token.jwtId } returns "session"
        every { token.refreshIssuedAt } returns 100L
        every { token.issuedAt } returns Instant.EPOCH
        every { token.expiresAt } returns Instant.now().plusSeconds(3600)
        every { sessions.freshUser(token) } returns MaaUser("owner", "test", "fixture@example.com", "hash", 1)
        every { passwords.matches("valid", "hash") } returns true
        every { accounts.findAllByUserIdOrderByCreatedAtAsc("owner") } returns listOf(profile)
        every { transaction.getTransaction(any()) } returns SimpleTransactionStatus()
    }

    private fun prepare(): RevocationPrompt {
        val flow = slot<Revocation>()
        every { mongo.insert(capture(flow)) } answers { flow.captured }
        val choice = service.verify(token, "valid").single()
        every { mongo.findOne(any<Query>(), Revocation::class.java) } returns flow.captured
        val update = slot<Update>()
        every { mongo.updateFirst(any<Query>(), capture(update), Revocation::class.java) } returns
            UpdateResult.acknowledged(1L, 1L, null)
        val prompt = service.prepare(token, choice.selection)
        val fields = update.captured.updateObject["\$set"] as Map<*, *>
        claimed = flow.captured.copy(selected = flow.captured.choices.single(), version = fields["version"] as String,
            deadline = fields["deadline"] as Instant, status = "processing", confirmation = fields["confirmation"] as String)
        every { mongo.findAndModify(any<Query>(), any<Update>(), any<FindAndModifyOptions>(), Revocation::class.java) } returns claimed
        every { mongo.findOne(any<Query>(), Revocation::class.java) } returns claimed
        return prompt
    }

    @Test
    fun `closed instance clears residual code even for an explicitly empty scope`() {
        val prompt = prepare()
        every { accounts.compareAndSetShare(profile, any(), any()) } answers {
            val next = secondArg<SubAccount>()
            assertNull(next.shareToken)
            assertEquals(8L, next.shareRevision)
            assertEquals(emptyMap<String, Long>(), next.shareViewGrants)
            next
        }
        assertEquals("processing", service.receipt(token, prompt.request).status)
        verify(exactly = 0) { accounts.compareAndSetShare(any(), any(), any()) }
        assertEquals("completed", service.confirm(token, prompt.confirmation).status)
        every { mongo.findAndModify(any<Query>(), any<Update>(), any<FindAndModifyOptions>(), Revocation::class.java) } returns null
        every { mongo.findOne(any<Query>(), Revocation::class.java) } returns
            claimed.copy(status = "completed", completedAt = Instant.now(), version = null)
        every { accounts.findAllByUserIdOrderByCreatedAtAsc("owner") } returns listOf(profile.copy(shareToken = "new"))
        assertEquals("completed", service.confirm(token, prompt.confirmation).status)
        assertEquals("completed", service.receipt(token, prompt.request).status)
        verify(exactly = 1) { accounts.compareAndSetShare(any(), any(), any()) }
        verify(exactly = 1) { transaction.commit(any()) }
    }

    @Test
    fun `old confirmation cannot follow changed code revision or recreated profile`() {
        val prompt = prepare()
        for ((row, error) in listOf(
            profile.copy(shareRevision = 9L, shareToken = "new") to "share_code_changed",
            profile.copy(shareRevision = 9L) to "share_revision_changed",
            profile.copy(id = "replacement") to "revocation_not_found",
        )) {
            every { accounts.findAllByUserIdOrderByCreatedAtAsc("owner") } returns listOf(row)
            assertEquals(error, assertThrows<OperatorApiException> { service.confirm(token, prompt.confirmation) }.code)
        }
        verify(exactly = 0) { accounts.compareAndSetShare(any(), any(), any()) }
    }

    @Test
    fun `reject stale login invalid password and ambiguous choices before issuing references`() {
        every { passwords.matches("wrong", "hash") } returns false
        assertEquals("verification_failed", assertThrows<OperatorApiException> { service.verify(token, "wrong") }.code)
        every { accounts.findAllByUserIdOrderByCreatedAtAsc("owner") } returns listOf(profile, profile.copy(id = "other"))
        assertEquals("ambiguous_profile", assertThrows<OperatorApiException> { service.verify(token, "valid") }.code)
        every { sessions.freshUser(token) } returns null
        assertEquals("login_required", assertThrows<OperatorApiException> { service.verify(token, "valid") }.code)
        verify(exactly = 0) { mongo.insert(any<Revocation>()) }
    }

    @Test
    fun `controller only accepts one explicit action and one opaque strong precondition`() {
        val controller = ShareRevocationController(service)
        for (body in listOf("""{"intent":"revoke_all","account_id":"other"}""",
            """{"intent":"revoke_all","intent":"revoke_all"}""", """{"intent":"revoke_all"}""")) {
            val request = MockHttpServletRequest()
            request.setContent(body.toByteArray())
            request.addHeader("If-Match", "*")
            assertThrows<OperatorApiException> { controller.confirm(token, request) }
        }
        verify(exactly = 0) { sessions.freshUser(any()) }
    }
}

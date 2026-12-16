package com.lhs.share.integration

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.openapi.OpenApiPermission
import com.lhs.share.openapi.OpenApiTokenCipher
import com.lhs.share.openapi.OpenApiTokenService
import com.lhs.share.repository.UserRepository
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.jwt.JwtInvalidException
import com.lhs.share.service.jwt.JwtService
import com.lhs.share.service.jwt.LoginSessions
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import java.time.Instant

@Tag("integration")
class LoginSessionMongoTest {
    private val database = TestMongo.database("auth")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(client, database)
    private val jwt = JwtService(ShareProperties().apply { jwt.secret = "isolated-test-signing-key-1234567890" })
    private val user = MaaUser("u", "player", "u@example.invalid", "unused", 1, Instant.EPOCH)
    private val users = mockk<UserRepository> { every { findByUserId("u") } returns user }
    private val sessions = LoginSessions(mongo, users, jwt)

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    @Test
    fun `share authorization bypasses stale session and owner caches after disable rotation or logout`() {
        val start = Instant.now()
        val initial = sessions.start("u", start)
        val reader = LoginSessions(mongo, users, jwt, ttlSeconds = 30)
        val access = jwt.issueAuthToken("u", initial.jwtId, emptyList(), initial.issuedAt)
        reader.requireAccess(access)
        assertEquals(user, reader.freshUser(access))
        user.status = 0
        assertEquals(null, reader.freshUser(access))
        user.status = 1
        val newRefresh = sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(360))
        assertEquals(null, reader.freshUser(access))
        val replacement = jwt.issueAuthToken("u", newRefresh.jwtId, emptyList(), newRefresh.issuedAt)
        assertEquals(user, reader.freshUser(replacement))
        sessions.logout(newRefresh, replacement)
        assertEquals(null, reader.freshUser(replacement))
    }

    @Test
    fun `a lost rotation response survives a network outage while a retired generation cannot refresh`() {
        val start = Instant.now()
        val initial = sessions.start("u", start)
        val successor = sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(360))
        assertNotEquals(initial.value, successor.value)
        assertEquals(successor.value, sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(900)).value)
        val current = sessions.refresh(successor, Instant.EPOCH, start.plusSeconds(901))
        assertThrows(JwtInvalidException::class.java) { sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(902)) }
        assertEquals(current.value, sessions.refresh(current, Instant.EPOCH, start.plusSeconds(903)).value)
    }

    @Test
    fun `using the new access token retires the preceding refresh after the retry window`() {
        val start = Instant.now()
        val initial = sessions.start("u", start)
        val reader = LoginSessions(mongo, users, jwt, ttlSeconds = 30)
        reader.requireAccess(jwt.issueAuthToken("u", initial.jwtId, emptyList(), initial.issuedAt))
        val next = sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(360))
        val access = jwt.issueAuthToken("u", next.jwtId, emptyList(), next.issuedAt)
        reader.requireAccess(jwt.verifyAndParseAuthToken(access.value))
        assertEquals(next.value, sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(361)).value)
        assertThrows(JwtInvalidException::class.java) { sessions.refresh(initial, Instant.EPOCH, start.plusSeconds(661)) }
    }

    @Test
    fun `password and name updates preserve disabled status and do not overwrite newer credentials`() {
        val repository = MongoRepositoryFactory(mongo).getRepository(UserRepository::class.java)
        repository.insert(user.copy(status = 0))
        val changedAt = Instant.ofEpochMilli(System.currentTimeMillis())
        assertEquals(1L, repository.changePassword("u", "unused", "updated", changedAt))
        assertEquals(0L, repository.changePassword("u", "unused", "stale", changedAt))
        assertEquals(1L, repository.changeUserName("u", "renamed"))
        val result = repository.findById("u").orElseThrow()
        assertEquals("updated", result.password)
        assertEquals(changedAt, result.pwdUpdateTime)
        assertEquals(0, result.status)
    }

    @Test
    fun `tokens without a session id cannot refresh or access an account`() {
        val legacy = jwt.issueRefreshToken("u", null, Instant.now().minusSeconds(3600))
        val oldAccess = jwt.issueAuthToken("u", null, emptyList())
        assertThrows(JwtInvalidException::class.java) { sessions.refresh(legacy, Instant.EPOCH) }
        assertThrows(JwtInvalidException::class.java) { sessions.requireAccess(oldAccess) }
        assertEquals(0L, mongo.getCollection("login_session").countDocuments())
    }

    @Test
    fun `logout revokes only its session and password changes invalidate earlier sessions`() {
        val device = sessions.start("u", Instant.now())
        val other = sessions.start("u", Instant.now())
        val access = jwt.issueAuthToken("u", device.jwtId, emptyList())
        sessions.requireAccess(access)
        sessions.logout(device, access)
        assertThrows(JwtInvalidException::class.java) { sessions.refresh(device, Instant.EPOCH) }
        assertThrows(JwtInvalidException::class.java) { sessions.requireAccess(access) }
        sessions.requireAccess(jwt.issueAuthToken("u", other.jwtId, emptyList()))
        user.pwdUpdateTime = Instant.now().plusSeconds(1)
        assertThrows(JwtInvalidException::class.java) { sessions.requireAccess(jwt.issueAuthToken("u", other.jwtId, emptyList())) }
        assertThrows(JwtInvalidException::class.java) { sessions.refresh(other, user.pwdUpdateTime) }
    }

    @Test
    fun `legacy and encrypted codes can authenticate and copy and scope edits preserve ciphertext`() {
        val repository = MongoRepositoryFactory(mongo).getRepository(OpenApiTokenRepository::class.java)
        val cipher = OpenApiTokenCipher(java.util.Base64.getEncoder().encodeToString(ByteArray(32) { 42 }))
        val row = OpenApiToken(id = "abc", userId = "u", accountId = "a", token = "old-code", scope = listOf(10001), remark = null)
        repository.insert(row)
        val tokens = OpenApiTokenService(repository, mockk { every { findByUserIdAndAccountId(any(), any()) } returns com.lhs.share.hub.repository.entity.SubAccount(userId = "u", accountId = "a", name = "A") }, cipher, mockk(relaxed = true), mockk(), mockk(relaxUnitFun = true))
        assertEquals("u", tokens.validateAuthorization("Bearer old-code", OpenApiPermission.INVENTORY_READ).userId)
        repository.save(row.copy(token = OpenApiTokenCipher.digest(row.token), encryptedSecret = cipher.encrypt(row.token, "abc", "u")))
        assertEquals("old-code", tokens.secret("u", "abc"))
        assertEquals("u", tokens.validateAuthorization("Bearer old-code", OpenApiPermission.INVENTORY_READ).userId)
        assertEquals(1L, repository.updateAuthorization("abc", "u", row.scope, null, listOf(10002), listOf(10002), 1, null))
        assertEquals(0L, repository.updateAuthorization("abc", "other", listOf(10002), 1, emptyList(), emptyList(), 2, null))
        assertNotEquals("old-code", repository.findById("abc").get().token)
        assertEquals("old-code", tokens.secret("u", "abc"))
        assertThrows(com.lhs.share.hub.service.inventory.InventoryApiException::class.java) {
            tokens.validateAuthorization("Bearer old-code", OpenApiPermission.INVENTORY_READ)
        }
    }
}

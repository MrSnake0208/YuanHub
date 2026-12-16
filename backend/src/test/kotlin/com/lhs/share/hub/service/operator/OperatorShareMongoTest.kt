package com.lhs.share.hub.service.operator

import com.lhs.share.hub.repository.SubAccountRepositoryImpl
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.service.sharing.ShareVersions
import com.lhs.share.hub.service.sharing.ShareRevocationService
import com.lhs.share.repository.UserRepository
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.jwt.JwtService
import com.lhs.share.service.jwt.LoginSessions
import io.mockk.every
import io.mockk.mockk
import com.lhs.share.hub.repository.entity.OperatorOrganization
import com.lhs.share.hub.repository.entity.ShareContentApproval
import com.lhs.share.hub.repository.shareCodeDigest
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.testinfra.TestMongo
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.data.repository.core.support.RepositoryComposition.RepositoryFragments
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder
import org.springframework.transaction.support.TransactionTemplate
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.core.index.MongoPersistentEntityIndexResolver
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.data.mongodb.core.query.Update
import java.time.Instant
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** Field-only share writes must not undo recruitment's lifecycle fence or resurrect deleted accounts. */
@Tag("integration")
class OperatorShareMongoTest {
    private val database = TestMongo.database("op_share")
    private val client = TestMongo.client()
    private val template = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val repository = SubAccountRepositoryImpl(template)
    private val now = Instant.parse("2026-10-01T01:00:00Z")

    @BeforeEach
    fun setup() {
        template.createCollection(SubAccount::class.java)
        MongoPersistentEntityIndexResolver(template.converter.mappingContext).resolveIndexFor(SubAccount::class.java).forEach {
            template.indexOps(SubAccount::class.java).ensureIndex(it)
        }
        template.insert(SubAccount(userId = "u", accountId = "a", name = "A", game = "代号鸢", shareToken = "old-a"))
        template.insert(SubAccount(userId = "u", accountId = "b", name = "B", game = "如鸢", shareToken = "old-b"))
    }

    @AfterEach
    fun cleanup() {
        TestMongo.dropDatabase(client, database)
        client.close()
    }

    private fun owner(accountId: String) = Query.query(Criteria.where("userId").`is`("u").and("accountId").`is`(accountId))

    @Test
    fun `reauthentication selects one account and confirmation receipts cannot revoke a later share`() {
        val config = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_PRESET" to "core"))
        val properties = ShareProperties().apply { jwt.secret = "isolated-test-signing-key-1234567890" }
        val passwords = BCryptPasswordEncoder(4)
        val user = MaaUser("u", "player", "player@example.invalid", passwords.encode("fixture"), 1, Instant.EPOCH)
        val users = mockk<UserRepository> { every { findByUserId("u") } returns user }
        val jwt = JwtService(properties)
        val sessions = LoginSessions(template, users, jwt)
        val refresh = sessions.start("u", Instant.now())
        val token = jwt.issueAuthToken("u", refresh.jwtId, emptyList(), refresh.issuedAt)
        val accounts = MongoRepositoryFactory(template).getRepository(SubAccountRepository::class.java, RepositoryFragments.just(repository))
        val service = ShareRevocationService(
            accounts, sessions, passwords, ShareVersions(properties, config), ShareStateStore(config, null), properties,
            template, TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory)),
        )
        val choices = service.verify(token, "fixture")
        val old = service.prepare(token, choices.single { it.name == "B" }.selection)
        val current = service.prepare(token, choices.single { it.name == "A" }.selection)
        assertThrows<OperatorApiException> { service.confirm(token, old.confirmation) }
        assertEquals("not_submitted", service.receipt(token, current.request).status)
        assertEquals("completed", service.confirm(token, current.confirmation).status)
        assertNull(account().shareToken)
        assertEquals("old-b", account("b").shareToken)
        assertEquals(true, repository.isRetiredShare(shareCodeDigest("old-a")))
        assertNotNull(write(account(), listOf("operator"), "fresh-code"))
        assertEquals("completed", service.confirm(token, current.confirmation).status)
        assertEquals("completed", service.receipt(token, current.request).status)
        assertEquals("fresh-code", account().shareToken)
        sessions.logout(refresh, token)
        assertThrows<OperatorApiException> { service.receipt(token, current.request) }
    }

    private fun account(id: String = "a") = template.findOne(owner(id), SubAccount::class.java)!!

    private fun write(old: SubAccount, scopes: List<String>, token: String? = old.shareToken): SubAccount? {
        val next = old.copy(
            shareRevision = old.shareRevision + 1, shareToken = token, shareScopes = scopes,
            shareGame = token?.let { old.game }, shareViewGrants = scopes.filterNot { it == "operator_tags" }.associateWith { 1L },
            shareContent = if ("operator_tags" in scopes) {
                ShareContentApproval(shareCodeDigest(checkNotNull(token)), scopes, 1, old.shareRevision + 1, 1, "preview")
            } else null,
        )
        return repository.compareAndSetShare(old, next, now)
    }

    @Test
    fun `a preview must still match the same owners organization at authorization time`() {
        val old = account()
        val scopes = listOf("operator", "operator_tags")
        template.insert(OperatorOrganization("u:b", "u", "b", "{}", 1, now))
        template.insert(OperatorOrganization("other:a", "other", "a", "{}", 1, now))
        template.insert(OperatorOrganization("u:a", "u", "a", "{}", 2, now))
        val transaction = TransactionTemplate(MongoTransactionManager(template.mongoDatabaseFactory))
        assertNull(transaction.execute { write(old, scopes) })
        assertEquals(old, account())
    }

    @Test
    fun `tag consent persists with owner and stale scope CAS protection`() {
        template.insert(OperatorOrganization("u:a", "u", "a", "{}", 1, now))
        val old = account()
        val scopes = listOf("operator", "operator_tags", "star")
        val enabled = write(old, scopes)!!
        assertEquals(scopes, account().shareScopes)
        assertEquals("preview", account().shareContent?.projectionDigest)
        assertNull(write(enabled.copy(userId = "foreign"), listOf("star")))
        assertNull(write(old, listOf("operator")))
        val closed = write(enabled, listOf("star"))!!
        assertEquals(listOf("star"), closed.shareScopes)
        assertNull(closed.shareContent)
        assertNull(write(enabled, scopes))
        assertNull(account("b").shareScopes)
    }

    @Test
    fun `simultaneous scope CAS writes have exactly one winner without changing another account`() {
        val old = account()
        val barrier = CyclicBarrier(2)
        Executors.newFixedThreadPool(2).use { executor ->
            val attempts = listOf(listOf("operator", "star"), listOf("star")).map { scopes ->
                executor.submit<SubAccount?> {
                    barrier.await(10, TimeUnit.SECONDS)
                    write(old, scopes)
                }
            }
            val winners = attempts.mapNotNull { it.get(10, TimeUnit.SECONDS) }
            assertEquals(1, winners.size)
            assertEquals(winners.single().shareScopes, template.findOne(owner("a"), SubAccount::class.java)!!.shareScopes)
            assertEquals("old-b", template.findOne(owner("b"), SubAccount::class.java)!!.shareToken)
        }
    }

    @Test
    fun `scope CAS rejects stale scopes even when token is unchanged`() {
        val old = account()
        val enabled = write(old, listOf("operator", "star"))!!
        assertEquals(listOf("operator", "star"), enabled.shareScopes)
        assertNull(write(old, emptyList(), null))
        assertNull(write(enabled.copy(userId = "other"), emptyList(), null))
        val starOnly = write(enabled, listOf("star"))!!
        assertEquals(listOf("star"), starOnly.shareScopes)
        val again = write(starOnly, enabled.shareScopes!!)!!
        assertNull(write(enabled, emptyList(), null))
        val revoked = write(again, emptyList(), null)!!
        assertNull(account().shareToken)
        assertEquals(4L, revoked.shareRevision)
        assertNull(write(revoked, listOf("operator"), "old-a"))
        template.remove(owner("a"), SubAccount::class.java)
        assertNull(write(revoked, listOf("star"), "late"))
    }

    @Test
    fun `late share mutation preserves current game name and recruitment fence`() {
        val old = template.findOne(owner("a"), SubAccount::class.java)!!
        template.updateFirst(
            owner("a"),
            Update().set("game", "如鸢").set("name", "Renamed").set("recruitmentFence", 7L),
            SubAccount::class.java,
        )
        assertNull(write(old, listOf("operator"), "new-a"))
        val updated = write(account(), listOf("operator"), "new-a")!!
        assertEquals("如鸢", updated.game)
        assertEquals("Renamed", updated.name)
        assertEquals(7L, updated.recruitmentFence)
        assertEquals(old.id, updated.id)
        assertEquals(old.createdAt, updated.createdAt)
        assertEquals(now, updated.updatedAt)
        assertEquals("new-a", updated.shareToken)
        assertEquals("old-b", template.findOne(owner("b"), SubAccount::class.java)!!.shareToken)
    }

    @Test
    fun `share CAS is owner scoped and cannot upsert a deleted account`() {
        val old = account()
        assertNull(write(old.copy(userId = "foreign"), listOf("operator"), "foreign-code"))
        val winner = write(old, listOf("operator"), "winner")!!
        assertNull(write(old, listOf("operator"), "stale"))
        assertEquals("winner", account().shareToken)
        template.remove(owner("a"), SubAccount::class.java)
        assertNull(write(winner, listOf("operator"), "late"))
        assertNull(write(winner.copy(shareToken = null), listOf("operator"), "late-create"))
        assertFalse(template.exists(owner("a"), SubAccount::class.java))
        assertEquals("old-b", account("b").shareToken)
    }

    @Test
    fun `game and sharing share one revision even after a round trip`() {
        val revoked = write(account(), emptyList(), null)!!
        assertEquals(true, repository.changeGame(revoked, "A", "如鸢", now))
        assertNull(write(revoked, listOf("operator"), "concurrent"))
        assertEquals(true, repository.changeGame(account(), "A", "代号鸢", now.plusSeconds(1)))
        assertNull(write(revoked, listOf("operator"), "late"))
        val before = account()
        assertNotNull(write(before, listOf("operator"), "fresh"))
        assertFalse(repository.changeGame(before, "A", "如鸢", now.plusSeconds(2)))
    }

    @Test
    fun `revoking multiple accounts removes the sparse unique token field instead of indexing null`() {
        assertNotNull(write(account(), emptyList(), null))
        assertNotNull(write(account("b"), emptyList(), null))
        assertNull(template.findOne(owner("a"), SubAccount::class.java)!!.shareToken)
        assertNull(template.findOne(owner("b"), SubAccount::class.java)!!.shareToken)
        assertEquals(
            0L,
            template.getCollection("sub_accounts").countDocuments(org.bson.Document("shareToken", org.bson.Document("\$exists", true))),
        )
        assertNotNull(write(account(), listOf("operator"), "restored-a"))
    }
}

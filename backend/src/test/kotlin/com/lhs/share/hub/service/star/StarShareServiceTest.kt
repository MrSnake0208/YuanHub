package com.lhs.share.hub.service.star

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.StarStateBag
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.repository.entity.StarStateExperience
import com.lhs.share.hub.repository.entity.StarStatePlanTarget
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.operator.OperatorApiException
import com.lhs.share.hub.service.sharing.ShareIdentity
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.ShareVersions
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.time.Instant

class StarShareServiceTest {
    @Test
    fun `tag permission is never advertised as a third share view`() {
        every { accounts.findByShareToken(code) } returns account.copy(shareScopes = listOf("operator", "operator_tags", "star"))
        every { states.findByUserIdAndAccountId("owner", "a") } returns null
        assertEquals(listOf("operator", "star"), service.view(code).availableViews)
    }

    private val accounts = mockk<SubAccountRepository>()
    private val states = mockk<StarStateCurrentRepository>()
    private val code = "550e8400-e29b-41d4-a716-446655440000"
    private val features = FeatureSettings.resolve(emptyMap())
    private val identity = mockk<ShareIdentity>()
    private val service = StarShareService(
        SharePolicy(accounts, features, ShareStateStore(features, null), identity, ShareVersions(ShareProperties(), features)),
        states,
    )

    init {
        every { accounts.isRetiredShare(any()) } returns false
        every { identity.activeOwner("owner") } returns true
    }

    private val account =
        SubAccount(userId = "owner", accountId = "a", name = "Private name", game = "如鸢", shareToken = code, shareScopes = listOf("star"))
    private fun state(generation: Long, level: Int) = StarStateCurrent(
        userId = "owner", accountId = "a", generation = generation,
        revision = generation + 5,
        inventory = listOf(
            StarStateEntry("private-1", "main", "字典外名称", "purple", level),
            StarStateEntry("private-2", "main", "字典外名称", "purple", level),
        ),
        planTargets = listOf(
            StarStatePlanTarget("private-1", 60),
        ),
        experience = StarStateExperience(999), bag = StarStateBag(2, 100), updatedAt = Instant.EPOCH.plusSeconds(generation),
    )

    @Test
    fun `same code reads latest generation and preserves duplicates with exact public fields`() {
        every { accounts.findByShareToken(code) } returns account
        every { states.findByUserIdAndAccountId("owner", "a") } returnsMany listOf(state(1, 10), state(2, 20))
        assertEquals(10, service.view(code).inventory.first().level)
        val latest = service.view(code)
        assertEquals(2, latest.inventory.size)
        assertEquals(20, latest.inventory.last().level)
        assertTrue(latest.inventory.all { it.name == "未收录星石" })
        assertEquals(Instant.EPOCH.plusSeconds(2), latest.updatedAt)
        val json = jacksonObjectMapper().registerModule(
            JavaTimeModule(),
        ).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE).valueToTree<com.fasterxml.jackson.databind.JsonNode>(latest)
        assertEquals(
            setOf("game", "available_views", "has_state", "updated_at", "inventory", "bag", "experience"),
            json.fieldNames().asSequence().toSet(),
        )
        json["inventory"].forEach {
            assertEquals(setOf("kind", "name", "quality", "level", "breakthrough_stage"), it.fieldNames().asSequence().toSet())
        }
        assertFalse(json.toString().contains("private"))
        assertFalse(json.toString().contains("字典外名称"))
        assertFalse(json.toString().contains(code))
        verify(exactly = 2) { states.findByUserIdAndAccountId("owner", "a") }
    }

    @Test
    fun `missing document differs from a saved empty inventory`() {
        every { accounts.findByShareToken(code) } returns account
        every { states.findByUserIdAndAccountId("owner", "a") } returnsMany
            listOf(null, state(1, 10).copy(inventory = emptyList(), planTargets = emptyList()))
        val missing = service.view(code)
        assertFalse(missing.hasState)
        assertNull(missing.updatedAt)
        val empty = service.view(code)
        assertTrue(empty.hasState)
        assertTrue(empty.inventory.isEmpty())
        assertNotNull(empty.updatedAt)
    }

    @Test
    fun `invalid revoked and unauthorized codes never query private state`() {
        every { accounts.findByShareToken(code) } returns null
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
        every { accounts.findByShareToken(code) } returns account.copy(shareScopes = null)
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view("bad") }.code)
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
        verify(exactly = 0) { states.findByUserIdAndAccountId(any(), any()) }
    }

    @Test
    fun `database errors propagate instead of pretending the bag is empty`() {
        every { accounts.findByShareToken(code) } returns account
        every { states.findByUserIdAndAccountId("owner", "a") } throws IllegalStateException("database unavailable")
        assertThrows(IllegalStateException::class.java) { service.view(code) }
    }

    @Test
    fun `only catalog stones and valid levels survive while summaries are never inferred`() {
        every { accounts.findByShareToken(code) } returns account
        every { states.findByUserIdAndAccountId("owner", "a") } returns state(1, 10).copy(
            inventory = listOf(
                StarStateEntry("first", "main", "天府", "white", 30, 99),
                StarStateEntry("other", "support", "解神", "green", 40),
                StarStateEntry("wrong", "main", "解神", "orange", 60),
                StarStateEntry("high", "main", "天府", "white", 31),
                StarStateEntry("invalid", "main", "天府", "red", 20),
                StarStateEntry("unknown", "other", "天府", "orange", 20),
            ),
            bag = StarStateBag(10, 2),
            experience = StarStateExperience(-1, 0, 1),
        )
        val result = service.view(code)
        assertEquals(listOf("天府", "解神", "未收录星石"), result.inventory.map { it.name })
        assertNull(result.inventory.first().breakthroughStage)
        assertNull(result.bag)
        assertNull(result.experience?.orange)
        assertEquals(0, result.experience?.purple)
    }

    @Test
    fun `owner and game boundaries are rechecked before returning state`() {
        every { accounts.findByShareToken(code) } returns account
        every { states.findByUserIdAndAccountId("owner", "a") } returnsMany listOf(
            state(1, 10).copy(accountId = "another"),
            state(1, 10).copy(shareGameSince = Instant.EPOCH),
            state(1, 10),
        )
        repeat(2) {
            assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
        }
        every { identity.activeOwner("owner") } returnsMany listOf(true, false)
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
    }
}

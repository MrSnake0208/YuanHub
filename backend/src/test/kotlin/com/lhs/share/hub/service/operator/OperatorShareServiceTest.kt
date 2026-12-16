package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.feature.ShareStateStore
import com.lhs.share.hub.controller.operator.response.OperatorPanelResponse
import com.lhs.share.hub.controller.operator.response.OperatorShareStarStone
import com.lhs.share.hub.repository.OperatorAnnotationRepository
import com.lhs.share.hub.repository.OperatorCurrentRepository
import com.lhs.share.hub.repository.OperatorOrganizationRepository
import com.lhs.share.hub.repository.StarLoadoutCurrentRepository
import com.lhs.share.hub.repository.StarStateCurrentRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorAnnotation
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.OperatorCombatDisplayMode
import com.lhs.share.hub.repository.entity.OperatorCombatStats
import com.lhs.share.hub.repository.entity.OperatorCurrent
import com.lhs.share.hub.repository.entity.OperatorDisc
import com.lhs.share.hub.repository.entity.OperatorDiscCatalog
import com.lhs.share.hub.repository.entity.OperatorDiscLoadout
import com.lhs.share.hub.repository.entity.OperatorEntry
import com.lhs.share.hub.repository.entity.OperatorHuaji
import com.lhs.share.hub.repository.entity.OperatorOddityValue
import com.lhs.share.hub.repository.entity.OperatorOrganization
import com.lhs.share.hub.repository.entity.OperatorStarStone
import com.lhs.share.hub.repository.entity.StarLoadoutCurrent
import com.lhs.share.hub.repository.entity.StarLoadoutSlots
import com.lhs.share.hub.repository.entity.StarOperatorLoadout
import com.lhs.share.hub.repository.entity.StarStateBag
import com.lhs.share.hub.repository.entity.StarStateCurrent
import com.lhs.share.hub.repository.entity.StarStateEntry
import com.lhs.share.hub.repository.entity.StarStateExperience
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.operator.OperatorShareService.Change
import com.lhs.share.hub.service.sharing.ShareIdentity
import com.lhs.share.hub.service.sharing.SharePolicy
import com.lhs.share.hub.service.sharing.ShareVersions
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import java.time.Instant
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.ValueSource
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus

class OperatorShareServiceTest {
    private val accountRepository = mockk<SubAccountRepository>()
    private val currents = mockk<OperatorCurrentRepository>()
    private val catalogService = mockk<OperatorCatalogService>()
    private val annotationRepository = mockk<OperatorAnnotationRepository>(relaxed = true)
    private val organizations = mockk<OperatorOrganizationRepository>()
    private val panels = mockk<OperatorPanelService>(relaxed = true)
    private val starLoadouts = mockk<StarLoadoutCurrentRepository>(relaxed = true)
    private val starStates = mockk<StarStateCurrentRepository>()
    private val code = "550e8400-e29b-41d4-a716-446655440000"
    private val otherCode = "550e8400-e29b-41d4-a716-446655440001"
    private val identity = mockk<ShareIdentity>(relaxUnitFun = true)
    private val projection = OperatorShareProjection(
        currents, catalogService, annotationRepository, organizations, panels, starLoadouts, starStates, jacksonObjectMapper(),
    )
    private val service = shares("full")
    private val accounts = mutableMapOf("acc1" to account(code))
    private val enable = Change.Scope("operator", true, acknowledged = true)

    private fun shares(mode: String): OperatorShareService {
        val features = FeatureSettings.resolve(mapOf("YUANHUB_FEATURE_ONLINE_SHARE" to mode))
        val policy = SharePolicy(
            accountRepository, features, ShareStateStore(features, null), identity, ShareVersions(ShareProperties(), features),
        )
        return OperatorShareService(accountRepository, policy, projection)
    }

    init {
        every { identity.activeOwner("u1") } returns true
        every { identity.validSession("viewer") } returns true
        every { accountRepository.isRetiredShare(any()) } returns false
        every { accountRepository.findByUserIdAndAccountId("u1", any()) } answers { accounts[secondArg<String>()] }
        every { accountRepository.findByShareToken(any()) } answers {
            val token = firstArg<String>()
            accounts.values.singleOrNull { it.shareToken == token }
        }
        every { accountRepository.compareAndSetShare(any(), any(), any()) } answers {
            val original = firstArg<SubAccount>()
            val next = secondArg<SubAccount>()
            if (accounts.replace(original.accountId, original, next)) next else null
        }
        every { starLoadouts.findByUserIdAndAccountId(any(), any()) } returns null
        every { panels.forShare(any(), any(), any(), any(), any()) } returns emptyMap()
        every { catalogService.catalogReadOnly() } returns emptyList()
        every { currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc(any(), any()) } returns emptyList()
    }

    private fun catalog(id: String) = OperatorCatalogEntity(
        operatorId = id, name = id, rarity = 5, prof = emptyList(), subProf = emptyList(), games = listOf("代号鸢"),
        discs = listOf(OperatorDiscCatalog("技能增伤", "增伤", "金", "标准说明", aliases = listOf("旧称"))),
        starStones = emptyList(), catalogVersion = "2026-09-03",
    )

    private fun prepareRows(entries: Map<String, OperatorEntry>) {
        every { catalogService.catalogReadOnly() } returns entries.keys.map(::catalog)
        every { currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc("u1", "acc1") } returns listOf(
            OperatorCurrent(userId = "u1", accountId = "acc1", game = "代号鸢", entries = entries, updatedAt = Instant.EPOCH),
        )
    }

    private fun change(command: Change, id: String = "acc1") =
        service.change("u1", id, service.settings("u1", id).version, command)

    @AfterEach
    fun `sharing never replaces or upserts the account document`() {
        verify(exactly = 0) { accountRepository.save(any()) }
    }

    @ParameterizedTest
    @ValueSource(booleans = [false, true])
    fun `public tags require consent and expose only shared members with no private classification`(enabled: Boolean) {
        accounts["acc1"] = account(code).copy(shareScopes = listOf("operator", "operator_tags"))
        prepareRows(mapOf("owned" to entry(3), "unowned" to entry(0)))
        val organization = OperatorOrganization(
            "private", "u1", "acc1",
            """{"pinned_ids":["private"],"status_order":["skip"],"tags":[
              {"id":"main","name":"主力","operator_ids":["owned","unowned","absent"]},
              {"id":"hidden","name":"私人空标签","operator_ids":["unowned"]},
              {"id":"unsafe","name":"secret=value","operator_ids":["owned"]}
            ]}""",
            9, Instant.EPOCH,
        )
        every { organizations.findByUserIdAndAccountId("u1", "acc1") } returns organization
        assertTrue(service.view(code).tags.isEmpty())
        verify(exactly = 0) { organizations.findByUserIdAndAccountId(any(), any()) }
        if (enabled) {
            val version = service.settings("u1", "acc1").version
            val preview = service.preview("u1", "acc1", version)
            assertEquals("主力", preview.tags.single().name)
            assertEquals("1", preview.tags.single().id)
            assertEquals(listOf("owned"), preview.tags.single().operatorIds)
            val confirmed = service.change("u1", "acc1", version, Change.ConfirmContent(preview.preview))
            assertTrue(confirmed.customConfirmed)
        }
        val view = service.view(code, "viewer")
        assertEquals(setOf("owned"), view.entries.keys)
        assertEquals(if (enabled) 1 else 0, view.tags.size)
        assertEquals(view.tags, service.view(code).tags)
        val json = jacksonObjectMapper().registerModule(JavaTimeModule())
            .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE).valueToTree<com.fasterxml.jackson.databind.JsonNode>(view)
        assertEquals(setOf("game", "catalog_version", "updated_at", "entries", "tags", "available_views"), json.fieldNames().asSequence().toSet())
        assertEquals(listOf("operator"), view.availableViews)
        assertTrue("private" !in json.toString() && "hidden" !in json.toString() && "secret" !in json.toString())
        if (enabled) {
            assertEquals(setOf("id", "name", "operator_ids"), json.path("tags")[0].fieldNames().asSequence().toSet())
            assertTrue(shares("structured").view(code).tags.isEmpty())
            every { organizations.findByUserIdAndAccountId("u1", "acc1") } returns organization.copy(revision = 10)
            assertTrue(service.view(code).tags.isEmpty())
        }
        verify(exactly = if (enabled) 1 else 0) { accountRepository.compareAndSetShare(any(), any(), any()) }
        verify(exactly = 0) { organizations.save(any()) }
    }

    @Test
    fun `create is idempotent and regenerate replaces the old code`() {
        accounts["acc1"] = account()
        assertEquals("share_refresh_required", assertThrows(OperatorApiException::class.java) { service.create("u1", "acc1") }.code)
        val created = change(enable)
        assertTrue(created.active)
        assertTrue(created.shareCode!!.matches(Regex("[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")))
        val reused = change(enable)
        val regenerated = change(Change.Rotate)
        assertEquals(created.shareCode, reused.shareCode)
        assertNotEquals(created.shareCode, regenerated.shareCode)
        verify(exactly = 2) { accountRepository.compareAndSetShare(any(), any(), any()) }
    }

    @Test
    fun `revoke is idempotent and account ownership is enforced`() {
        val revoked = change(Change.Revoke)
        assertEquals(false, revoked.active)
        assertEquals(null, revoked.shareCode)
        assertEquals(revoked, change(Change.Revoke))
        verify(exactly = 1) { accountRepository.compareAndSetShare(any(), any(), any()) }
        every { accountRepository.findByUserIdAndAccountId("u1", "other") } returns account(code, "other").copy(userId = "other")
        for (id in listOf("missing", "other")) {
            val error = assertThrows(OperatorApiException::class.java) { service.get("u1", id) }
            assertEquals(HttpStatus.NOT_FOUND, error.status)
            assertEquals("account_not_found", error.code)
        }
    }

    @ParameterizedTest
    @ValueSource(strings = ["active", "graduated", "skip", "discarded"])
    fun `public view filters un recruited entries and omits private current fields`(state: String) {
        val panel = OperatorPanelResponse("calculated", 123, 456, ruleVersion = "synthetic")
        every { panels.forShare("代号鸢", any(), any(), null, null) } returns mapOf("recruited" to panel)
        every { annotationRepository.findAllByUserIdAndAccountIdOrderByOperatorIdAsc("u1", "acc1") } returns listOf(
            OperatorAnnotation(userId = "u1", accountId = "acc1", operatorId = "recruited", growthState = state),
        )
        prepareRows(mapOf("unrecruited" to entry(0), "recruited" to entry(27)))
        val view = service.view(code, "viewer")

        assertEquals("代号鸢", view.game)
        assertEquals("2026-09-03", view.catalogVersion)
        assertEquals(setOf("recruited"), view.entries.keys)
        assertEquals(27, view.entries.getValue("recruited").starLevel)
        assertEquals(9, view.entries.getValue("recruited").levelBreakthroughStage)
        assertEquals(if (state == "discarded") "active" else state, view.entries.getValue("recruited").growthState)
        assertEquals(123L, view.entries.getValue("recruited").displayPanel.attack)
        assertEquals(28704L, view.entries.getValue("recruited").displayPanel.hp)
        verify(exactly = 1) { panels.forShare("代号鸢", any(), match { it.keys == setOf("recruited") }, null, null) }
        val json = jacksonObjectMapper()
            .registerModule(JavaTimeModule())
            .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
            .writeValueAsString(view)
        val values = jacksonObjectMapper().readTree(json).path("entries").path("recruited").path("combat_stats").path("oddities")
        val sharedLoadout = jacksonObjectMapper().readTree(json).path("entries").path("recruited").path("disc_loadouts")[0]
        assertEquals("技能增伤", sharedLoadout.path("discs")[0].path("ot_name").asText())
        assertTrue(!sharedLoadout.has("target_discs"))
        assertEquals("reroll", sharedLoadout.path("status").asText())
        assertTrue("仅自己可见" !in json)
        assertEquals(0.5, values.path("special").path("current").doubleValue())
        assertTrue(values.path("attack").path("current").isIntegralNumber)
        listOf(
            "user_id",
            "account_id",
            "revision",
            "listed_baseline_at",
            "source",
            "observed_at",
            "combat_input_signature",
            "display_mode",
            "potential_extra",
            "kizunas",
            "source_id",
            "panel",
            "manual_attack",
            "manual_hp",
            "observed_attack",
            "observed_hp",
            "attack_source",
            "hp_source",
            "rule_version",
            "target_discs",
            "assumed_fields",
        ).forEach { field -> assertTrue("\"$field\":" !in json, "$field must stay private") }
        verify { currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc("u1", "acc1") }
    }

    @ParameterizedTest
    @ValueSource(longs = [7, 8])
    fun `operator only links expose equipped slots from the same account and generation`(inventoryGeneration: Long) {
        every { accountRepository.findByShareToken(code) } returns account(code).copy(shareScopes = listOf("operator"))
        val rows = mapOf("equipped" to entry(3), "cleared" to entry(3), "legacy" to entry(3), "unowned" to entry(0))
        prepareRows(rows)
        every { starLoadouts.findByUserIdAndAccountId("u1", "acc1") } returns StarLoadoutCurrent(
            userId = "u1",
            accountId = "acc1",
            generation = 7,
            loadouts = listOf(
                StarOperatorLoadout(
                    "equipped",
                    StarLoadoutSlots(main2 = "private-main", main3 = "missing", support1 = "wrong-kind", support2 = "private-support"),
                ),
                StarOperatorLoadout("cleared", StarLoadoutSlots()),
                StarOperatorLoadout("unowned", StarLoadoutSlots(main1 = "private-unowned")),
            ),
        )
        every { starStates.findByUserIdAndAccountId("u1", "acc1") } returns StarStateCurrent(
            userId = "u1",
            accountId = "acc1",
            generation = inventoryGeneration,
            revision = 1,
            inventory = listOf(
                StarStateEntry("private-main", "main", "天府", "orange", 30),
                StarStateEntry("private-support", "support", "解神", "purple", 20),
                StarStateEntry("wrong-kind", "main", "Wrong kind", "orange", 60),
                StarStateEntry("private-unowned", "main", "Unowned operator stone", "orange", 50),
                StarStateEntry("private-unequipped", "main", "Unequipped stone", "orange", 60),
            ),
            planTargets = emptyList(),
            experience = StarStateExperience(),
            bag = StarStateBag(),
            updatedAt = Instant.EPOCH,
        )

        val view = service.view(code)
        val expected = if (inventoryGeneration == 7L) {
            listOf(OperatorShareStarStone("天府", "main2", 30), OperatorShareStarStone("解神", "assist2", 20))
        } else {
            emptyList()
        }
        assertEquals(expected, view.entries.getValue("equipped").starStones)
        assertTrue(view.entries.getValue("cleared").starStones.isEmpty())
        assertEquals(listOf(OperatorShareStarStone(null, "main1", 60)), view.entries.getValue("legacy").starStones)
        assertEquals(setOf("equipped", "cleared", "legacy"), view.entries.keys)
        val mapper = jacksonObjectMapper().registerModule(JavaTimeModule()).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
        val json = mapper.valueToTree<com.fasterxml.jackson.databind.JsonNode>(view)
        json.path("entries").path("equipped").path("star_stones").forEach { stone ->
            assertEquals(setOf("name", "type", "level"), stone.fieldNames().asSequence().toSet())
        }
        assertTrue("Unequipped stone" !in json.toString())
        assertTrue("Unowned operator stone" !in json.toString())
        verify(exactly = 1) { starLoadouts.findByUserIdAndAccountId(any(), any()) }
        verify(exactly = 1) { starStates.findByUserIdAndAccountId("u1", "acc1") }
        verify(exactly = 1) { starStates.findByUserIdAndAccountId(any(), any()) }
    }

    @Test
    fun `public view returns an empty response without current data`() {

        val view = service.view(code, "viewer")

        assertTrue(view.entries.isEmpty())
        assertEquals(null, view.updatedAt)
    }

    @ParameterizedTest
    @ValueSource(booleans = [false, true])
    fun `shared display honors account and per stat preferences without altering original values`(enabled: Boolean) {
        every { accountRepository.findByShareToken(code) } returns account(code).copy(operatorPanelAutoFill = enabled)
        val manual = OperatorCombatStats(manualAttack = 9000, manualHp = 30000, observedStatus = "stale")
        val rows = mapOf(
            "manual" to entry(3).copy(combatStats = manual),
            "incomplete" to entry(3).copy(combatStats = manual.copy(displayMode = OperatorCombatDisplayMode("auto", "auto"))),
            "partial" to entry(3).copy(combatStats = OperatorCombatStats(manualHp = 30000)),
            "observed" to entry(3).copy(combatStats = OperatorCombatStats(observedAttack = 8000, observedHp = 20000)),
            "auto" to entry(3).copy(combatStats = manual.copy(displayMode = OperatorCombatDisplayMode("auto", "manual"))),
            "unavailable" to entry(3).copy(combatStats = manual.copy(displayMode = OperatorCombatDisplayMode("auto", "auto"))),
            "empty_manual" to entry(3).copy(combatStats = OperatorCombatStats(displayMode = OperatorCombatDisplayMode("manual", "manual"))),
        )
        prepareRows(rows)
        every { panels.forShare("代号鸢", any(), any(), null, null) } returns rows.mapValues { (id, _) ->
            when (id) {
                "unavailable" -> OperatorPanelResponse("incomplete")
                "incomplete" -> OperatorPanelResponse("calculated", 100, null)
                else -> OperatorPanelResponse("calculated", 1000, 2000)
            }
        }
        val entries = service.view(code, "viewer").entries
        fun values(id: String) = entries.getValue(id).displayPanel.let { it.attack to it.hp }
        assertEquals(9000L to 30000L, values("manual"))
        assertEquals((if (enabled) 1000L else null) to 30000L, values("partial"))
        assertEquals(8000L to 20000L, values("observed"))
        assertEquals(1000L to 30000L, values("auto"))
        assertEquals(9000L to 30000L, values("unavailable"))
        assertEquals(9000L to 30000L, values("incomplete"))
        assertEquals(null to null, values("empty_manual"))
        assertEquals(9000L, rows.getValue("auto").combatStats!!.manualAttack)
        assertEquals("stale", rows.getValue("manual").combatStats!!.observedStatus)
        val anonymous = service.view(code).entries
        assertEquals(null, anonymous.getValue("partial").displayPanel.attack)
        assertEquals(9000L, anonymous.getValue("auto").displayPanel.attack)
        every { identity.validSession("viewer") } returns false
        assertEquals(anonymous, service.view(code, "viewer").entries)
        verify(exactly = 1) { panels.forShare("代号鸢", any(), any(), null, null) }
        verify(exactly = 0) { accountRepository.updateOperatorPanelAutoFill(any(), any(), any()) }
    }

    @Test
    fun `invalid public code has one stable error and never exposes account data`() {
        assertThrows(FeatureDisabledException::class.java) { shares("disabled").view(code) }
        val error = assertThrows(OperatorApiException::class.java) { service.view("bad") }
        assertEquals(HttpStatus.NOT_FOUND, error.status)
        assertEquals("share_not_found", error.code)
        verify(exactly = 0) { accountRepository.findByShareToken(any()) }
        every { identity.activeOwner("u1") } returns false
        assertEquals(error.code, assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
        verify(exactly = 0) { currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc(any(), any()) }
        verify(exactly = 0) { panels.forShare(any(), any(), any(), any(), any()) }
        verify(exactly = 0) { starLoadouts.findByUserIdAndAccountId(any(), any()) }
        verify(exactly = 0) { starStates.findByUserIdAndAccountId(any(), any()) }
    }

    @Test
    fun `revoked viewer or owner at recheck cannot receive an enhanced response`() {
        prepareRows(mapOf("owned" to entry(3)))
        every { identity.validSession("viewer") } returnsMany listOf(true, false)
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code, "viewer") }.code)
        every { identity.activeOwner("u1") } returnsMany listOf(true, false)
        assertEquals("share_not_found", assertThrows(OperatorApiException::class.java) { service.view(code) }.code)
    }

    @Test
    fun `share code collisions stop after a bounded number of attempts`() {
        accounts["acc1"] = account()
        every { accountRepository.compareAndSetShare(any(), any(), any()) } throws DuplicateKeyException("collision")
        val error = assertThrows(OperatorApiException::class.java) { change(enable) }
        assertEquals(HttpStatus.CONFLICT, error.status)
        assertEquals("share_code_generation_failed", error.code)
        verify(exactly = 3) { accountRepository.compareAndSetShare(any(), any(), any()) }
    }

    @Test
    fun `regenerate and revoke invalidate codes without crossing accounts`() {
        accounts["acc1"] = account()
        accounts["acc2"] = account(otherCode, "acc2")
        val oldCode = change(enable).shareCode!!
        val newCode = change(Change.Rotate).shareCode!!
        assertNotEquals(oldCode, newCode)
        assertNotEquals(newCode, otherCode)
        assertThrows(OperatorApiException::class.java) { service.view(oldCode) }
        service.view(otherCode)
        verify { currents.findByUserIdAndAccountIdOrderByUpdatedAtDesc("u1", "acc2") }
        change(Change.Revoke, "acc2")
        assertThrows(OperatorApiException::class.java) { service.view(otherCode) }
        service.view(newCode)
    }

    @Test
    fun `concurrent create regenerate and stale revoke cannot overwrite the atomic winner`() {
        for (command in listOf(enable, Change.Rotate, Change.Revoke)) {
            accounts["acc1"] = if (command == enable) account() else account(code)
            val winner = account(otherCode)
            every { accountRepository.compareAndSetShare(any(), any(), any()) } answers {
                accounts["acc1"] = winner
                null
            }
            val error = assertThrows(OperatorApiException::class.java) { change(command) }
            assertEquals(HttpStatus.CONFLICT, error.status)
            assertEquals("share_code_changed", error.code)
            assertEquals(winner, accounts["acc1"])
            verify(exactly = 0) { accountRepository.compareAndSetShare(winner, any(), any()) }
        }
        verify(exactly = 3) { accountRepository.compareAndSetShare(any(), any(), any()) }
    }

    @Test
    fun `already revoked winner rejects stale command and fresh repeat is idempotent`() {
        every { accountRepository.compareAndSetShare(any(), any(), any()) } answers {
            accounts["acc1"] = account()
            null
        }
        val error = assertThrows(OperatorApiException::class.java) { change(Change.Revoke) }
        assertEquals("share_code_changed", error.code)
        assertEquals(false, change(Change.Revoke).active)
        verify(exactly = 1) { accountRepository.compareAndSetShare(any(), any(), any()) }
    }

    @Test
    fun `late share create regenerate and revoke cannot revive deleted accounts`() {
        every { accountRepository.compareAndSetShare(any(), any(), any()) } answers {
            accounts.remove("acc1")
            null
        }
        for (command in listOf(enable, Change.Rotate, Change.Revoke)) {
            accounts["acc1"] = if (command == enable) account() else account(code)
            val deleted = assertThrows(OperatorApiException::class.java) { change(command) }
            assertEquals("account_not_found", deleted.code)
        }
        verify(exactly = 3) { accountRepository.compareAndSetShare(any(), any(), any()) }
    }

    private fun account(shareToken: String? = null, accountId: String = "acc1") = SubAccount(
        id = "mongo-$accountId",
        userId = "u1",
        accountId = accountId,
        name = "大号",
        game = "代号鸢",
        shareToken = shareToken,
    )

    @ParameterizedTest
    @ValueSource(strings = ["unmarked", "perfect", "reroll"])
    fun `public disc states preserve manual marks and legacy defaults without exposing targets`(discStatus: String) {
        val current = entry(27)
        prepareRows(
            mapOf(
                "owned" to current.copy(
                    discLoadouts = listOf(
                        current.discLoadouts.first().copy(
                            status = discStatus,
                            discs = listOf(OperatorDisc("旧称", desp = "仅自己可见"), OperatorDisc("技能增伤"), OperatorDisc("仅自己可见")),
                        ),
                        OperatorDiscLoadout("disc_2", "旧命盘", emptyList()),
                    ),
                ),
            ),
        )
        val mapper = jacksonObjectMapper().registerModule(JavaTimeModule())
            .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
        val json = mapper.valueToTree<com.fasterxml.jackson.databind.JsonNode>(service.view(code))
        val loadouts = json.path("entries").path("owned").path("disc_loadouts")
        assertEquals("1", loadouts[0].path("id").asText())
        assertEquals("配置 1", loadouts[0].path("name").asText())
        assertEquals(1, loadouts[0].path("discs").size())
        assertEquals("标准说明", loadouts[0].path("discs")[0].path("desp").asText())
        assertEquals(discStatus, loadouts[0].path("status").asText())
        assertEquals("unmarked", loadouts[1].path("status").asText())
        loadouts.forEach { loadout ->
            assertEquals(setOf("id", "name", "discs", "status"), loadout.fieldNames().asSequence().toSet())
        }
        assertTrue("仅自己可见" !in json.toString())
    }

    @Test
    fun `catalog game ownership and numeric limits cannot be bypassed by stored fields`() {
        val stats = OperatorCombatStats(
            manualAttack = 0, observedAttack = 100, observedHp = -1,
            oddities = mapOf(
                "attack" to OperatorOddityValue(501.0),
                "hp" to OperatorOddityValue(0.5),
                "special" to OperatorOddityValue(0.55),
                "private" to OperatorOddityValue(1.0),
            ),
        )
        prepareRows(
            mapOf(
                "owned" to entry(3).copy(combatStats = stats),
                "wrong_game" to entry(3), "absent" to entry(3), "duplicate" to entry(3),
                "unowned" to entry(3).copy(huaji = OperatorHuaji(false, 1, false)),
                "high" to entry(3).copy(level = 101),
            ),
        )
        every { catalogService.catalogReadOnly() } returns listOf(
            catalog("owned"), catalog("duplicate"), catalog("duplicate"), catalog("unowned"), catalog("high"),
            catalog("wrong_game").copy(games = listOf("如鸢")),
        )
        val result = service.view(code)
        assertEquals(setOf("owned"), result.entries.keys)
        val item = result.entries.getValue("owned")
        assertTrue(item.combatStats!!.oddities.isEmpty())
        assertEquals(0L, item.displayPanel.attack)
        assertEquals(null, item.displayPanel.hp)
        val mapper = jacksonObjectMapper().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
        val json = mapper.valueToTree<com.fasterxml.jackson.databind.JsonNode>(item)
        assertEquals(setOf("attack", "hp"), json.path("display_panel").fieldNames().asSequence().toSet())
        assertTrue(json.path("display_panel").path("hp").isNull)
        assertEquals(setOf("oddities"), json.path("combat_stats").fieldNames().asSequence().toSet())
    }

    private fun entry(starLevel: Int) = OperatorEntry(
        elite = 17,
        starLevel = starLevel,
        level = 90,
        levelBreakthroughStage = 9,
        discs = listOf(OperatorDisc("技能增伤")),
        starStones = listOf(OperatorStarStone("攻击力", "main1", 60)),
        discLoadouts = listOf(
            OperatorDiscLoadout(
                "disc_1",
                "命盘一",
                listOf(OperatorDisc("技能增伤")),
                "reroll",
                listOf(OperatorDisc("仅自己可见")),
            ),
        ),
        combatStats = OperatorCombatStats(
            observedAttack = 8186,
            observedHp = 28704,
            manualAttack = null,
            manualHp = null,
            source = "scan",
            observedAt = Instant.EPOCH,
            observedStatus = "valid",
            combatInputSignature = "private-signature",
            displayMode = OperatorCombatDisplayMode("auto", "manual"),
            oddities = mapOf("attack" to OperatorOddityValue(500.0), "special" to OperatorOddityValue(0.5)),
        ),
        revision = 8,
        listedBaselineAt = Instant.EPOCH,
        updatedAt = Instant.parse("2026-09-03T08:00:00Z"),
    )
}

package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.node.ObjectNode
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.hub.repository.OperatorHeartTargetRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.OperatorHeartTarget
import com.lhs.share.hub.repository.entity.SubAccount
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.springframework.dao.DuplicateKeyException
import java.time.Instant

// 心纸统计自己的化极目标：新建、覆盖、幂等、冲突、删除恢复默认与跨账号隔离。
class OperatorHeartTargetServiceTest {
    private val mapper = jacksonObjectMapper()
    private val accounts = mockk<SubAccountRepository>()
    private val catalog = mockk<OperatorCatalogService>()
    private val repository = mockk<OperatorHeartTargetRepository>()
    private val targetData = mutableMapOf<Triple<String, String, String>, OperatorHeartTarget>()
    private var duplicateInsert = false
    private val service = OperatorHeartTargetService(accounts, catalog, repository)

    @BeforeEach
    fun setUp() {
        targetData.clear()
        duplicateInsert = false
        every { accounts.findByUserIdAndAccountId(any(), any()) } answers {
            val user = firstArg<String>()
            val account = secondArg<String>()
            if ((user == "u1" && account in setOf("a1", "a2")) || (user == "u2" && account == "a1")) {
                SubAccount(userId = user, accountId = account, name = account, game = "如鸢")
            } else {
                null
            }
        }
        every { catalog.getOperator("op1") } returns OperatorCatalogEntity(
            operatorId = "op1",
            name = "密探",
            rarity = 5,
            prof = listOf("火"),
            subProf = listOf("pojun"),
            games = listOf("如鸢"),
            discs = emptyList(),
            starStones = emptyList(),
            catalogVersion = "1",
        )
        every { catalog.getOperator(neq("op1")) } returns null
        every { repository.findByUserIdAndAccountIdAndOperatorId(any(), any(), any()) } answers {
            targetData[Triple(firstArg(), secondArg(), thirdArg())]
        }
        every { repository.findAllByUserIdAndAccountIdOrderByOperatorIdAsc(any(), any()) } answers {
            targetData.values.filter { it.userId == firstArg<String>() && it.accountId == secondArg<String>() }
                .sortedBy { it.operatorId }
        }
        every { repository.save(any()) } answers {
            if (duplicateInsert) throw DuplicateKeyException("duplicate key")
            firstArg<OperatorHeartTarget>().also { targetData[Triple(it.userId, it.accountId, it.operatorId)] = it }
        }
        every { repository.compareAndSet(any(), any(), any(), any(), any(), any(), any()) } answers {
            val key = Triple(firstArg<String>(), secondArg<String>(), thirdArg<String>())
            val current = targetData[key]
            if (current?.revision != arg<Long>(3)) {
                null
            } else {
                current.copy(
                    targetStage = arg(4),
                    awakening = arg(5),
                    revision = current.revision + 1,
                    updatedAt = arg(6),
                ).also { targetData[key] = it }
            }
        }
        every { repository.deleteIfRevision(any(), any(), any(), any()) } answers {
            val key = Triple(firstArg<String>(), secondArg<String>(), thirdArg<String>())
            if (targetData[key]?.revision == arg<Long>(3)) targetData.remove(key) != null else false
        }
        every { repository.deleteAllByUserIdAndAccountId(any(), any()) } answers {
            val user = firstArg<String>()
            val account = secondArg<String>()
            targetData.entries.removeIf { it.key.first == user && it.key.second == account }
        }
    }

    @Test
    fun `new target is created and repeating the same value stays idempotent`() {
        val created = service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        assertEquals(13, created.targetStage)
        assertFalse(created.awakening)
        assertEquals(1L, created.revision)

        // 同值重复提交不推进 revision，也不因 expected_revision 过期报冲突。
        val repeated = service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        assertEquals(created, repeated)
        assertEquals(1, targetData.size)
        assertEquals(listOf(created), service.targets("u1", "a1").items)
    }

    @Test
    fun `matching revision overwrites target stage including awakening`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        val moved = service.putTarget("u1", "a1", "op1", request("""{"target_stage":19,"awakening":false,"expected_revision":1}"""))
        assertEquals(19, moved.targetStage)
        assertEquals(2L, moved.revision)

        val awakened = service.putTarget("u1", "a1", "op1", request("""{"target_stage":25,"awakening":true,"expected_revision":2}"""))
        assertEquals(25, awakened.targetStage)
        assertTrue(awakened.awakening)
        assertEquals(3L, awakened.revision)
        assertEquals(awakened, service.targets("u1", "a1").items.single())
    }

    @Test
    fun `stale revision returns heart target revision conflict without overwriting`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        assertCode(OperatorHeartTargetService.REVISION_CONFLICT) {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":19,"awakening":false,"expected_revision":0}"""))
        }
        assertEquals(13, service.targets("u1", "a1").items.single().targetStage)
        assertEquals(1L, service.targets("u1", "a1").items.single().revision)
    }

    @Test
    fun `concurrent insert loses as revision conflict`() {
        duplicateInsert = true
        val error = assertThrows(OperatorApiException::class.java) {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        }
        assertEquals(409, error.status.value())
        assertEquals("heart_target_revision_conflict", error.code)
        assertTrue(service.targets("u1", "a1").items.isEmpty())
    }

    @Test
    fun `delete restores default and missing target with zero revision is idempotent`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":25,"awakening":true,"expected_revision":0}"""))
        service.deleteTarget("u1", "a1", "op1", 1L)
        assertTrue(service.targets("u1", "a1").items.isEmpty())

        // 没有记录时按 expected_revision=0 幂等返回，其它 revision 视为过期。
        service.deleteTarget("u1", "a1", "op1", 0L)
        assertCode(OperatorHeartTargetService.REVISION_CONFLICT) {
            service.deleteTarget("u1", "a1", "op1", 1L)
        }
        assertCode("schema_validation_failed") {
            service.deleteTarget("u1", "a1", "op1", -1L)
        }
    }

    @Test
    fun `delete with stale revision keeps the stored target`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        assertCode(OperatorHeartTargetService.REVISION_CONFLICT) {
            service.deleteTarget("u1", "a1", "op1", 0L)
        }
        assertEquals(13, service.targets("u1", "a1").items.single().targetStage)
    }

    @Test
    fun `targets are isolated between accounts and users`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        assertTrue(service.targets("u1", "a2").items.isEmpty())
        assertTrue(service.targets("u2", "a1").items.isEmpty())
        assertEquals(13, service.targets("u1", "a1").items.single().targetStage)
        assertCode("account_not_found") { service.targets("u3", "a1") }
        assertCode("account_not_found") {
            service.putTarget("u1", "a9", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        }
        assertCode("account_not_found") { service.deleteTarget("u1", "a9", "op1", 0L) }
    }

    @Test
    fun `unknown operator is rejected on every mutation`() {
        val error = assertThrows(OperatorApiException::class.java) {
            service.putTarget("u1", "a1", "op9", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        }
        assertEquals(404, error.status.value())
        assertEquals("operator_not_found", error.code)
        assertCode("operator_not_found") { service.deleteTarget("u1", "a1", "op9", 0L) }
    }

    @Test
    fun `target stage must stay inside 1 to 25 and awakening requires full star`() {
        for (stage in listOf("0", "26", "-3", "1.5", "null")) {
            assertCode("invalid_heart_target") {
                service.putTarget(
                    "u1",
                    "a1",
                    "op1",
                    request("""{"target_stage":$stage,"awakening":false,"expected_revision":0}"""),
                )
            }
        }
        assertCode("invalid_heart_target") {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":24,"awakening":true,"expected_revision":0}"""))
        }
        assertCode("invalid_heart_target") {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":25,"awakening":"true","expected_revision":0}"""))
        }
        assertTrue(service.targets("u1", "a1").items.isEmpty())
        val fullStar = service.putTarget(
            "u1",
            "a1",
            "op1",
            request("""{"target_stage":25,"awakening":true,"expected_revision":0}"""),
        )
        assertEquals(25, fullStar.targetStage)
        assertTrue(fullStar.awakening)
    }

    @Test
    fun `unknown field and illegal expected revision are rejected`() {
        assertCode("schema_validation_failed") {
            service.putTarget(
                "u1",
                "a1",
                "op1",
                request("""{"target_stage":13,"awakening":false,"expected_revision":0,"star_level":13}"""),
            )
        }
        for (revision in listOf("-1", "\"0\"", "0.5", "true")) {
            assertCode("schema_validation_failed") {
                service.putTarget(
                    "u1",
                    "a1",
                    "op1",
                    request("""{"target_stage":13,"awakening":false,"expected_revision":$revision}"""),
                )
            }
        }
        assertCode("schema_validation_failed") {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false}"""))
        }
        assertCode("invalid_heart_target") {
            service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"expected_revision":0}"""))
        }
        assertTrue(service.targets("u1", "a1").items.isEmpty())
    }

    @Test
    fun `collected targets stay ordered by operator id`() {
        service.putTarget("u1", "a1", "op1", request("""{"target_stage":13,"awakening":false,"expected_revision":0}"""))
        targetData[Triple("u1", "a1", "op2")] = OperatorHeartTarget(
            userId = "u1",
            accountId = "a1",
            operatorId = "op2",
            targetStage = 7,
            revision = 1,
            createdAt = Instant.EPOCH,
            updatedAt = Instant.EPOCH,
        )
        assertEquals(listOf("op1", "op2"), service.targets("u1", "a1").items.map { it.operatorId })
    }

    private fun request(json: String): ObjectNode = mapper.readTree(json) as ObjectNode

    private fun assertCode(code: String, block: () -> Unit) {
        val error = assertThrows(OperatorApiException::class.java) { block() }
        assertEquals(code, error.code)
    }
}

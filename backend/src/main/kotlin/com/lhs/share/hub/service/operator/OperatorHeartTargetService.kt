package com.lhs.share.hub.service.operator

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.controller.operator.response.OperatorHeartTargetListResponse
import com.lhs.share.hub.controller.operator.response.OperatorHeartTargetResponse
import com.lhs.share.hub.repository.OperatorHeartTargetRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OperatorHeartTarget
import com.lhs.share.hub.service.account.AccountEventService
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant

/**
 * 心纸统计专用的化极目标。
 *
 * 与养成规划的 growth target 分开存储：玩家可以只差心纸时单独设目标跟踪，互不影响。
 */
@Service
class OperatorHeartTargetService(
    private val accountRepository: SubAccountRepository,
    private val catalogService: OperatorCatalogService,
    private val heartTargetRepository: OperatorHeartTargetRepository,
    private val accountEvents: AccountEventService? = null,
) {
    fun targets(userId: String, accountId: String): OperatorHeartTargetListResponse {
        requireAccount(userId, accountId)
        return OperatorHeartTargetListResponse(
            accountId,
            heartTargetRepository.findAllByUserIdAndAccountIdOrderByOperatorIdAsc(userId, accountId)
                .map(OperatorHeartTargetResponse::of),
        )
    }

    fun putTarget(userId: String, accountId: String, operatorId: String, request: ObjectNode): OperatorHeartTargetResponse {
        rejectUnknown(request, ALLOWED_FIELDS)
        requireSubject(userId, accountId, operatorId)
        val expected = requiredRevision(request)
        val stage = requiredStage(request)
        val awakening = requiredAwakening(request)
        if (awakening && stage != FULL_STAR_STAGE) invalidHeartTarget("awakening target requires target_stage $FULL_STAR_STAGE")
        val current = heartTargetRepository.findByUserIdAndAccountIdAndOperatorId(userId, accountId, operatorId)
        if (current != null && current.targetStage == stage && current.awakening == awakening) {
            return OperatorHeartTargetResponse.of(current)
        }
        if ((current?.revision ?: 0L) != expected) conflict(REVISION_CONFLICT)
        val now = Instant.now()
        val saved = if (current == null) {
            try {
                heartTargetRepository.save(
                    OperatorHeartTarget(
                        id = key(userId, accountId, operatorId),
                        userId = userId,
                        accountId = accountId,
                        operatorId = operatorId,
                        targetStage = stage,
                        awakening = awakening,
                        createdAt = now,
                        updatedAt = now,
                    ),
                )
            } catch (_: DuplicateKeyException) {
                conflict(REVISION_CONFLICT)
            }
        } else {
            heartTargetRepository.compareAndSet(userId, accountId, operatorId, expected, stage, awakening, now)
                ?: conflict(REVISION_CONFLICT)
        }
        accountEvents?.publishChange(
            userId,
            accountId,
            EVENT_KIND,
            mapOf(
                "operator_id" to operatorId,
                "revision" to saved.revision,
            ),
        )
        return OperatorHeartTargetResponse.of(saved)
    }

    /** 删除目标即恢复默认推算；未设置过时按 expectedRevision=0 幂等返回。 */
    fun deleteTarget(userId: String, accountId: String, operatorId: String, expectedRevision: Long) {
        if (expectedRevision < 0) invalid("expected_revision must be a non-negative integer")
        requireSubject(userId, accountId, operatorId)
        val current = heartTargetRepository.findByUserIdAndAccountIdAndOperatorId(userId, accountId, operatorId) ?: run {
            if (expectedRevision != 0L) conflict(REVISION_CONFLICT)
            return
        }
        if (current.revision != expectedRevision) conflict(REVISION_CONFLICT)
        if (!heartTargetRepository.deleteIfRevision(userId, accountId, operatorId, expectedRevision)) {
            conflict(REVISION_CONFLICT)
        }
        accountEvents?.publishChange(userId, accountId, EVENT_KIND, mapOf("operator_id" to operatorId))
    }

    private fun requireSubject(userId: String, accountId: String, operatorId: String) {
        requireAccount(userId, accountId)
        if (catalogService.getOperator(operatorId) == null) {
            throw OperatorApiException(HttpStatus.NOT_FOUND, "operator_not_found", "Operator not found", operatorId = operatorId)
        }
    }

    private fun requireAccount(userId: String, accountId: String) = accountRepository.findByUserIdAndAccountId(userId, accountId)
        ?: throw OperatorApiException(HttpStatus.NOT_FOUND, "account_not_found", "Account not found")

    private fun requiredRevision(request: ObjectNode): Long {
        val node = request.get("expected_revision")
        if (node == null || !node.isIntegralNumber || !node.canConvertToLong() || node.longValue() < 0) {
            invalid("expected_revision must be a non-negative integer")
        }
        return node.longValue()
    }

    private fun requiredStage(request: ObjectNode): Int {
        val node = request.get("target_stage")
        if (node == null || !node.isIntegralNumber || !node.canConvertToInt() || node.intValue() !in 1..FULL_STAR_STAGE) {
            invalidHeartTarget("target_stage must be an integer in 1..$FULL_STAR_STAGE")
        }
        return node.intValue()
    }

    private fun requiredAwakening(request: ObjectNode): Boolean {
        val node: JsonNode = request.get("awakening") ?: invalidHeartTarget("awakening must be a boolean")
        if (!node.isBoolean) invalidHeartTarget("awakening must be a boolean")
        return node.booleanValue()
    }

    private fun rejectUnknown(request: ObjectNode, allowed: Set<String>) {
        request.fieldNames().forEachRemaining { if (it !in allowed) invalid("Unknown field: $it") }
    }

    private fun conflict(code: String): Nothing = throw OperatorApiException(HttpStatus.CONFLICT, code, "Revision conflict")

    private fun invalid(message: String): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    private fun invalidHeartTarget(message: String): Nothing =
        throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "invalid_heart_target", message)

    private fun key(userId: String, accountId: String, operatorId: String) = "$userId:$accountId:$operatorId"

    companion object {
        const val FULL_STAR_STAGE = 25
        const val EVENT_KIND = "operator_heart_target"
        const val REVISION_CONFLICT = "heart_target_revision_conflict"
        val ALLOWED_FIELDS = setOf("target_stage", "awakening", "expected_revision")
    }
}

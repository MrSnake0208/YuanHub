package com.lhs.share.hub.service.achievement

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.ObjectNode
import com.lhs.share.hub.controller.achievement.request.AchievementPatch
import com.lhs.share.hub.controller.achievement.request.AchievementRequestDecoder
import com.lhs.share.hub.controller.achievement.request.AchievementRequestDecoder.invalid
import com.lhs.share.hub.controller.achievement.response.AchievementEntry
import com.lhs.share.hub.repository.entity.AchievementRecord

data class AchievementScanResult(
    val accountId: String,
    val updated: Int,
    val unchanged: Int,
    val conflicts: Map<String, String>,
    val reviewRevisions: Map<String, Long>,
)

data class ScanReview(val status: String, val revision: Long)

data class AchievementScanRequest(
    val accountId: String,
    val game: String,
    val records: List<AchievementPatch>,
    val reviews: Map<String, ScanReview> = emptyMap(),
) {
    companion object {
        fun decode(body: JsonNode): AchievementScanRequest {
            AchievementRequestDecoder.objectFields(body, setOf("account_id", "game", "records"))
            val rows = body.path("records")
            if (!rows.isArray || rows.size() !in 1..AchievementRequestDecoder.MAX_IMPORT) invalid("成就数量无效")
            val reviews = mutableMapOf<String, ScanReview>()
            val patches = rows.map { row ->
                val keys = listOf("review_status", "review_revision")
                AchievementRequestDecoder.objectFields(row, setOf("achievement_id", "status", "progress") + keys)
                val patch = AchievementRequestDecoder.patch(row.deepCopy<ObjectNode>().without<ObjectNode>(keys))
                if (keys.any { row.has(it) }) {
                    val status = row.path("review_status").asText()
                    val revision = row.path("review_revision")
                    if (patch.status != "incomplete" || row.has("progress") || status !in setOf("completed", "abandoned") ||
                        !revision.isIntegralNumber || !revision.canConvertToLong() || revision.longValue() < 0
                    ) {
                        invalid("核对状态或版本无效")
                    }
                    reviews[patch.achievementId] = ScanReview(status, revision.longValue())
                }
                if ("status" !in patch.fields || patch.status == "abandoned") invalid("扫描状态无效")
                if ("progress" in patch.fields && patch.progress == null) invalid("不能清空个人进度")
                patch
            }
            if (patches.distinctBy { it.achievementId }.size != patches.size) invalid("扫描包含重复成就")
            return AchievementScanRequest(
                body.path("account_id").textValue() ?: invalid("缺少绑定账号"),
                body.path("game").textValue() ?: invalid("缺少游戏"),
                patches,
                reviews,
            )
        }
    }
}

internal fun scanFields(old: AchievementRecord?, patch: AchievementPatch, entry: AchievementEntry): AchievementPatch {
    val progress = patch.progress ?: return patch
    if (entry.target == null || progress > entry.target.toDouble() || progress < (old?.progress ?: 0.0)) {
        return patch.copy(fields = patch.fields - "progress", progress = null)
    }
    return patch
}

internal fun scanConflict(
    old: AchievementRecord?,
    patch: AchievementPatch,
    entry: AchievementEntry?,
    review: ScanReview? = null,
): String? {
    if (entry == null) return "unknown"
    if (review != null) {
        return if (old?.status == review.status && old.revision == review.revision) null else "review_changed"
    }
    val progress = patch.progress
    if (patch.status == "completed") return null
    if (progress != null && (entry.target == null || progress > entry.target.toDouble())) return "invalid_progress"
    if (old != null && old.status != patch.status && (old.status != "pending" || old.stateSource != null)) {
        return old.status
    }
    if (old?.progress != null && progress != null && progress < old.progress) return "progress_regression"
    return null
}

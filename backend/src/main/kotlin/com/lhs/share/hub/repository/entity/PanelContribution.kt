package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.index.CompoundIndexes
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("operator_panel_contribution")
data class PanelContribution(
    @Id val id: String = "campaign",
    val startsAt: Instant,
    val endsAt: Instant,
    val game: String,
    val entries: List<PanelContributionEntry>,
    val revision: Long = 1,
    val confirmations: Map<String, PanelContributionConfirmation> = emptyMap(),
    @Version val version: Long? = null,
)

data class PanelContributionEntry(
    val operatorId: String,
    val game: String,
    val preset: String,
    val targetIds: List<String> = emptyList(),
) {
    fun key() = "$game:$operatorId"
    fun key(targetId: String) = "${key()}:$targetId"
}

data class PanelContributionConfirmation(
    val at: Instant,
    val submissionId: String? = null,
    val ownerUserId: String? = null,
)

@Document("operator_panel_contribution_submission")
@CompoundIndexes(
    CompoundIndex(name = "owner_created", def = "{'ownerUserId': 1, 'createdAt': -1, '_id': -1}"),
    CompoundIndex(name = "status_created", def = "{'status': 1, 'createdAt': -1, '_id': -1}"),
)
data class PanelContributionSubmission(
    @Id val id: String,
    val ownerUserId: String,
    val entry: PanelContributionEntry,
    val operatorName: String,
    val targetId: String,
    val suggestedIds: List<String>,
    val cultivation: PanelContributionCultivation,
    val mediaIds: List<String>,
    val createdAt: Instant,
    val imageKinds: List<String> = emptyList(),
    val reusedImages: List<PanelContributionReusedImage> = emptyList(),
    val status: String = "pending",
    val adoptedIds: List<String> = emptyList(),
    val repeatedIds: List<String> = emptyList(),
    val staffRepeatedIds: List<String> = emptyList(),
    val reason: String? = null,
    val problem: PanelContributionImageMark? = null,
    val reviewedAt: Instant? = null,
    val reviewerUserId: String? = null,
    val reviewedCultivation: PanelContributionCultivation? = null,
    @Version val version: Long? = null,
    val withdrawnAt: Instant? = null,
)

data class PanelContributionReusedImage(val kind: String, val submissionId: String, val index: Int? = null)

data class PanelContributionCultivation(
    val level: Int? = null,
    val elite: Int? = null,
    val stage: Int? = null,
    val levelBreakthroughStage: Int? = null,
    val awakened: Boolean? = null,
    val oddityAttack: Int? = null,
    val oddityHp: Int? = null,
)

data class PanelContributionImageMark(val image: Int, val x: Double, val y: Double)

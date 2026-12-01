package com.lhs.share.hub.service.operator

import com.lhs.share.hub.repository.entity.PanelContributionCultivation
import com.lhs.share.hub.repository.entity.PanelContributionEntry
import com.lhs.share.hub.repository.entity.PanelContributionImageMark
import com.lhs.share.hub.repository.entity.PanelContributionReusedImage
import java.time.Instant

data class ContributionWindow(val startsAt: Instant?, val endsAt: Instant?, val serverNow: Instant)
data class ContributionProgress(val source: String, val at: Instant)
data class ContributionTargetSubmission(val targetId: String, val status: String, val suggestedIds: List<String>)
data class ContributionOperator(
    val entry: PanelContributionEntry,
    val name: String,
    val avatar: String?,
    val rarity: Int?,
    val prof: List<String>,
    val createdAt: Instant?,
    val progress: Map<String, ContributionProgress>,
    val reusableImages: List<PanelContributionReusedImage>,
    val latestSubmissions: List<ContributionTargetSubmission>,
)

data class ContributionOverview(
    val window: ContributionWindow,
    val canManage: Boolean,
    val revision: Long,
    val game: String?,
    val operators: List<ContributionOperator>,
    val mySubmissions: ContributionHistorySummary,
    val uploadMode: String,
)

data class ContributionHistorySummary(val total: Long, val pending: Long, val latestReshoot: ContributionReceipt?)

data class ContributionPage<T>(val items: List<T>, val hasMore: Boolean)
data class ContributionReceipt(
    val id: String,
    val game: String,
    val operatorId: String,
    val operatorName: String,
    val targetId: String,
    val imageCount: Int,
    val imageKinds: List<String>,
    val imageReused: List<Boolean>,
    val createdAt: Instant,
    val status: String,
    val suggestedIds: List<String>,
    val adoptedIds: List<String>,
    val repeatedIds: List<String>,
    val staffRepeatedIds: List<String>,
    val reason: String?,
    val problem: PanelContributionImageMark?,
    val reviewedAt: Instant?,
    val withdrawnAt: Instant?,
)

data class ContributionReview(
    val receipt: ContributionReceipt,
    val submitterName: String?,
    val cultivation: PanelContributionCultivation,
    val targetIds: List<String>,
    val confirmedIds: List<String>,
    val reference: OperatorPanelValues?,
)

data class ContributionConfigWrite(
    val expectedRevision: Long,
    val startsAt: Instant,
    val endsAt: Instant,
    val game: String,
    val entries: List<PanelContributionEntry>,
)

data class ContributionSubmit(
    val requestId: String,
    val game: String,
    val operatorId: String,
    val targetId: String,
    val cultivation: PanelContributionCultivation,
    val imageKinds: List<String> = emptyList(),
    val reusedImages: List<PanelContributionReusedImage> = emptyList(),
    val uploadedAssets: List<ContributionUploadedAsset> = emptyList(),
)

data class ContributionUploadRequest(
    val requestId: String,
    val game: String,
    val operatorId: String,
    val targetId: String,
    val files: List<ContributionUploadFile>,
)

data class ContributionUploadFile(val kind: String, val mime: String, val size: Long)
data class ContributionUpload(val assetId: String, val kind: String, val putUrl: String, val headers: Map<String, String>)
data class ContributionUploadedAsset(val assetId: String, val kind: String)
data class ContributionImageUrl(val url: String?, val expiresAt: Instant?)

data class ContributionReviewWrite(
    val decision: String,
    val targetIds: List<String> = emptyList(),
    val reason: String? = null,
    val problem: PanelContributionImageMark? = null,
    val cultivation: PanelContributionCultivation? = null,
)

data class ContributionOrganize(
    val game: String,
    val operatorId: String,
    val targetIds: List<String>,
    val organized: Boolean?,
)

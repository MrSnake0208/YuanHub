package com.lhs.share.hub.service.operator

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.MediaAssetRepository
import com.lhs.share.hub.repository.OperatorCatalogRepository
import com.lhs.share.hub.repository.PanelContributionRepository
import com.lhs.share.hub.repository.PanelContributionSubmissionRepository
import com.lhs.share.hub.repository.entity.MediaAsset
import com.lhs.share.hub.repository.entity.MediaKind
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import com.lhs.share.hub.repository.entity.PanelContribution
import com.lhs.share.hub.repository.entity.PanelContributionConfirmation
import com.lhs.share.hub.repository.entity.PanelContributionCultivation
import com.lhs.share.hub.repository.entity.PanelContributionEntry
import com.lhs.share.hub.repository.entity.PanelContributionReusedImage
import com.lhs.share.hub.repository.entity.PanelContributionSubmission
import com.lhs.share.hub.repository.entity.PanelRuleBundle
import com.lhs.share.hub.repository.entity.effectiveKind
import com.lhs.share.hub.service.HubUserInfoService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.media.MediaStorageService
import com.lhs.share.hub.service.recruitment.RecruitmentService
import org.slf4j.LoggerFactory
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.data.domain.PageRequest
import org.springframework.data.domain.Slice
import org.springframework.data.domain.Sort
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.query.Criteria
import org.springframework.data.mongodb.core.query.Query
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import org.springframework.web.multipart.MultipartFile
import org.springframework.web.server.ResponseStatusException
import java.nio.file.Files
import java.time.Duration
import java.time.Instant
import java.util.UUID

@Service
class PanelContributionService(
    private val campaigns: PanelContributionRepository,
    private val submissions: PanelContributionSubmissionRepository,
    private val catalogs: OperatorCatalogRepository,
    private val assets: MediaAssetRepository,
    private val media: MediaStorageService,
    private val authorization: AdminAuthorizationService,
    private val users: HubUserInfoService,
    private val rules: PanelRuleService,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
    @param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate,
) {
    fun window() = window(campaign())

    fun overview(userId: String): ContributionOverview {
        val campaign = campaign()
        val submissions = campaign?.let { summarizeSubmissions(userId, it) }
        val catalog = catalogs.findAllByOperatorIdIn(campaign?.entries.orEmpty().map { it.operatorId }.toSet())
            .associateBy { it.operatorId }
        return ContributionOverview(
            window(campaign),
            canManage(userId),
            campaign?.revision ?: 0,
            campaign?.game,
            campaign?.entries.orEmpty().map { entry ->
                val op = catalog[entry.operatorId]
                val mine = submissions?.byOperator?.get(entry.key())
                val progress = entry.targetIds.mapNotNull { target ->
                    val confirmation = campaign?.confirmations?.get(entry.key(target)) ?: return@mapNotNull null
                    target to ContributionProgress(confirmation.sourceFor(userId), confirmation.at)
                }.toMap()
                ContributionOperator(
                    entry, op?.name ?: entry.operatorId, op?.avatar, op?.rarity, op?.prof.orEmpty(), op?.createdAt, progress,
                    mine?.images?.values?.toList().orEmpty(),
                    mine?.latestByTarget?.values?.toList().orEmpty(),
                )
            },
            historySummary(userId, submissions?.latestReshoot),
        )
    }

    private fun ownedSubmissions(userId: String) = Criteria.where("ownerUserId").`is`(userId)

    private fun historySummary(userId: String, latestReshoot: ContributionReceipt?): ContributionHistorySummary {
        val type = PanelContributionSubmission::class.java
        val total = mongo.count(Query(ownedSubmissions(userId)), type)
        if (total == 0L) return ContributionHistorySummary(0, 0, null)
        val pending = mongo.count(Query(ownedSubmissions(userId).and("status").`is`("pending")), type)
        return ContributionHistorySummary(total, pending, latestReshoot)
    }

    private class OperatorSubmissions(val entry: PanelContributionEntry) {
        val latestByTarget = linkedMapOf<String, ContributionTargetSubmission>()
        val images = mutableMapOf<String, PanelContributionReusedImage>()
    }

    private data class SubmissionSummary(
        val byOperator: Map<String, OperatorSubmissions>,
        val latestReshoot: ContributionReceipt?,
    )

    private fun summarizeSubmissions(userId: String, campaign: PanelContribution): SubmissionSummary {
        val entries = campaign.entries.associate { it.key() to OperatorSubmissions(it) }
        if (entries.isEmpty()) return SubmissionSummary(entries, null)
        val query = Query(
            ownedSubmissions(userId).and("entry.game").`in`(campaign.entries.map { it.game }.toSet())
                .and("entry.operatorId").`in`(campaign.entries.map { it.operatorId }),
        ).with(RECENT_FIRST)
        val covered = mutableSetOf<String>()
        var latestReshoot: ContributionReceipt? = null
        mongo.stream(query, PanelContributionSubmission::class.java).use { rows ->
            val cursor = rows.iterator()
            while (cursor.hasNext()) {
                val row = cursor.next()
                val op = entries[row.entry.key()] ?: continue
                if (row.targetId !in op.latestByTarget) {
                    op.latestByTarget[row.targetId] = ContributionTargetSubmission(row.targetId, row.status, row.suggestedIds)
                }
                if (latestReshoot == null) {
                    val targetKey = op.entry.key(row.targetId)
                    if (covered.add(targetKey) && row.status == "reshoot" &&
                        row.targetId in op.entry.targetIds && targetKey !in campaign.confirmations
                    ) {
                        latestReshoot = receipt(row)
                    }
                    row.suggestedIds.forEach { covered += op.entry.key(it) }
                }
                if (op.images.size < IMAGE_KINDS.size) {
                    for (index in row.mediaIds.indices) {
                        val kind = row.imageKind(index)
                        if (kind in IMAGE_KINDS && kind !in op.images) {
                            op.images[kind] = PanelContributionReusedImage(kind, row.id, index)
                        }
                    }
                }
            }
        }
        return SubmissionSummary(entries, latestReshoot)
    }

    fun mySubmissions(userId: String, page: Int): ContributionPage<ContributionReceipt> {
        val rows = submissions.findByOwnerUserIdOrderByCreatedAtDescIdDesc(userId, pageRequest(page))
        return pageOf(rows, ::receipt)
    }

    fun reviews(userId: String, page: Int): ContributionPage<ContributionReview> {
        requireManager(userId)
        val rows = submissions.findByStatusOrderByCreatedAtDescIdDesc("pending", pageRequest(page))
        val bundles = rows.content.map { it.entry.game }.distinct().associateWith(rules::snapshot)
        val operators = catalogs.findAllByOperatorIdIn(rows.content.map { it.entry.operatorId }.toSet()).associateBy { it.operatorId }
        val submitters = users.getDict(rows.content.map { it.ownerUserId }.toSet())
        val progress = campaign()?.confirmations.orEmpty()
        return pageOf(rows) { row ->
            ContributionReview(
                receipt(row),
                submitters[row.ownerUserId]?.userName,
                row.cultivation,
                row.entry.targetIds,
                row.entry.targetIds.filter { row.entry.key(it) in progress },
                calculateReference(row.entry, bundles[row.entry.game], operators[row.entry.operatorId], row.cultivation),
            )
        }
    }

    fun reference(userId: String, id: String, cultivation: PanelContributionCultivation): OperatorPanelValues? {
        requireManager(userId)
        val row = submissions.findById(id).orElseThrow { ApiResultException(404, "投稿不存在") }
        validateCultivation(cultivation)
        val entry = row.entry
        return calculateReference(entry, rules.snapshot(entry.game), catalogs.findByOperatorId(entry.operatorId), cultivation)
    }

    private fun calculateReference(
        entry: PanelContributionEntry,
        bundle: PanelRuleBundle?,
        operator: OperatorCatalogEntity?,
        state: PanelContributionCultivation,
    ): OperatorPanelValues? {
        if (bundle == null || operator == null || entry.game !in operator.games) return null
        val rule = bundle.operators.singleOrNull { it.operatorId == entry.operatorId } ?: return null
        if (rule.rarity != operator.rarity || rule.maxStar != OperatorHuajiRules.maximum(operator)) return null
        val level = state.level ?: return null
        val elite = state.elite ?: return null
        val stage = state.stage ?: return null
        return try {
            OperatorPanelCalculator.calculate(
                bundle,
                entry.operatorId,
                PanelCultivation(
                    level,
                    state.levelBreakthroughStage,
                    elite,
                    stage,
                    state.awakened,
                    oddityHp = state.oddityHp ?: 0,
                    oddityAttack = state.oddityAttack ?: 0,
                ),
                emptyList(),
            )
        } catch (_: PanelInputException) {
            null
        }
    }

    fun configure(userId: String, request: ContributionConfigWrite) {
        requireManager(userId)
        val starts = request.startsAt
        val ends = request.endsAt
        if (starts >= ends || Duration.between(starts, ends) > Duration.ofDays(3)) {
            bad("征集结束时间应晚于开始时间，且征集最多持续 3 天")
        }
        if (request.game !in PanelContributionTargets.games || request.entries.size > 50) {
            bad("请检查游戏与征集名单（最多 50 位）")
        }
        val catalog = catalogs.findAllByOperatorIdIn(request.entries.map { it.operatorId }.toSet()).associateBy { it.operatorId }
        val entries = request.entries.map { entry ->
            val op = catalog[entry.operatorId] ?: bad("密探不在图鉴中")
            if (entry.game !in PanelContributionTargets.games || entry.game !in op.games || op.spOf != null) {
                bad("请为 ${op.name} 选择图鉴支持的游戏与普通形态")
            }
            val targets = PanelContributionTargets.resolve(entry) ?: bad("请检查 ${op.name} 的目标")
            entry.copy(targetIds = targets)
        }
        if (entries.map { it.key() }.toSet().size != entries.size) bad("同一游戏中的密探只能添加一次")
        val current = campaign()
        if ((current?.revision ?: 0) != request.expectedRevision) conflict()
        protectWrite {
            if (current == null) {
                campaigns.insert(PanelContribution(startsAt = starts, endsAt = ends, game = request.game, entries = entries))
            } else {
                campaigns.save(
                    current.copy(startsAt = starts, endsAt = ends, game = request.game, entries = entries, revision = current.revision + 1),
                )
            }
        }
    }

    fun submit(userId: String, request: ContributionSubmit, files: List<MultipartFile>): ContributionReceipt {
        val requestId = runCatching { UUID.fromString(request.requestId) }.getOrNull()
            ?.takeIf { it.toString() == request.requestId } ?: bad("投稿编号无效")
        if (request.imageKinds.size != files.size) bad("每张新上传的截图都须指定一个类别")
        if (files.isEmpty()) bad("四张都是上次的，至少换一张新图")
        val imageKinds = request.reusedImages.map { it.kind } + request.imageKinds
        val id = UUID.nameUUIDFromBytes("$userId:$requestId".toByteArray()).toString()
        fun replay(row: PanelContributionSubmission): ContributionReceipt {
            if (row.entry.game != request.game || row.entry.operatorId != request.operatorId ||
                row.targetId != request.targetId || row.cultivation != request.cultivation ||
                row.imageKinds != imageKinds || row.reusedImages != request.reusedImages
            ) {
                conflict("同一投稿编号的内容已改变，请重新提交")
            }
            return receipt(row)
        }
        submissions.findByIdAndOwnerUserId(id, userId)?.let { return replay(it) }
        validateImageKinds(request, imageKinds)

        if (files.any {
                it.isEmpty || it.size > MAX_IMAGE_SIZE || it.contentType !in IMAGE_TYPES ||
                    it.originalFilename.orEmpty().substringAfterLast('.').lowercase() !in IMAGE_EXTENSIONS
            }
        ) {
            bad("每张截图须为 8 MiB 以内的 JPG、PNG 或 WebP")
        }
        validateCultivation(request.cultivation)
        val campaign = campaign() ?: conflict("当前没有开放的征集")
        val now = Instant.now()
        if (now < campaign.startsAt || now >= campaign.endsAt) conflict("征集暂未开放或已结束")
        val entry = entry(campaign, request.game, request.operatorId)
        if (request.targetId !in entry.targetIds) conflict("这一项已从征集名单移除，请刷新")
        val op = catalogs.findByOperatorId(entry.operatorId) ?: missing("密探已从图鉴移除")
        val suggestedIds = PanelContributionTargets.coveredBy(request.targetId).filter { it in entry.targetIds }
        val reusedMediaIds = resolveReusedMediaIds(userId, request)
        val uploaded = mutableListOf<MediaAsset>()
        val uploadedAt: Instant
        try {
            files.forEach { uploaded += media.upload(userId, it, privateStorage = true) }
            val latest = campaign() ?: conflict("征集名单已变更，请刷新")
            uploadedAt = Instant.now()
            if (uploadedAt < latest.startsAt || uploadedAt >= latest.endsAt) conflict("征集已结束")
            if (entry !in latest.entries) conflict("征集名单已变更，请刷新")
        } catch (error: Exception) {
            discardUnbound(uploaded)
            throw error
        }
        val submission = PanelContributionSubmission(
            id, userId, entry, op.name, request.targetId, suggestedIds, request.cultivation,
            reusedMediaIds + uploaded.map { checkNotNull(it.id) }, uploadedAt,
            imageKinds = imageKinds, reusedImages = request.reusedImages,
        )
        // 插入结果未知时保留私有图片，避免删掉已经被回执引用的文件。
        return try {
            receipt(submissions.insert(submission))
        } catch (error: DuplicateKeyException) {
            discardUnbound(uploaded)
            replay(submissions.findByIdAndOwnerUserId(id, userId) ?: throw error)
        }
    }

    private fun resolveReusedMediaIds(userId: String, request: ContributionSubmit): List<String> = request.reusedImages.map { reuse ->
        val source = submissions.findByIdAndOwnerUserId(reuse.submissionId, userId)
            ?: bad("只能沿用本人投稿里的截图")
        if (source.entry.game != request.game || source.entry.operatorId != request.operatorId) {
            bad("只能沿用同一游戏、同一密探的截图")
        }
        val index = reuse.index ?: bad("沿用截图的位置无效")
        val mediaId = source.mediaIds.getOrNull(index) ?: bad("沿用截图的位置无效")
        if (source.imageKind(index) != reuse.kind) bad("沿用截图的类别不匹配")
        val asset = privateImage(mediaId, userId) ?: bad("沿用的截图已不可用，请重新上传")
        try {
            media.loadAuthorizedAsset(asset)
        } catch (_: ResponseStatusException) {
            bad("沿用的截图已不可用，请重新上传")
        }
        mediaId
    }

    fun image(userId: String, id: String, index: Int): MediaAsset {
        val row = submissions.findByIdAndOwnerUserId(id, userId)
            ?: if (canManage(userId)) submissions.findById(id).orElse(null) else null
        val owner = row ?: missing("截图不存在")
        val mediaId = owner.mediaIds.getOrNull(index) ?: missing("截图不存在")
        return privateImage(mediaId, owner.ownerUserId) ?: missing("截图不存在")
    }

    private fun privateImage(mediaId: String, ownerUserId: String) = assets.findByIdAndOwnerUserId(mediaId, ownerUserId)
        ?.takeIf { it.privateStorage && it.deletedAt == null && it.effectiveKind() == MediaKind.IMAGE }

    fun review(userId: String, id: String, request: ContributionReviewWrite): ContributionReceipt {
        requireManager(userId)
        val reason = request.reason?.trim()
        if (request.decision !in setOf("accepted", "reshoot", "duplicate")) bad("请选择核对结果")
        if (request.decision == "reshoot" && (reason.isNullOrBlank() || reason.length > 120)) bad("请输入 120 字以内的补拍原因")
        val cultivation = request.cultivation?.takeIf { request.decision == "accepted" }?.also(::validateCultivation)
        return protectWrite {
            checkNotNull(
                transaction.execute {
                    val row = submissions.findById(id).orElseThrow { ApiResultException(404, "投稿不存在") }
                    if (row.status != "pending") conflict("这份投稿已核对，请刷新")
                    val problem = request.problem?.takeIf { request.decision == "reshoot" }
                    if (problem != null && (problem.image !in row.mediaIds.indices || problem.x !in 0.0..1.0 || problem.y !in 0.0..1.0)) {
                        bad("截图标记无效")
                    }
                    val campaign = campaign() ?: missing("征集配置不存在")
                    val targets = request.targetIds.ifEmpty {
                        val candidates = (row.suggestedIds + row.targetId).toSet()
                        if (request.decision == "duplicate" && candidates.all { row.entry.key(it) in campaign.confirmations }) {
                            listOf(row.targetId)
                        } else {
                            emptyList()
                        }
                    }
                    if (targets.size != targets.toSet().size || !row.entry.targetIds.containsAll(targets) ||
                        (request.decision != "reshoot" && targets.isEmpty())
                    ) {
                        bad("请选择这批截图实际对应的项目")
                    }
                    val now = Instant.now()
                    val confirmations = campaign.confirmations.toMutableMap()
                    val adopted = mutableListOf<String>()
                    val repeated = mutableListOf<String>()
                    val staffRepeated = mutableListOf<String>()
                    if (request.decision != "reshoot") {
                        for (target in targets) {
                            val key = row.entry.key(target)
                            val winner = confirmations[key]
                            if (winner == null && request.decision == "accepted") {
                                confirmations[key] = PanelContributionConfirmation(now, row.id, row.ownerUserId)
                                adopted += target
                            } else {
                                repeated += target
                                if (winner != null && winner.submissionId == null) staffRepeated += target
                            }
                        }
                    }
                    if (adopted.isNotEmpty()) campaigns.save(campaign.copy(confirmations = confirmations))
                    val status = if (request.decision == "accepted" && adopted.isEmpty()) "duplicate" else request.decision
                    val saved = submissions.save(
                        row.copy(
                            status = status,
                            adoptedIds = adopted,
                            repeatedIds = repeated,
                            staffRepeatedIds = staffRepeated,
                            reason = reason.takeIf { status == "reshoot" },
                            problem = problem,
                            reviewedAt = now,
                            reviewerUserId = userId,
                            reviewedCultivation = cultivation?.takeIf { status == "accepted" },
                        ),
                    )
                    receipt(saved)
                },
            )
        }
    }

    fun organize(userId: String, request: ContributionOrganize) {
        requireManager(userId)
        val organized = request.organized ?: bad("请选择标记或撤回整理")
        val campaign = campaign() ?: missing("征集配置不存在")
        val entry = entry(campaign, request.game, request.operatorId)
        if (request.targetIds.isEmpty() || request.targetIds.size != request.targetIds.toSet().size ||
            !entry.targetIds.containsAll(request.targetIds)
        ) {
            bad("请检查要整理的项目")
        }
        val now = Instant.now()
        val confirmations = campaign.confirmations.toMutableMap()
        for (target in request.targetIds) {
            val key = entry.key(target)
            if (organized) {
                confirmations.putIfAbsent(key, PanelContributionConfirmation(now))
            } else if (confirmations[key]?.submissionId == null) {
                confirmations.remove(key)
            }
        }
        protectWrite { campaigns.save(campaign.copy(confirmations = confirmations)) }
    }

    private fun window(campaign: PanelContribution?) = ContributionWindow(campaign?.startsAt, campaign?.endsAt, Instant.now())

    private fun campaign() = campaigns.findById("campaign").orElse(null)

    private fun entry(campaign: PanelContribution, game: String, operatorId: String) =
        campaign.entries.find { it.game == game && it.operatorId == operatorId }
            ?: conflict("这位密探已从征集名单移除，请刷新")

    private fun receipt(row: PanelContributionSubmission) = ContributionReceipt(
        row.id, row.entry.game, row.entry.operatorId, row.operatorName, row.targetId, row.mediaIds.size,
        List(row.mediaIds.size) { row.imageKind(it) },
        List(row.mediaIds.size) { it < row.reusedImages.size },
        row.createdAt, row.status, row.suggestedIds, row.adoptedIds, row.repeatedIds, row.staffRepeatedIds,
        row.reason, row.problem, row.reviewedAt,
    )

    private fun PanelContributionSubmission.imageKind(index: Int) = when (val kind = imageKinds.getOrNull(index)) {
        null, "panel" -> "level"
        else -> kind
    }

    private fun PanelContributionConfirmation.sourceFor(userId: String) = when {
        submissionId == null -> "staff"
        ownerUserId == userId -> "mine"
        else -> "player"
    }

    private fun validateImageKinds(request: ContributionSubmit, kinds: List<String>) {
        if (kinds.any { it !in IMAGE_KINDS }) bad("截图类别须为等级、修为、星级、漆园蝶")
        if (kinds.size > IMAGE_KINDS.size) bad("一次最多可提交 ${IMAGE_KINDS.size} 张截图")
        if (request.reusedImages.map { it.kind }.toSet().size != request.reusedImages.size) bad("同一类别最多沿用 1 张截图")
        if (kinds.toSet() != IMAGE_KINDS) bad("等级、修为、星级、漆园蝶截图各须提交 1 张")
    }

    private fun validateCultivation(state: PanelContributionCultivation) {
        val level = state.level
        val breakthrough = state.levelBreakthroughStage
        if (state.level?.let { it !in 1..100 } == true || state.elite?.let { it !in 1..17 } == true ||
            state.stage?.let { it !in 1..25 } == true ||
            (breakthrough != null && (level == null || !OperatorLevelBreakthroughRules.valid(level, breakthrough))) ||
            (state.awakened == true && state.stage != 25)
        ) {
            bad("请核对等级、修为、突破和化极状态")
        }
        if ((state.oddityAttack ?: 0) < 0 || (state.oddityHp ?: 0) < 0) {
            bad("攻击蝶和生命蝶须为 0 到 ${Int.MAX_VALUE} 的整数")
        }
    }

    private fun discardUnbound(uploaded: List<MediaAsset>) {
        uploaded.forEach { asset ->
            try {
                Files.deleteIfExists(media.loadAuthorizedAsset(asset).file.toPath())
                assets.delete(asset)
            } catch (error: Exception) {
                logger.warn("共建未绑定截图清理失败，asset={}", asset.id, error)
            }
        }
    }

    private fun canManage(userId: String) = authorization.hasPermission(userId, AdminPermission.OPERATOR_PANEL_USE)

    private fun requireManager(userId: String) {
        if (!canManage(userId)) throw ApiResultException(HttpStatus.FORBIDDEN.value(), "没有面板共建站务权限")
    }

    private fun <T> protectWrite(action: () -> T): T {
        try {
            return action()
        } catch (error: RuntimeException) {
            if (error is OptimisticLockingFailureException || RecruitmentService.isWriteConflict(error)) conflict()
            throw error
        }
    }

    private fun pageRequest(page: Int): PageRequest {
        if (page !in 0..10_000) bad("页码无效")
        return PageRequest.of(page, PAGE_SIZE)
    }

    private fun <T> pageOf(rows: Slice<PanelContributionSubmission>, convert: (PanelContributionSubmission) -> T) =
        ContributionPage(rows.content.map(convert), rows.hasNext())

    private fun bad(message: String): Nothing = throw ApiResultException(HttpStatus.BAD_REQUEST.value(), message)
    private fun missing(message: String): Nothing = throw ApiResultException(HttpStatus.NOT_FOUND.value(), message)
    private fun conflict(message: String = "共建资料有更新，请刷新后重试"): Nothing = throw ApiResultException(HttpStatus.CONFLICT.value(), message)

    companion object {
        private const val PAGE_SIZE = 20
        private val IMAGE_KINDS = setOf("level", "xiuwei", "star", "oddity")
        private val RECENT_FIRST = Sort.by(Sort.Direction.DESC, "createdAt", "id")
        private const val MAX_IMAGE_SIZE = 8L * 1024 * 1024
        private val IMAGE_TYPES = setOf("image/jpeg", "image/png", "image/webp")
        private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "webp")
        private val logger = LoggerFactory.getLogger(PanelContributionService::class.java)
    }
}

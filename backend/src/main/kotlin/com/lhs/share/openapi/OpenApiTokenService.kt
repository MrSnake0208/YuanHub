package com.lhs.share.openapi

import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.controller.request.openapi.OpenApiTokenScopesUpdateRequest
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.repository.entity.SubAccount
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.beta.BetaService
import com.lhs.share.hub.service.consent.ConsentService
import com.lhs.share.hub.service.inventory.InventoryApiException
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant
import java.util.UUID

/**
 * 第三方 API Token 服务
 *
 * 连接凭证按摘要查询 Mongo，每次鉴权读取当前权限和归属。
 */
@Service
class OpenApiTokenService(
    private val tokenRepository: OpenApiTokenRepository,
    private val accountRepository: SubAccountRepository,
    private val cipher: OpenApiTokenCipher,
    private val beta: BetaService,
    private val authorization: AdminAuthorizationService,
    private val consent: ConsentService,
    private val features: FeatureSettings = FeatureSettings.current,
    @param:Value("\${share.openapi.yuanassist-recruitment-paused:true}")
    private val yuanAssistRecruitmentPaused: Boolean = true,
    @param:Value("\${share.openapi.yuanassist-recruitment-sync-write:false}")
    private val yuanAssistRecruitmentSyncWrite: Boolean = false,
    private val legacy: LegacyRecruitmentAccess? = null,
) {
    private fun OpenApiToken.legacySync() = presetKind == "YUANASSIST" && (
        authorizationVersion == null && grantEvidence == null && grantedScopes == null || grantEvidence == "legacy-sync-v1"
        )

    private fun OpenApiToken.ceiling(pairId: String? = null): List<Int> {
        val direct = OpenApiTokenPreset.ceiling(this)
        if (!legacySync()) return direct
        val proof = legacy?.evidence(this, pairId).orEmpty()
        return if (authorizationVersion == null) direct + proof else direct.filter { it !in OpenApiTokenPreset.syncCodes || it in proof }
    }

    private fun OpenApiToken.access(pairId: String? = null) =
        OpenApiTokenPreset.resolve(this, yuanAssistRecruitmentPaused, yuanAssistRecruitmentSyncWrite, ceiling(pairId))

    internal fun canUploadRecruitment(principal: OpenApiPrincipal, pairId: String): Boolean {
        if (!features.isEnabled(Feature.DATA_SYNC) || !yuanAssistRecruitmentSyncWrite) return false
        val id = principal.connectionId ?: return false
        val token = tokenRepository.findByIdAndUserId(id, principal.userId) ?: return false
        return token.accountId == principal.accountId && (token.authorizationVersion ?: 0) == principal.authorizationVersion &&
            OpenApiPermission.RECRUITMENT_SYNC_WRITE.code in token.access(pairId).scopeCodes
    }

    /**
     * 生成绑定统一子账号的第三方 API Token(每账号上限 [MAX_TOKENS_PER_ACCOUNT] 个)。
     * 子账号由库存、密探共用;可混合 inventory:* 与 operator:*，预览权限还须校验站内角色。
     */
    @org.springframework.transaction.annotation.Transactional("hubTransactionManager")
    fun generate(
        userId: String,
        accountId: String,
        scopes: List<String>,
        remark: String?,
        presetKind: String? = null,
        confirmedScopes: List<String>? = null,
    ): OpenApiTokenCreatedResponse {
        val permissions = parseScopes(scopes)
        beta.requireAccess(userId)
        requireConnection(userId)
        requirePreviewScopeGrant(userId, permissions)
        val account = accountRepository.findByUserIdAndAccountId(userId, accountId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "子账号不存在")
        if (tokenRepository.countByUserIdAndAccountId(userId, accountId) >= MAX_TOKENS_PER_ACCOUNT) {
            throw ApiResultException(
                HttpStatus.TOO_MANY_REQUESTS.value(),
                "该子账号的第三方API Token已达上限（最多${MAX_TOKENS_PER_ACCOUNT}个）",
            )
        }

        val codes = permissions.map { it.code }
        val preset = OpenApiTokenPreset.YUANASSIST
        val ceiling = when {
            presetKind == null -> codes
            presetKind == preset.name && codes.containsAll(preset.baseCodes) -> (codes + preset.additionalCodes).distinct()
            else -> throw ApiResultException(400, "连接预设或基础权限无效")
        }
        if (presetKind != null || confirmedScopes != null) {
            if (confirmedScopes == null || confirmedScopes.size != ceiling.size || confirmedScopes.toSet() != ceiling.keys().toSet()) {
                throw ApiResultException(409, "请确认全部连接权限")
            }
        }
        requireGrantFeatures(ceiling)
        val tokenId = UUID.randomUUID().toString()
        val token = UUID.randomUUID().toString().replace("-", "")
        val now = Instant.now()

        val entity = OpenApiToken(
            id = tokenId,
            userId = userId,
            accountId = accountId,
            token = OpenApiTokenCipher.digest(token),
            encryptedSecret = cipher.encrypt(token, tokenId, userId),
            scope = codes,
            presetKind = presetKind,
            presetRevision = presetKind?.let { OpenApiToken.PRESET_REVISION },
            authorizationVersion = 1,
            grantedScopes = ceiling,
            grantEvidence = "confirmed-v1",
            remark = remark,
            createTime = now,
        )
        val access = entity.access()
        if (!accountRepository.fenceRecruitmentWrite(userId, accountId, account.game)) {
            throw ApiResultException(HttpStatus.CONFLICT.value(), "游戏账号已变化，请刷新后重试")
        }
        tokenRepository.save(entity)

        return OpenApiTokenCreatedResponse(
            tokenId = tokenId,
            token = token,
            accountId = accountId,
            accountName = account.name,
            remark = remark,
            scopes = access.publicScopes,
            presetKind = access.presetKind,
            createdAt = now,
            version = entity.version(account),
            authorizationVersion = 1,
            grantedScopes = ceiling.keys(),
            storedScopes = codes.keys(),
        )
    }

    /**
     * 校验 token 与权限,返回归属 userId、accountId 和本次认证的连接 ID。
     * token 空 → 401;Mongo 无对应凭据 → 401;scope 不含任何必需权限 → 403。
     * 需要多个权限之一时用 [validateAnyAuthorization](如今日待办读取:operator:read 或 operator:daily-tasks:write)。
     */
    fun validateAuthorization(authorization: String?, permission: OpenApiPermission): OpenApiPrincipal =
        validate(bearerToken(authorization), setOf(permission.code)).also { principal ->
            // 旧接口均返回档案信息，含写入回执和待办完成结果。
            features.require(Feature.SYNC_DOWNLOAD)
            when (permission) {
                OpenApiPermission.INVENTORY_WRITE, OpenApiPermission.OPERATOR_WRITE, OpenApiPermission.OPERATOR_SCAN_WRITE,
                OpenApiPermission.STAR_INVENTORY_WRITE, OpenApiPermission.STAR_SYNC_WRITE, OpenApiPermission.ACHIEVEMENT_SYNC_WRITE,
                OpenApiPermission.RECRUITMENT_WRITE, OpenApiPermission.RECRUITMENT_SYNC_WRITE,
                -> features.require(Feature.DATA_SYNC)
                else -> Unit
            }
            if (permission == OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE && !canPreviewTrainingRun(principal.userId)) {
                throw InventoryApiException(HttpStatus.FORBIDDEN, "forbidden", TRAINING_RUN_PREVIEW_ONLY)
            }
        }

    /**
     * 校验 token 是否具备 [permissions] 中的**任意一个**权限。
     *
     * 用于「同一份数据允许两种最小权限之一访问」的场景:今日待办读取既接受
     * operator:read,也接受 operator:daily-tasks:write —— 只想在手机小组件上
     * 看今日历练的用户,不必为此额外授予能读取全部密探数据的 operator:read。
     */
    fun validateAnyAuthorization(authorization: String?, vararg permissions: OpenApiPermission): OpenApiPrincipal =
        validate(bearerToken(authorization), permissions.map { it.code }.toSet()).also { features.require(Feature.SYNC_DOWNLOAD) }

    fun authenticateAuthorization(authorization: String?): OpenApiPrincipal =
        validate(bearerToken(authorization), emptySet()).also { features.require(Feature.SYNC_DOWNLOAD) }

    fun authenticateDiagnostic(authorization: String?): OpenApiPrincipal =
        validate(bearerToken(authorization), emptySet(), diagnostic = true)

    internal fun upload(authorization: String?, permission: OpenApiPermission): OpenApiPrincipal {
        require(permission == OpenApiPermission.INVENTORY_WRITE || permission == OpenApiPermission.OPERATOR_WRITE)
        val principal = validate(bearerToken(authorization), setOf(permission.code))
        if (!features.isExplicitlyEnabled(Feature.DATA_SYNC)) throw FeatureDisabledException(Feature.DATA_SYNC)
        return principal
    }

    internal fun training(authorization: String?): OpenApiPrincipal {
        val principal = validate(bearerToken(authorization), setOf(OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE.code))
        if (!canPreviewTrainingRun(
                principal.userId,
            )
        ) {
            throw InventoryApiException(HttpStatus.FORBIDDEN, "forbidden", TRAINING_RUN_PREVIEW_ONLY)
        }
        return principal
    }

    internal fun requirePlanning(userId: String) {
        features.require(Feature.TASK_EXECUTION)
        consent.requireTools(userId)
    }

    internal fun bindTraining(userId: String, accountId: String, connectionId: String): Long {
        val token = ownedConnection(userId, connectionId)
        if (token.accountId != accountId || OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE.code !in token.access().scopeCodes) {
            throw ApiResultException(403, "请重新选择执行连接")
        }
        return token.authorizationVersion ?: 0
    }

    private fun requireGrantFeatures(codes: List<Int>) {
        codes.forEach { code ->
            when (code) {
                OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE.code -> features.require(Feature.TASK_EXECUTION)
                OpenApiPermission.INVENTORY_WRITE.code, OpenApiPermission.OPERATOR_WRITE.code -> {
                    features.require(Feature.DATA_SYNC)
                    if (!features.isExplicitlyEnabled(Feature.DATA_SYNC)) features.require(Feature.SYNC_DOWNLOAD)
                }
                OpenApiPermission.OPERATOR_SCAN_WRITE.code, OpenApiPermission.STAR_INVENTORY_WRITE.code,
                OpenApiPermission.STAR_SYNC_WRITE.code, OpenApiPermission.ACHIEVEMENT_SYNC_WRITE.code,
                OpenApiPermission.RECRUITMENT_WRITE.code, OpenApiPermission.RECRUITMENT_SYNC_WRITE.code,
                -> {
                    features.require(Feature.DATA_SYNC)
                    features.require(Feature.SYNC_DOWNLOAD)
                }
                else -> features.require(Feature.SYNC_DOWNLOAD)
            }
        }
    }

    private fun requireConnection(userId: String) {
        features.require(Feature.THIRD_PARTY_CONNECTIONS)
        consent.requireTools(userId)
    }

    private fun bearerToken(authorization: String?): String? = authorization
        ?.takeIf { it.startsWith(BEARER_PREFIX) }
        ?.removePrefix(BEARER_PREFIX)
        ?.trim()

    private fun validate(token: String?, requiredCodes: Set<Int>, diagnostic: Boolean = false): OpenApiPrincipal {
        if (token.isNullOrBlank()) {
            throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token is missing")
        }
        val entity = findCredential(token)
            ?: throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token is invalid")
        val access = entity.access()
        if (requiredCodes.isNotEmpty() && access.scopeCodes.none { it in requiredCodes }) {
            if (requiredCodes.any { it in access.pausedCodes }) {
                throw InventoryApiException(HttpStatus.FORBIDDEN, "recruitment_sync_paused", "旧版招募同步已暂停，本机记录不受影响")
            }
            throw InventoryApiException(HttpStatus.FORBIDDEN, "forbidden", "API token lacks the required scope")
        }
        beta.requireAccess(entity.userId)
        if (diagnostic) {
            // 专项诊断在工具端按次选择。保留账号、连接和接收限制，不要求额外的网页工具告知。
            features.require(Feature.THIRD_PARTY_CONNECTIONS)
            features.require(Feature.DIAGNOSTICS_INTAKE)
            consent.requireAccount(entity.userId)
        } else {
            requireConnection(entity.userId)
        }
        val account = accountRepository.findByUserIdAndAccountId(entity.userId, entity.accountId)
        if (account == null || entity.id == null) {
            throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token is invalid")
        }
        return OpenApiPrincipal(entity.userId, entity.accountId, entity.id).apply {
            existingPairsOnly = entity.legacySync()
            authorizationVersion = entity.authorizationVersion ?: 0
            game = account.game
            gameEpoch = (account.gameChangedAt ?: account.createdAt).toEpochMilli()
        }
    }

    private fun List<Int>.keys() = mapNotNull { code -> OpenApiPermission.entries.firstOrNull { it.code == code }?.key }

    private fun OpenApiToken.version(account: SubAccount?): String {
        val fields = listOf(
            userId, accountId, id, account?.game, account?.createdAt?.toEpochMilli(), account?.gameChangedAt?.toEpochMilli(),
            scope, grantedScopes, presetKind, authorizationVersion, grantEvidence, presetRevision, features.releaseConfig.fullRevision,
            yuanAssistRecruitmentPaused, yuanAssistRecruitmentSyncWrite, OpenApiTokenPreset.YUANASSIST.additionalCodes,
        )
        return "\"" + OpenApiTokenCipher.digest(fields.joinToString { "${it.toString().length}:$it" }) + "\""
    }

    private fun changed(): Nothing = throw ApiResultException(409, "连接权限已变化，请刷新后重新确认")

    @org.springframework.transaction.annotation.Transactional("hubTransactionManager")
    fun delete(userId: String, tokenId: String, version: String?) {
        val token = tokenRepository.findByIdAndUserId(tokenId, userId) ?: throw ApiResultException(404, "token 不存在")
        if (version != token.version(accountRepository.findByUserIdAndAccountId(userId, token.accountId))) changed()
        if (tokenRepository.revokeAuthorization(tokenId, userId, token.scope, token.authorizationVersion) != 1L) changed()
    }

    @org.springframework.transaction.annotation.Transactional("hubTransactionManager")
    fun updateScopes(
        userId: String,
        tokenId: String,
        version: String?,
        request: OpenApiTokenScopesUpdateRequest,
    ): OpenApiTokenListItemDto {
        beta.requireAccess(userId)
        if (request.scopes != null || version == null) changed()
        val grant = request.grantScopes
        val revoke = request.revokeScopes
        val all = grant + revoke
        if (all.isEmpty() || all.distinct().size != all.size || all.any { OpenApiPermission.byKey(it) == null }) {
            throw ApiResultException(400, "请明确选择要增加或撤销的权限")
        }
        val token = tokenRepository.findByIdAndUserId(tokenId, userId) ?: throw ApiResultException(404, "token 不存在")
        val account = accountRepository.findByUserIdAndAccountId(userId, token.accountId)
            ?: throw ApiResultException(404, "子账号不存在")
        if (version != token.version(account)) changed()
        val ceiling = token.ceiling()
        val added = grant.map { checkNotNull(OpenApiPermission.codeByKey(it)) }
        val removed = revoke.map { checkNotNull(OpenApiPermission.codeByKey(it)) }
        if (!ceiling.containsAll(removed)) changed()
        val preset = OpenApiTokenPreset.YUANASSIST
        val derived = if (token.presetKind == preset.name) preset.additionalCodes else emptyList()
        if (added.any { it in OpenApiTokenPreset.syncCodes }) throw ApiResultException(403, "招募同步只能通过预设授权")
        val stored = ((token.scope - removed) + (added - derived)).distinct()
        if (stored.isEmpty()) throw ApiResultException(400, "请直接停用连接")
        val next = token.copy(
            scope = stored,
            grantedScopes = ((ceiling - removed) + added).distinct(),
            authorizationVersion = Math.incrementExact(token.authorizationVersion ?: 0L),
            grantEvidence = if (token.legacySync()) "legacy-sync-v1" else "confirmed-v1",
            presetKind = OpenApiTokenPreset.identify(token),
            presetRevision = OpenApiToken.PRESET_REVISION,
        )
        val access = next.access()
        val effectiveAdded = access.scopeCodes - token.access().scopeCodes
        if (added.isNotEmpty() || effectiveAdded.isNotEmpty() || !token.scope.containsAll(stored)) {
            requireConnection(userId)
            requireGrantFeatures((added + effectiveAdded).distinct())
            if (!added.containsAll(effectiveAdded)) {
                val confirmed = request.confirmedScopes ?: changed()
                if (confirmed.toSet() != checkNotNull(next.grantedScopes).keys().toSet()) changed()
            }
            requirePreviewScopeGrant(userId, grant.map { checkNotNull(OpenApiPermission.byKey(it)) }, token.scope)
        }
        val count = tokenRepository.updateAuthorization(
            tokenId, userId, token.scope, token.authorizationVersion, stored, checkNotNull(next.grantedScopes),
            checkNotNull(next.authorizationVersion), next.presetKind, checkNotNull(next.grantEvidence),
            checkNotNull(next.presetRevision),
        )
        if (count != 1L) changed()
        return next.toListItemDto(account, access)
    }

    /**
     * 列出当前用户的 token(按创建时间倒序)
     */
    fun list(userId: String): List<OpenApiTokenListItemDto> = tokenRepository.findByUserIdOrderByCreateTimeDesc(userId).map { token ->
        // 历史脏数据可能残留指向已不存在子账号的 token(如旧版按 kind 撤销的遗漏、统一子账号迁移
        // 未校验 token 引用)。这类 token 无法解析账号名,但保留在列表里让用户仍可看到并删除,
        // 而不是让一条脏数据把整个用户的列表打成 500。
        val account = accountRepository.findByUserIdAndAccountId(userId, token.accountId)
        token.toListItemDto(account, token.access())
    }

    fun accountIdForToken(userId: String, tokenId: String): String = ownedConnection(userId, tokenId).accountId

    private fun ownedConnection(userId: String, tokenId: String): OpenApiToken {
        requireConnection(userId)
        beta.requireAccess(userId)
        val token = tokenRepository.findByIdAndUserId(tokenId, userId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")
        if (accountRepository.findByUserIdAndAccountId(userId, token.accountId) == null) {
            throw ApiResultException(HttpStatus.NOT_FOUND.value(), "子账号不存在")
        }
        return token
    }

    /** Called only after the existing scope validation; cache is not provenance. */
    fun connectionIdForAuthorization(authorization: String?, principal: OpenApiPrincipal): String {
        val secret = authorization?.removePrefix(BEARER_PREFIX)?.trim()
        val entity = secret?.let(::findCredential)
        if (entity == null || entity.userId != principal.userId || entity.accountId != principal.accountId ||
            entity.id != principal.connectionId || (entity.authorizationVersion ?: 0) != principal.authorizationVersion ||
            OpenApiPermission.INVENTORY_WRITE.code !in entity.access().scopeCodes
        ) {
            throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token is invalid")
        }
        return checkNotNull(entity.id)
    }

    fun secret(userId: String, tokenId: String): String {
        return ownedConnection(userId, tokenId).readSecret(tokenId, userId)
    }

    private fun OpenApiToken.readSecret(tokenId: String, ownerId: String): String {
        if (!token.startsWith("sha256:")) return token
        val secret = cipher.decrypt(checkNotNull(encryptedSecret), tokenId, ownerId)
        check(OpenApiTokenCipher.digest(secret) == token) { "Connection code digest mismatch" }
        return secret
    }

    fun hasAccountConnections(userId: String, accountId: String) = tokenRepository.countByUserIdAndAccountId(userId, accountId) > 0

    fun revokeByAccount(userId: String, accountId: String) = tokenRepository.deleteAllByUserIdAndAccountId(userId, accountId)

    private fun findCredential(secret: String): OpenApiToken? {
        if (secret.startsWith("sha256:")) return null
        val hash = OpenApiTokenCipher.digest(secret)
        // Migrated tokens send only the digest to Mongo. Recheck both forms on a miss during backfill.
        return tokenRepository.findByToken(hash) ?: tokenRepository.findFirstByTokenIn(listOf(hash, secret))
    }

    private fun parseScopes(scopes: List<String>): List<OpenApiPermission> {
        if (scopes.isEmpty()) throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "scopes 不能为空")
        val permissions = scopes.map { scope ->
            OpenApiPermission.byKey(scope) ?: throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "未知 scope: $scope")
        }
        if (OpenApiPermission.RECRUITMENT_SYNC_READ in permissions || OpenApiPermission.RECRUITMENT_SYNC_WRITE in permissions) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), "招募同步权限由 YuanAssist 预设自动授予")
        }
        if (permissions.distinct().size != permissions.size) {
            throw ApiResultException(HttpStatus.BAD_REQUEST.value(), "scopes 不得重复")
        }
        return permissions
    }

    private fun canPreviewTrainingRun(userId: String) = authorization.hasPermission(userId, AdminPermission.OPERATOR_TRAINING_RUN_USE)

    private fun requirePreviewScopeGrant(userId: String, permissions: List<OpenApiPermission>, existingCodes: List<Int> = emptyList()) {
        val trainingRun = OpenApiPermission.OPERATOR_TRAINING_RUN_WRITE
        // An inactive preview scope does not stop its owner from editing other scopes on this connection.
        if (trainingRun in permissions && trainingRun.code !in existingCodes && !canPreviewTrainingRun(userId)) {
            throw ApiResultException(HttpStatus.FORBIDDEN.value(), TRAINING_RUN_PREVIEW_ONLY)
        }
    }

    private fun OpenApiToken.toListItemDto(account: SubAccount?, access: OpenApiTokenAccess): OpenApiTokenListItemDto {
        val tokenId = checkNotNull(id) { "Token document has no id" }
        // 密文缺失或损坏时只省略这条连接的末四位。
        val tokenHint = runCatching { readSecret(tokenId, userId).takeLast(4) }.getOrNull()
        return OpenApiTokenListItemDto(
            tokenId = tokenId,
            accountId = accountId,
            accountName = account?.name ?: DELETED_ACCOUNT_NAME,
            version = version(account),
            authorizationVersion = authorizationVersion ?: 0,
            grantedScopes = ceiling().keys(),
            storedScopes = scope.keys(),
            remark = remark,
            scopes = access.publicScopes,
            presetKind = access.presetKind,
            createdAt = createTime,
            tokenHint = tokenHint,
        )
    }

    companion object {
        private const val BEARER_PREFIX = "Bearer "
        private const val MAX_TOKENS_PER_ACCOUNT = 5
        private const val DELETED_ACCOUNT_NAME = "已删除账号"
        private const val TRAINING_RUN_PREVIEW_ONLY = "自动刷历练仅供管理员预览"
    }
}

data class OpenApiTokenCreatedResponse(
    val tokenId: String,
    val token: String,
    val accountId: String,
    val accountName: String,
    val remark: String?,
    val scopes: List<String>,
    val createdAt: Instant,
    val presetKind: String? = null,
    val version: String = "",
    val authorizationVersion: Long = 0,
    val grantedScopes: List<String> = emptyList(),
    val storedScopes: List<String> = emptyList(),
)

data class OpenApiTokenListItemDto(
    val tokenId: String,
    val accountId: String,
    val accountName: String,
    val remark: String?,
    val scopes: List<String>,
    val createdAt: Instant,
    val tokenHint: String? = null,
    val presetKind: String? = null,
    val version: String = "",
    val authorizationVersion: Long = 0,
    val grantedScopes: List<String> = emptyList(),
    val storedScopes: List<String> = emptyList(),
)

data class OpenApiPrincipal(
    val userId: String,
    val accountId: String,
) {
    // Connection provenance belongs to this authentication, not to the account identity or its copies.
    internal var existingPairsOnly = false
    internal var authorizationVersion: Long = 0
    internal var game: String? = null
    internal var gameEpoch: Long? = null
    var connectionId: String? = null
        private set

    internal constructor(userId: String, accountId: String, connectionId: String?) : this(userId, accountId) {
        this.connectionId = connectionId
    }
}

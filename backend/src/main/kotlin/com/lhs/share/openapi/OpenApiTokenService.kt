package com.lhs.share.openapi

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.SubAccountRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.beta.BetaService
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
    @param:Value("\${share.openapi.yuanassist-recruitment-paused:true}")
    private val yuanAssistRecruitmentPaused: Boolean = true,
    @param:Value("\${share.openapi.yuanassist-recruitment-sync-write:false}")
    private val yuanAssistRecruitmentSyncWrite: Boolean = false,
) {
    private fun OpenApiToken.access() = OpenApiTokenPreset.resolve(this, yuanAssistRecruitmentPaused, yuanAssistRecruitmentSyncWrite)

    internal fun canUploadRecruitment(principal: OpenApiPrincipal): Boolean {
        if (!yuanAssistRecruitmentSyncWrite) return false
        val id = principal.connectionId ?: return false
        val token = tokenRepository.findByIdAndUserId(id, principal.userId) ?: return false
        return token.accountId == principal.accountId && OpenApiPermission.RECRUITMENT_SYNC_WRITE.code in token.access().scopeCodes
    }

    /**
     * 生成绑定统一子账号的第三方 API Token(每账号上限 [MAX_TOKENS_PER_ACCOUNT] 个)。
     * 子账号由库存、密探共用;可混合 inventory:* 与 operator:*，预览权限还须校验站内角色。
     */
    @org.springframework.transaction.annotation.Transactional("hubTransactionManager")
    fun generate(userId: String, accountId: String, scopes: List<String>, remark: String?): OpenApiTokenCreatedResponse {
        val permissions = parseScopes(scopes)
        beta.requireAccess(userId)
        requirePreviewScopeGrant(userId, permissions)
        val account = accountRepository.findByUserIdAndAccountId(userId, accountId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "子账号不存在")
        if (tokenRepository.countByUserIdAndAccountId(userId, accountId) >= MAX_TOKENS_PER_ACCOUNT) {
            throw ApiResultException(
                HttpStatus.TOO_MANY_REQUESTS.value(),
                "该子账号的第三方API Token已达上限（最多${MAX_TOKENS_PER_ACCOUNT}个）",
            )
        }

        val tokenId = UUID.randomUUID().toString()
        val token = UUID.randomUUID().toString().replace("-", "")
        val now = Instant.now()

        val entity = OpenApiToken(
            id = tokenId,
            userId = userId,
            accountId = accountId,
            token = OpenApiTokenCipher.digest(token),
            encryptedSecret = cipher.encrypt(token, tokenId, userId),
            scope = permissions.map { it.code },
            remark = remark,
            createTime = now,
        )
        val access = entity.access()
        if (!accountRepository.fenceRecruitmentWrite(userId, accountId, account.game)) {
            throw ApiResultException(HttpStatus.CONFLICT.value(), "游戏账号已变化，请刷新后重试")
        }
        tokenRepository.save(entity.copy(presetKind = access.presetKind))

        return OpenApiTokenCreatedResponse(
            tokenId = tokenId,
            token = token,
            accountId = accountId,
            accountName = account.name,
            remark = remark,
            scopes = access.publicScopes,
            presetKind = access.presetKind,
            createdAt = now,
        )
    }

    /**
     * 校验 token 与权限,返回归属 userId、accountId 和本次认证的连接 ID。
     * token 空 → 401;Mongo 无对应凭据 → 401;scope 不含任何必需权限 → 403。
     * 需要多个权限之一时用 [validateAnyAuthorization](如今日待办读取:operator:read 或 operator:daily-tasks:write)。
     */
    fun validateAuthorization(authorization: String?, permission: OpenApiPermission): OpenApiPrincipal =
        validate(bearerToken(authorization), setOf(permission.code)).also { principal ->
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
        validate(bearerToken(authorization), permissions.map { it.code }.toSet())

    fun authenticateAuthorization(authorization: String?): OpenApiPrincipal = validate(bearerToken(authorization), emptySet())

    private fun bearerToken(authorization: String?): String? = authorization
        ?.takeIf { it.startsWith(BEARER_PREFIX) }
        ?.removePrefix(BEARER_PREFIX)
        ?.trim()

    private fun validate(token: String?, requiredCodes: Set<Int>): OpenApiPrincipal {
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
        return OpenApiPrincipal(entity.userId, entity.accountId, entity.id)
    }

    /**
     * 删除 token(校验归属,越权抛 403)
     */
    fun delete(userId: String, tokenId: String) {
        tokenRepository.findByIdAndUserId(tokenId, userId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")
        tokenRepository.deleteById(tokenId)
    }

    /**
     * 完整替换 token 权限，先保留旧预设归属，再识别本次补齐基础权限的连接。
     */
    fun updateScopes(userId: String, tokenId: String, scopes: List<String>): OpenApiTokenListItemDto {
        beta.requireAccess(userId)
        val permissions = parseScopes(scopes)
        val entity = tokenRepository.findByIdAndUserId(tokenId, userId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")
        requirePreviewScopeGrant(userId, permissions, entity.scope)
        val accountName = accountRepository.findByUserIdAndAccountId(userId, entity.accountId)?.name
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "子账号不存在")
        val updated = entity.copy(scope = permissions.map { it.code }, presetKind = OpenApiTokenPreset.identify(entity))
        val access = updated.access()

        // A scope edit must never resurrect a revoked token or overwrite concurrently migrated ciphertext.
        val modified = if (access.presetKind != null) {
            tokenRepository.updateOwnedPresetScopes(tokenId, userId, updated.scope, access.presetKind)
        } else {
            tokenRepository.updateOwnedScopes(tokenId, userId, updated.scope)
        }
        if (modified == 0L && tokenRepository.findByIdAndUserId(tokenId, userId) == null) {
            throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")
        }

        return updated.toListItemDto(accountName, access)
    }

    /**
     * 列出当前用户的 token(按创建时间倒序)
     */
    fun list(userId: String): List<OpenApiTokenListItemDto> = tokenRepository.findByUserIdOrderByCreateTimeDesc(userId).map { token ->
        // 历史脏数据可能残留指向已不存在子账号的 token(如旧版按 kind 撤销的遗漏、统一子账号迁移
        // 未校验 token 引用)。这类 token 无法解析账号名,但保留在列表里让用户仍可看到并删除,
        // 而不是让一条脏数据把整个用户的列表打成 500。
        val accountName = accountRepository.findByUserIdAndAccountId(userId, token.accountId)?.name ?: DELETED_ACCOUNT_NAME
        token.toListItemDto(accountName, token.access())
    }

    fun accountIdForToken(userId: String, tokenId: String): String = tokenRepository.findByIdAndUserId(tokenId, userId)?.accountId
        ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")

    /** Called only after the existing scope validation; cache is not provenance. */
    fun connectionIdForAuthorization(authorization: String?, principal: OpenApiPrincipal): String {
        val secret = authorization?.removePrefix(BEARER_PREFIX)?.trim()
        val entity = secret?.let(::findCredential)
        if (entity == null || entity.userId != principal.userId || entity.accountId != principal.accountId) {
            throw InventoryApiException(HttpStatus.UNAUTHORIZED, "unauthorized", "API token is invalid")
        }
        return checkNotNull(entity.id)
    }

    fun secret(userId: String, tokenId: String): String {
        val entity = tokenRepository.findByIdAndUserId(tokenId, userId)
            ?: throw ApiResultException(HttpStatus.NOT_FOUND.value(), "token 不存在")
        return entity.readSecret(tokenId, userId)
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

    private fun OpenApiToken.toListItemDto(accountName: String, access: OpenApiTokenAccess): OpenApiTokenListItemDto {
        val tokenId = checkNotNull(id) { "Token document has no id" }
        // 密文缺失或损坏时只省略这条连接的末四位。
        val tokenHint = runCatching { readSecret(tokenId, userId).takeLast(4) }.getOrNull()
        return OpenApiTokenListItemDto(
            tokenId = tokenId,
            accountId = accountId,
            accountName = accountName,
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
)

data class OpenApiPrincipal(
    val userId: String,
    val accountId: String,
) {
    // Connection provenance belongs to this authentication, not to the account identity or its copies.
    var connectionId: String? = null
        private set

    internal constructor(userId: String, accountId: String, connectionId: String?) : this(userId, accountId) {
        this.connectionId = connectionId
    }
}

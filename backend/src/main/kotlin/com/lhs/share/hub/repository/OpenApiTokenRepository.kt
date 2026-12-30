package com.lhs.share.hub.repository

import com.lhs.share.hub.repository.entity.OpenApiToken
import org.springframework.data.mongodb.repository.MongoRepository
import org.springframework.data.mongodb.repository.Query
import org.springframework.data.mongodb.repository.Update

/**
 * 第三方 API Token 仓储(HubBackend.open_api_token)
 *
 * 由 [com.lhs.share.config.mongo.HubMongoConfig] 路由到 hubMongoTemplate。
 * 铁律:本接口必须位于 com.lhs.share.hub.repository 顶层包,否则不被
 * HubMongoConfig 扫描而落入主库(MaaBackend)。
 */
interface OpenApiTokenRepository : MongoRepository<OpenApiToken, String> {
    /**
     * 按用户查询 token 列表,按创建时间倒序
     */
    fun findByUserIdOrderByCreateTimeDesc(userId: String): List<OpenApiToken>

    /**
     * 按 token 查询,不存在时返回 null
     */
    fun findByToken(token: String): OpenApiToken?

    fun findFirstByTokenIn(values: List<String>): OpenApiToken?

    @Query("{ '_id': ?0, 'userId': ?1, 'scope': ?2, 'authorizationVersion': ?3 }")
    @Update("{ '\$set': { 'scope': ?4, 'grantedScopes': ?5, 'authorizationVersion': ?6, 'grantEvidence': ?8, 'presetKind': ?7, 'presetRevision': ?9 } }")
    fun updateAuthorization(
        id: String,
        userId: String,
        previous: List<Int>,
        version: Long?,
        scope: List<Int>,
        ceiling: List<Int>,
        nextVersion: Long,
        presetKind: String?,
        evidence: String = "confirmed-v1",
        presetRevision: Int = OpenApiToken.PRESET_REVISION,
    ): Long

    @Query(value = "{ '_id': ?0, 'userId': ?1, 'scope': ?2, 'authorizationVersion': ?3 }", delete = true)
    fun revokeAuthorization(id: String, userId: String, previous: List<Int>, version: Long?): Long

    /**
     * 按 token_id + 用户查询,用于归属安全的撤销
     */
    fun findByIdAndUserId(id: String, userId: String): OpenApiToken?

    /**
     * 统计子账号 token 数量(配额校验用)
     */
    fun countByUserIdAndAccountId(userId: String, accountId: String): Long

    fun deleteAllByUserIdAndAccountId(userId: String, accountId: String)
}

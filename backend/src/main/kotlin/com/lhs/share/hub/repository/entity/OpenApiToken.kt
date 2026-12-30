package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.Indexed
import org.springframework.data.mongodb.core.mapping.Document
import java.io.Serializable
import java.time.Instant

/**
 * 第三方 API Token(HubBackend.open_api_token)
 *
 * userId 引用 MaaBackend.maa_user.userId,跨库无法 join。token 为
 * 带前缀的 SHA-256 摘要（旧行待迁移）,唯一索引保证不重复;scope 存 OpenApiPermission.code 列表。
 * encryptedSecret 保存供本人再次复制的 AES-GCM 密文。
 */
@Document("open_api_token")
data class OpenApiToken(
    @Id
    val id: String? = null,
    /**
     * 归属用户 id(引用 MaaBackend.maa_user.userId),来自 JWT,绝不由前端传入
     */
    @Indexed
    val userId: String,
    /**
     * Token 绑定的统一子账号 id(库存 × 密探共用)
     */
    @Indexed
    val accountId: String,
    /**
     * @deprecated 旧版按账号域(INVENTORY/OPERATOR)标记;自统一子账号起不再参与任何判定,
     * 可访问域完全由 [scope] 决定。历史行保留该字段仅为兼容旧文档,读取一律忽略。
     */
    @Deprecated("Token 域由 scope 决定,kind 已退役")
    val kind: String? = null,
    /**
     * 用于查找的摘要，兼容迁移前的旧行
     */
    @Indexed(unique = true)
    val token: String,
    /**
     * 授权范围,存 OpenApiPermission.code
     */
    val scope: List<Int>,
    /**
     * 备注,可空
     */
    val remark: String?,
    /**
     * 创建时间
     */
    val createTime: Instant = Instant.now(),
    /**
     * 最近使用时间,可空
     */
    val lastUsedAt: Instant? = null,
    val encryptedSecret: String? = null,

    val presetKind: String? = null,
    val grantedScopes: List<Int>? = null,
    val authorizationVersion: Long? = null,
    val grantEvidence: String? = null,
    val presetRevision: Int? = null,
) : Serializable {
    companion object {
        const val PRESET_REVISION = 1
    }
}

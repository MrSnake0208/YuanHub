package com.lhs.share.hub.repository.entity

import com.fasterxml.jackson.annotation.JsonIgnore
import com.fasterxml.jackson.annotation.JsonProperty
import org.springframework.data.annotation.Id
import org.springframework.data.mongodb.core.index.CompoundIndex
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("operator_catalog")
@CompoundIndex(name = "idx_op_catalog_id_unique", def = "{'operatorId': 1}", unique = true)
data class OperatorCatalogEntity(
    // Mongo 内部 _id，不应作为业务 id 暴露给客户端（前端契约里 id 即密探 id）。
    @JsonIgnore @Id val id: String? = null,
    // 序列化为 id，与目录契约 { id, name, ... } 一致；否则客户端会误用 Mongo _id。
    @JsonProperty("id") val operatorId: String,
    val name: String,
    val alias: String? = null,
    val rarity: Int,
    // 第三项奇闻的管理员维护展示名称；上限和 oddity schema 均由服务端按 rarity 派生。
    val specialOddityName: String? = null,
    val prof: List<String>,
    val subProf: List<String>,
    val games: List<String>,
    val discs: List<OperatorDiscCatalog>,
    val starStones: List<OperatorStarStoneCatalog>,
    // SP 形态的"本体"密探 id（如 史子眇·赴烛 -> 史子眇）；普通密探为 null。
    val spOf: String? = null,
    // 密探头像 webp 相对路径（如 "/avatar/char_001_yangxiu.webp"）；未上传为 null。
    // 只能经管理员上传/删除头像接口写入，非自由文本字段。
    val avatar: String? = null,
    val avatarSha256: String? = null,
    // 140×140 透明心纸 PNG，仅经管理员上传/删除接口维护。
    val xinzhi: String? = null,
    val xinzhiSha256: String? = null,
    // 原始透明 PNG 立绘，仅经管理员上传/删除接口维护。
    val portrait: String? = null,
    val portraitSha256: String? = null,
    val catalogVersion: String,
    val createdAt: Instant = Instant.now(),
    val xinzhiLink: String? = null,
    val portraitLink: String? = null,
    val portraitCrop: PortraitCrop? = null,
    val avatarLink: String? = null,
    val avatarCrop: AvatarCrop? = null,
)

// 以整张图为单位，允许裁切窗口越过图边，超出部分留空。
data class PortraitCrop(
    @param:JsonProperty("x") val x: Double,
    @param:JsonProperty("y") val y: Double,
    @param:JsonProperty("w") val w: Double,
    @param:JsonProperty("h") val h: Double,
    @param:JsonProperty("feather") val feather: Double = 0.18,
    @param:JsonProperty("left") val left: Double = 0.0,
    @param:JsonProperty("right") val right: Double = 0.0,
    @param:JsonProperty("clipTop") @get:JsonProperty("clipTop") val clipTop: Double = 0.0,
    @param:JsonProperty("clipBottom") @get:JsonProperty("clipBottom") val clipBottom: Double = 0.0,
) {
    fun valid() = validWindow(x, y, w, h) &&
        feather in 0.0..0.5 && left >= 0 && right >= 0 && left + right < 1 &&
        clipTop >= 0 && clipBottom >= 0 && clipTop + clipBottom < 1
}

data class AvatarCrop(
    @param:JsonProperty("x") val x: Double,
    @param:JsonProperty("y") val y: Double,
    @param:JsonProperty("w") val w: Double,
    @param:JsonProperty("h") val h: Double,
    @param:JsonProperty("mask") val mask: String = "228x366",
    @param:JsonProperty("custom") val custom: Boolean = false,
) {
    fun valid() = validWindow(x, y, w, h) && (mask == "228x366" || mask == "192x192")
}

private fun validWindow(x: Double, y: Double, w: Double, h: Double) =
    x.isFinite() && y.isFinite() && w.isFinite() && h.isFinite() && w > 0 && h > 0

data class OperatorDiscCatalog(
    val otName: String,
    val abbreviation: String? = null,
    val color: String? = null,
    val desp: String? = null,
    val aliases: List<String>? = null,
    val despAliases: List<String>? = null,
)

fun OperatorCatalogEntity.discByName(name: String): OperatorDiscCatalog? =
    discs.firstOrNull { it.otName == name } ?: discs.firstOrNull { name in it.aliases.orEmpty() }

data class OperatorStarStoneCatalog(val name: String, val type: String)

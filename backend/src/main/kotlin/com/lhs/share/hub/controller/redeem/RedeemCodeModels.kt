package com.lhs.share.hub.controller.redeem

import com.fasterxml.jackson.annotation.JsonInclude
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.node.MissingNode
import com.lhs.share.hub.repository.entity.RedeemCode
import io.swagger.v3.oas.annotations.media.Schema
import java.time.Instant
import java.time.LocalDate

data class CreateRedeemCodeRequest(
    val game: String,
    val code: String,
    val rewards: String = "",
    val sourceNote: String? = null,
    val sourceUrl: String? = null,
    val startAt: Instant? = null,
    val expireAt: Instant? = null,
    val enabled: Boolean? = true,
    val eventId: String? = null,
)

data class UpdateRedeemCodeRequest(
    val expectedVersion: JsonNode?,
    val rewards: String = "",
    val sourceNote: String? = null,
    val sourceUrl: String? = null,
    val startAt: Instant? = null,
    val expireAt: Instant? = null,
    @field:Schema(type = "string", nullable = true)
    val eventId: JsonNode? = MissingNode.getInstance(),
)

data class SetRedeemCodeEnabledRequest(val expectedVersion: JsonNode?, val enabled: Boolean?)

data class RedeemCodeLine(val code: String? = null, val rewards: String? = null)

data class BatchRedeemCodesRequest(
    val game: String,
    val items: List<RedeemCodeLine?>,
    val sourceNote: String? = null,
    val sourceUrl: String? = null,
    val startAt: Instant? = null,
    val expireAt: Instant? = null,
    val enabled: Boolean? = true,
    val eventId: String? = null,
)

data class BatchRedeemCodeResult(
    val row: Int,
    val code: String,
    val rewards: String,
    val status: String,
    val id: String? = null,
    val message: String? = null,
)

data class PlayerRedeemCode(
    val id: String,
    val game: String,
    val code: String,
    val rewards: String,
    val expireAt: Instant?,
    @get:JsonInclude(JsonInclude.Include.NON_NULL) val redeemed: Boolean?,
    val eventId: String?,
    val eventDate: LocalDate?,
)

data class RedeemCodeState(val codeId: String, val redeemed: Boolean)

data class AdminRedeemCode(val item: RedeemCode, val status: String)

data class RedeemCodeList<T>(val items: List<T>)

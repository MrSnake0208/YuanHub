package com.lhs.share.hub.controller.operator.response

import com.fasterxml.jackson.annotation.JsonInclude
import com.fasterxml.jackson.annotation.JsonUnwrapped

data class GarrisonOptionsResponse(
    val ruleVersion: String?,
    val starStateGeneration: Long,
    val starStateRevision: Long,
    val starLoadoutGeneration: Long,
    val starLoadoutRevision: Long,
    val supportSearchSkipped: Boolean,
    val stonePool: List<GarrisonPoolEntry>,
    val results: List<GarrisonTargetResult>,
)

data class GarrisonTargetResult(
    val operatorId: String,
    val stat: String,
    val threshold: Int,
    val status: String,
    val currentValue: Long? = null,
    val reason: String? = null,
    val options: List<GarrisonOption> = emptyList(),
    @get:JsonInclude(JsonInclude.Include.NON_EMPTY)
    val assumedFields: List<String> = emptyList(),
)

data class GarrisonOption(
    val value: Long,
    val attack: Long,
    val hp: Long,
    val stones: List<GarrisonStone>,
    val changeCount: Int,
    @get:JsonInclude(JsonInclude.Include.NON_EMPTY)
    val assumedFields: List<String> = emptyList(),
)

data class GarrisonStone(val name: String, val level: Int, val breakthroughStage: Int) {
    val key = "$name|$level|$breakthroughStage"
    val quality = "orange"
}

data class GarrisonPoolEntry(@get:JsonUnwrapped val stone: GarrisonStone, val count: Int)

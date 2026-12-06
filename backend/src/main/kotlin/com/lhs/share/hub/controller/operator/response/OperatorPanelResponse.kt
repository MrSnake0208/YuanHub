package com.lhs.share.hub.controller.operator.response

import com.fasterxml.jackson.annotation.JsonInclude

/** Only final values are public; rule rows, sums and source identifiers never leave the service. */
data class OperatorPanelResponse(
    val status: String,
    val attack: Long? = null,
    val hp: Long? = null,
    val missingFields: List<String> = emptyList(),
    val reason: String? = null,
    val ruleVersion: String? = null,
    @get:JsonInclude(JsonInclude.Include.NON_EMPTY)
    val assumedFields: List<String> = emptyList(),
)

package com.lhs.share.hub.controller.report.request

data class FeedbackAccessUpdateRequest(
    val receiveCategories: Set<String>? = null,
    val manageCategories: Set<String>? = null,
    val receiveAreas: Set<String>? = null,
    val manageAreas: Set<String>? = null,
    val feedbackRoles: Set<String>? = null,
    val operatorAreas: Set<String>? = null,
    val ownerAreas: Set<String>? = null,
    val scopeAreas: Set<String>? = null,
    val notificationAreas: Set<String>? = null,
    val expectedRevision: String? = null,
)

package com.lhs.share.hub.controller.report.response

import java.time.Instant

data class FeedbackAreaOptionResponse(
    val key: String,
    val label: String,
    val builtinKey: String? = null,
    val hidden: Boolean = false,
)

data class CurrentFeedbackAccessResponse(
    val superAdmin: Boolean,
    val receiveAreas: Set<String>,
    val manageAreas: Set<String>,
    val availableAreas: List<FeedbackAreaOptionResponse>,
    val feedbackRoles: Set<String> = emptySet(),
    val operatorAreas: Set<String> = emptySet(),
    val availableWorkAreas: List<FeedbackAreaOptionResponse> = emptyList(),
    val receiveCategories: Set<String> = receiveAreas,
    val manageCategories: Set<String> = manageAreas,
    val availableCategories: List<FeedbackAreaOptionResponse> = availableAreas,
    val ownerAreas: Set<String> = emptySet(),
    val categoryCatalog: List<FeedbackAreaOptionResponse> = availableAreas,
)

data class FeedbackAccessGrantResponse(
    val userId: String,
    val userName: String,
    val receiveAreas: Set<String>,
    val manageAreas: Set<String>,
    val updatedBy: String?,
    val updatedAt: Instant?,
    val feedbackRoles: Set<String> = emptySet(),
    val operatorAreas: Set<String> = emptySet(),
    val receiveCategories: Set<String> = receiveAreas,
    val manageCategories: Set<String> = manageAreas,
    val ownerAreas: Set<String> = emptySet(),
    val revision: String = "legacy",
    val editable: Boolean = true,
    val notificationAreas: Set<String> = receiveAreas,
)

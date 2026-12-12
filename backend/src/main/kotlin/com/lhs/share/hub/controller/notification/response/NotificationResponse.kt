package com.lhs.share.hub.controller.notification.response

import com.fasterxml.jackson.annotation.JsonInclude
import com.fasterxml.jackson.annotation.JsonProperty
import java.time.Instant

/**
 * 通知响应
 */
@JsonInclude(JsonInclude.Include.NON_NULL)
data class NotificationResponse(
    val id: String,
    val kind: String,
    val title: String,
    val body: String,
    @JsonProperty("ref_type")
    val refType: String,
    @JsonProperty("ref_id")
    val refId: String,
    @JsonProperty("read_at")
    val readAt: Instant?,
    @JsonProperty("created_at")
    val createdAt: Instant,
    val side: String,
    @JsonProperty("can_view_ticket")
    val canViewTicket: Boolean?,
    @JsonProperty("event_count")
    val eventCount: Int,
    val events: List<NotificationEventResponse>,
    @JsonProperty("feedback_summary")
    val feedbackSummary: String?,
    val product: String?,
    @JsonProperty("category_label")
    val categoryLabel: String?,
    @JsonProperty("reporter_name")
    val reporterName: String?,
    @JsonProperty("feedback_status")
    val feedbackStatus: String?,
)

@JsonInclude(JsonInclude.Include.NON_NULL)
data class NotificationEventResponse(
    val kind: String,
    val actor: String?,
    val summary: String,
    @JsonProperty("created_at")
    val createdAt: Instant,
)

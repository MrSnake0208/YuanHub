package com.lhs.share.hub.repository.entity

import org.springframework.data.annotation.Id
import org.springframework.data.annotation.Version
import org.springframework.data.mongodb.core.mapping.Document
import java.time.Instant

@Document("activity_calendar_rewards")
data class ActivityCalendarRewardList(
    @Id val eventId: String,
    val text: String,
    val groups: List<CalendarRewardGroup>,
    val updatedBy: String,
    val updatedAt: Instant,
    @Version val version: Long? = null,
)

@Document("activity_calendar_reward_revisions")
data class ActivityCalendarRewardRevision(
    @Id val id: String,
    val eventId: String,
    val version: Long,
    val text: String,
    val groups: List<CalendarRewardGroup>,
    val updatedBy: String,
    val updatedAt: Instant,
)

data class CalendarRewardGroup(val title: String, val items: List<CalendarRewardItem>)

data class CalendarRewardItem(val id: String, val type: String, val name: String, val amount: String)

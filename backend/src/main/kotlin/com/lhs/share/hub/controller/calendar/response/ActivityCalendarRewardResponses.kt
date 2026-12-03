package com.lhs.share.hub.controller.calendar.response

import com.lhs.share.hub.repository.entity.CalendarRewardGroup
import com.lhs.share.hub.repository.entity.CalendarRewardItem
import java.time.Instant

data class CalendarRewardDisplay(val groups: List<CalendarRewardGroup>, val updatedAt: Instant?)

data class CalendarRewardEditorResponse(
    val event: ActivityCalendarItem,
    val text: String,
    val version: Long?,
    val updatedBy: String?,
    val updatedAt: Instant?,
    val copySources: List<CalendarRewardCopySource>,
)

data class CalendarRewardCopySource(val event: ActivityCalendarItem, val count: Int)

data class CalendarRewardTextResponse(val text: String)

data class CalendarRewardSaved(val version: Long, val text: String, val updatedAt: Instant)

data class CalendarRewardTextError(val line: Int, val message: String)

data class CalendarRewardPreview(
    val errors: List<CalendarRewardTextError>,
    val addedCount: Int = 0,
    val removed: List<CalendarRewardItem> = emptyList(),
    val affectedPlayers: Int = 0,
)

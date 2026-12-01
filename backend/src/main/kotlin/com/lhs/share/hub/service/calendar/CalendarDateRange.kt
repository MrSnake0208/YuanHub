package com.lhs.share.hub.service.calendar

import java.time.LocalDate

internal val CALENDAR_DATE_PATTERN = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}")
private val CALENDAR_TIME_PATTERN = Regex("(?:[01][0-9]|2[0-3]):[0-5][0-9]")

internal fun validateCalendarRange(startDate: LocalDate, endDate: LocalDate?, startTime: String?, endTime: String?) {
    if (endDate != null && endDate < startDate) throw calendarInvalid("结束日期不能早于开始日期", "end_date")
    if (endDate == null && endTime != null) throw calendarInvalid("未填写结束日期时不能填写结束时间", "end_time")
    if (endDate != null && (startTime == null) != (endTime == null)) {
        throw calendarInvalid("开始和结束时间须成对填写", if (startTime == null) "start_time" else "end_time")
    }
    for ((field, time) in listOf("start_time" to startTime, "end_time" to endTime)) {
        if (time != null && !CALENDAR_TIME_PATTERN.matches(time)) throw calendarInvalid("时间须为HH:mm", field)
    }
    if (startDate == endDate && startTime != null && endTime != null && endTime < startTime) {
        throw calendarInvalid("结束时间不能早于开始时间", "end_time")
    }
}

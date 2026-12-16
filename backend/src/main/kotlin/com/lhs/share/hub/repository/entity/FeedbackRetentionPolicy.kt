package com.lhs.share.hub.repository.entity

import com.lhs.share.controller.response.ApiResultException
import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset

internal fun FeedbackTicket.retained(now: Instant = Instant.now()): Boolean =
    if (source == "maayuan_diagnostic") {
        createdAt.plus(Duration.ofDays(90)).isAfter(now)
    } else {
        closedAt?.atZone(ZoneOffset.UTC)?.plusYears(1)?.toInstant()?.isAfter(now) != false
    }

internal fun FeedbackTicket.requireRetained() {
    if (!retained()) throw ApiResultException(404, "工单已过保留期")
}

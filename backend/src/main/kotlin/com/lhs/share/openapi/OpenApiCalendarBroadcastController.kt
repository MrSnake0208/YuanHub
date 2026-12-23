package com.lhs.share.openapi

import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.hub.service.calendar.ActivityCalendarService
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.CacheControl
import org.springframework.http.HttpHeaders
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RequestHeader
import org.springframework.web.bind.annotation.RestController
import java.security.MessageDigest
import java.time.Instant

@RestController
class OpenApiCalendarBroadcastController(
    private val calendar: ActivityCalendarService,
    @param:Value("\${openapi.calendar-broadcast-key:}") private val key: String,
) {
    @AccessLimit(times = 60, second = 60, byIp = true)
    @GetMapping("/open-api/calendar/broadcast", produces = ["application/json"])
    fun broadcast(@RequestHeader headers: HttpHeaders): ResponseEntity<ApiResult<Any>> {
        if (key.isBlank()) {
            return ResponseEntity.status(503).body(ApiResult.fail(503, "活动播报开放接口未启用"))
        }
        val supplied = headers[HttpHeaders.AUTHORIZATION]?.singleOrNull()
            ?.takeIf { it.startsWith("Bearer ", ignoreCase = true) }?.substringAfter(' ')
        if (supplied == null || !MessageDigest.isEqual(key.toByteArray(), supplied.toByteArray())) {
            return ResponseEntity.status(401).header(HttpHeaders.WWW_AUTHENTICATE, "Bearer")
                .body(ApiResult.fail(401, "活动播报读取 Key 缺失或无效"))
        }
        val items = calendar.adminItems(null, null, null, null, null, null).items.map { row ->
            val item = row.item
            val fields = mutableMapOf<String, Any?>("id" to item.id, "game" to item.game, "enabled" to row.enabled)
            if (row.enabled) {
                fields["source_type"] = item.sourceType
                fields["title"] = item.title
                fields["category"] = item.category
                fields["subtype"] = item.subtype
                fields["start_date"] = item.startDate
                fields["end_date"] = item.endDate
                fields["start_at"] = item.startAt
                fields["end_at"] = item.endAt
                fields["time_zone"] = item.timeZone
            }
            fields
        }
        val snapshot = mapOf("generated_at" to Instant.now(), "complete" to true, "items" to items)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(ApiResult.success(snapshot))
    }
}

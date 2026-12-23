package com.lhs.share.openapi

import com.lhs.share.hub.controller.calendar.response.ActivityCalendarAdminItem
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarAdminResponse
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarItem
import com.lhs.share.hub.controller.calendar.response.ActivityCalendarSourceType
import com.lhs.share.hub.repository.entity.ActivityCalendarCategory
import com.lhs.share.hub.service.calendar.ActivityCalendarService
import io.mockk.Called
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import java.time.LocalDate

@Tag("integration")
class OpenApiCalendarBroadcastContractTest {
    private val calendar = mockk<ActivityCalendarService>()
    private val path = "/open-api/calendar/broadcast"
    private fun mvc(key: String) = MockMvcBuilders.standaloneSetup(OpenApiCalendarBroadcastController(calendar, key)).build()

    @Test
    fun `rejects disabled missing wrong and duplicate credentials before reading`() {
        mvc(" ").perform(get(path)).andExpect(status().isServiceUnavailable)
        val app = mvc("key")
        app.perform(get(path)).andExpect(status().isUnauthorized)
        app.perform(get(path).header("Authorization", "Bearer catalog")).andExpect(status().isUnauthorized)
        app.perform(get(path).header("Authorization", "Bearer key", "Bearer other")).andExpect(status().isUnauthorized)
        verify { calendar wasNot Called }
    }

    @Test
    fun `exposes only schedule fields and disabled identities`() {
        val item = ActivityCalendarItem(
            "event", ActivityCalendarSourceType.MANUAL, null, "如鸢", "活动", ActivityCalendarCategory.ACTIVITY,
            LocalDate.of(2026, 1, 1), description = "internal",
        )
        val row = ActivityCalendarAdminItem(item, false, true, 1, "note", "author", null, null, null)
        every { calendar.adminItems(null, null, null, null, null, null) } returns
            ActivityCalendarAdminResponse(listOf(row, row.copy(item = item.copy(id = "off"), enabled = false)))
        mvc("key").perform(get(path).header("Authorization", "Bearer key"))
            .andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "no-store"))
            .andExpect(jsonPath("$.data.complete").value(true))
            .andExpect(jsonPath("$.data.items[0].title").value("活动"))
            .andExpect(jsonPath("$.data.items[0].description").doesNotExist())
            .andExpect(jsonPath("$.data.items[0].created_by").doesNotExist())
            .andExpect(jsonPath("$.data.items[1].enabled").value(false))
            .andExpect(jsonPath("$.data.items[1].title").doesNotExist())
    }
}

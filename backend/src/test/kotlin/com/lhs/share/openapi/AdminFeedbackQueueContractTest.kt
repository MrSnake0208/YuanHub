package com.lhs.share.openapi

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.handler.GlobalExceptionHandler
import com.lhs.share.hub.controller.report.AdminFeedbackController
import com.lhs.share.hub.controller.report.FeedbackAccessController
import com.lhs.share.hub.controller.report.FeedbackReportController
import com.lhs.share.hub.controller.report.response.FeedbackParkingResponse
import com.lhs.share.hub.controller.report.response.FeedbackReportListItem
import com.lhs.share.hub.controller.report.response.FeedbackReportListResponse
import com.lhs.share.hub.controller.report.response.FeedbackReportResponse
import com.lhs.share.hub.service.report.FeedbackReportService
import com.lhs.share.repository.entity.MaaUser
import com.lhs.share.service.UserService
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.hamcrest.Matchers.nullValue
import org.junit.jupiter.api.Test
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import java.time.Instant

class AdminFeedbackQueueContractTest {
    private val reports = mockk<FeedbackReportService>()
    private val helper = mockk<AuthenticationHelper>()
    private val users = mockk<UserService>()
    private val controllers = arrayOf(
        AdminFeedbackController(mockk(), reports, mockk(), helper, users),
        FeedbackReportController(reports, mockk(), helper),
        FeedbackAccessController(mockk(), helper),
    )
    private val mvc = MockMvcBuilders.standaloneSetup(*controllers)
        .setControllerAdvice(GlobalExceptionHandler())
        .setMessageConverters(
            MappingJackson2HttpMessageConverter(
                jacksonObjectMapper().registerModule(JavaTimeModule()).setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE),
            ),
        )
        .build()

    @Test
    fun `queue ignores legacy mine and forwards board filters sorting and legacy needsReply`() {
        every { helper.requireUserId() } returns "operator"
        every {
            reports.list(
                any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(),
                needsReply = true, managementQueue = true,
            )
        } returns
            FeedbackReportListResponse(emptyList(), 0, 2, 20, false, "createdAt", "asc")

        mvc.perform(
            get("/v1/admin/feedback/queue")
                .param("queue", "CLAIMED").param("page", "2").param("workArea", "STAR")
                .param("mine", "true").param("needsReply", "true")
                .param("type", "EXPERIENCE").param("q", "保存")
                .param("sortBy", "createdAt").param("sortOrder", "asc"),
        ).andExpect(status().isOk)

        verify(exactly = 1) {
            reports.list(
                "operator", 2, 20, null, "EXPERIENCE", "STAR", null, false, null, "保存", "createdAt", "asc", "CLAIMED",
                needsReply = true, managementQueue = true,
            )
        }
    }

    @Test
    fun `queue keeps the existing sorting defaults when parameters are absent`() {
        every { helper.requireUserId() } returns "operator"
        every {
            reports.list(any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), any(), managementQueue = true)
        } returns
            FeedbackReportListResponse(listOf(listItem()), 1, 1, 20, false, "updatedAt", "desc")

        mvc.perform(get("/v1/admin/feedback/queue")).andExpect(status().isOk)
            .andExpect(jsonPath("$.data.reports[0].id").value("rpt_1"))
            .andExpect(jsonPath("$.data.reports[0].reporter_email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].reporter.email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].workflow_stage").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].operator_assignee_user_id").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].operator_assignee_name").doesNotHaveJsonPath())

        verify {
            reports.list(
                "operator",
                1,
                20,
                null,
                null,
                null,
                null,
                false,
                null,
                null,
                "updatedAt",
                "desc",
                "PENDING",
                managementQueue = true,
            )
        }
        verify(exactly = 0) { users.findByUsersId(any()) }
    }

    @Test
    fun `assignment endpoints are no longer mapped`() {
        val routes = MockMvcBuilders.standaloneSetup(*controllers).build()
        listOf("claim", "assign", "handoff", "return").forEach {
            routes.perform(post("/v1/admin/feedback/rpt_1/$it")).andExpect(status().isNotFound)
        }
        routes.perform(get("/v1/admin/feedback/rpt_1/assignees")).andExpect(status().isNotFound)
    }

    @Test
    fun `management queue accepts PARKED and returns parking metadata and total`() {
        every { helper.requireUserId() } returns "operator"
        val parked = listItem().copy(parking = FeedbackParkingResponse(Instant.EPOCH, "UPSTREAM", "operator", "运营"))
        every {
            reports.list(
                "operator",
                1,
                20,
                null,
                null,
                null,
                null,
                false,
                null,
                null,
                "updatedAt",
                "desc",
                "PARKED",
                managementQueue = true,
            )
        } returns FeedbackReportListResponse(listOf(parked), 1, 1, 20, false, "updatedAt", "desc")

        mvc.perform(get("/v1/admin/feedback/queue").param("queue", "PARKED"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.total").value(1))
            .andExpect(jsonPath("$.data.reports[0].parking.reason").value("UPSTREAM"))
    }

    @Test
    fun `authorized management detail returns only the reporter email and keeps the flat contract`() {
        every { helper.requireUserId() } returns "operator"
        every { reports.getById("operator", "rpt_1", adminMode = true, includeParking = true) } returns
            detail().copy(parking = FeedbackParkingResponse(Instant.EPOCH, "BACKLOG", "operator", "运营"))
        every { users.findByUsersId(listOf("reporter")) } returns UserService.UserDict(
            listOf(MaaUser("reporter", "提交人", "reporter@example.test", "test-password")),
        )

        mvc.perform(get("/v1/admin/feedback/rpt_1"))
            .andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "no-store"))
            .andExpect(jsonPath("$.data.id").value("rpt_1"))
            .andExpect(jsonPath("$.data.reporter.user_name").value("提交人"))
            .andExpect(jsonPath("$.data.reporter_email").value("reporter@example.test"))
            .andExpect(jsonPath("$.data.parking.reason").value("BACKLOG"))
            .andExpect(jsonPath("$.data.detail").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.workflow_stage").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.operator_assignee_user_id").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.operator_assignee_name").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.viewer_can_take_over").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.password").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reporter.password").doesNotHaveJsonPath())
    }

    @Test
    fun `management detail returns null for a reporter without email`() {
        every { helper.requireUserId() } returns "operator"
        every { reports.getById("operator", "rpt_1", adminMode = true, includeParking = true) } returns detail()
        every { users.findByUsersId(listOf("reporter")) } returns UserService.UserDict(emptyList())

        mvc.perform(get("/v1/admin/feedback/rpt_1"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.reporter_email").hasJsonPath())
            .andExpect(jsonPath("$.data.reporter_email").value(nullValue()))
    }

    @Test
    fun `management detail never looks up an email when ticket access is denied`() {
        every { helper.requireUserId() } returns "reporter"
        every { reports.getById("reporter", "rpt_1", adminMode = true, includeParking = true) } throws ApiResultException(403, "没有后台查看权限")

        mvc.perform(get("/v1/admin/feedback/rpt_1"))
            .andExpect(jsonPath("$.status_code").value(403))
            .andExpect(jsonPath("$.data.reporter_email").doesNotHaveJsonPath())
        verify(exactly = 0) { users.findByUsersId(any()) }
    }

    @Test
    fun `player detail and list omit the email even for the reporter`() {
        every { helper.requireUserId() } returns "reporter"
        every { reports.getById("reporter", "rpt_1", adminMode = false) } returns detail()
        every { reports.list("reporter", 1, 20, null, null, null, null, true, null, null, "createdAt", "desc") } returns
            FeedbackReportListResponse(listOf(listItem()), 1, 1, 20, true, "createdAt", "desc")

        mvc.perform(get("/v1/reports/rpt_1"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.reporter.id").value("reporter"))
            .andExpect(jsonPath("$.data.reporter_email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reporter.email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.parking").doesNotHaveJsonPath())
        mvc.perform(get("/v1/reports"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.reports[0].reporter_user_id").value("reporter"))
            .andExpect(jsonPath("$.data.reports[0].reporter_email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].reporter.email").doesNotHaveJsonPath())
            .andExpect(jsonPath("$.data.reports[0].parking").doesNotHaveJsonPath())
        verify(exactly = 0) { users.findByUsersId(any()) }
    }

    private fun detail() = FeedbackReportResponse(
        id = "rpt_1",
        type = "BUG",
        category = "STAR",
        area = "STAR",
        status = "OPEN",
        content = "反馈内容",
        messages = emptyList(),
        hasAdminReply = false,
        quota = FeedbackReportResponse.QuotaInfo(0, 3, true),
        viewerIsReporter = true,
        viewerCanManage = false,
        clientInfo = null,
        reporter = FeedbackReportResponse.UserInfo("reporter", "提交人"),
        handler = null,
        createdAt = Instant.EPOCH,
        updatedAt = Instant.EPOCH,
    )

    private fun listItem() = FeedbackReportListItem(
        id = "rpt_1",
        type = "BUG",
        category = "STAR",
        area = "STAR",
        status = "OPEN",
        content = "反馈内容",
        hasAdminReply = false,
        lastMessageSender = "REPORTER",
        lastReporterMessageId = null,
        lastReporterMessageCreatedAt = null,
        lastReporterMessageIndex = null,
        reporterUserId = "reporter",
        reporterName = "提交人",
        createdAt = Instant.EPOCH,
        updatedAt = Instant.EPOCH,
    )
}

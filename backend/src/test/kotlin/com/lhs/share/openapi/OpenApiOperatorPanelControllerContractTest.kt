package com.lhs.share.openapi

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.node.ObjectNode
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.handler.BetaExceptionHandler
import com.lhs.share.handler.OperatorExceptionHandler
import com.lhs.share.hub.controller.operator.response.OperatorPanelResponse
import com.lhs.share.hub.repository.OpenApiTokenRepository
import com.lhs.share.hub.repository.entity.OpenApiToken
import com.lhs.share.hub.service.operator.OperatorPanelService
import io.mockk.Called
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import java.util.Base64

@Tag("integration")
class OpenApiOperatorPanelControllerContractTest {
    private val repository = mockk<OpenApiTokenRepository>()
    private val tokens = OpenApiTokenService(
        repository,
        mockk { every { findByUserIdAndAccountId(any(), any()) } returns com.lhs.share.hub.repository.entity.SubAccount(userId = "u", accountId = "a", name = "A") },
        OpenApiTokenCipher(Base64.getEncoder().encodeToString(ByteArray(32))),
        mockk(relaxUnitFun = true),
        mockk(),
        mockk(relaxUnitFun = true),
    )
    private val panels = mockk<OperatorPanelService>()
    private val mapper = jacksonObjectMapper().setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
    private val betaErrors = BetaExceptionHandler()
    private val mvc = MockMvcBuilders.standaloneSetup(OpenApiOperatorPanelController(tokens, panels, betaErrors))
        .setControllerAdvice(OperatorExceptionHandler(), betaErrors)
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper)).build()
    private val current = """{"operator_ids":["op"]}"""
    private val preview = """{"operator_id":"op","huaji":{"owned":false,"stage":0},"oddities":{"hp":0,"attack":0}}"""
    private val requests = mapOf("current" to current, "preview" to preview)
    private val result = OperatorPanelResponse("calculated", 123, 456, ruleVersion = "test")

    @Test
    fun `both endpoints require a token`() {
        requests.forEach { (endpoint, body) ->
            request(endpoint, body).andExpect(status().isUnauthorized)
                .andExpect(jsonPath("$.error.code").value("unauthorized"))
        }
        verify { panels wasNot Called }
    }

    @Test
    fun `operator read scope alone cannot calculate panels`() {
        val bearer = token(OpenApiPermission.OPERATOR_READ)
        requests.forEach { (endpoint, body) ->
            request(endpoint, body, bearer).andExpect(status().isForbidden)
                .andExpect(jsonPath("$.error.code").value("forbidden"))
        }
        verify { panels wasNot Called }
    }

    @Test
    fun `both endpoints reject a supplied account id`() {
        val bearer = token(OpenApiPermission.OPERATOR_PANEL_READ)
        requests.keys.forEach { endpoint ->
            listOf("""{"account_id":"other-account"}""", """{"account_id":null}""").forEach { body ->
                request(endpoint, body, bearer).andExpect(status().isBadRequest)
                    .andExpect(jsonPath("$.error.code").value("invalid"))
                    .andExpect(jsonPath("$.error.field_path").value("account_id"))
            }
        }
        verify { panels wasNot Called }
    }

    @Test
    fun `both calculations receive the token owner and account`() {
        val bearer = token(OpenApiPermission.OPERATOR_PANEL_READ)
        stubPanels()

        request("current", current, bearer).andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "no-store"))
            .andExpect(jsonPath("$.data.op.attack").value(123))
        request("preview", preview, bearer).andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "no-store"))
            .andExpect(jsonPath("$.data.rule_version").value("test"))
    }

    @Test
    fun `legacy remark cannot prove consent for the panel scope`() {
        val bearer = token(
            OpenApiPermission.INVENTORY_READ,
            OpenApiPermission.INVENTORY_WRITE,
            OpenApiPermission.OPERATOR_SCAN_WRITE,
            remark = "YuanAssist",
        )

        requests.forEach { (endpoint, body) ->
            request(endpoint, body, bearer).andExpect(status().isForbidden)
        }
    }

    private fun stubPanels() {
        val boundCurrent = mapper.readValue(current, ObjectNode::class.java).put("account_id", "token-account")
        val boundPreview = mapper.readValue(preview, ObjectNode::class.java).put("account_id", "token-account")
        every { panels.current("token-owner", boundCurrent) } returns mapOf("op" to result)
        every { panels.preview("token-owner", boundPreview) } returns result
    }

    private fun token(vararg scopes: OpenApiPermission, remark: String? = null): String {
        val secret = "test-connection-code"
        val digest = OpenApiTokenCipher.digest(secret)
        every { repository.findByToken(digest) } returns OpenApiToken(
            id = "token-id",
            userId = "token-owner",
            accountId = "token-account",
            token = digest,
            scope = scopes.map { it.code },
            remark = remark,
        )
        return "Bearer $secret"
    }

    private fun request(endpoint: String, body: String, bearer: String? = null) = mvc.perform(
        post("/open-api/operator/panel/$endpoint").param("account_id", "other-account")
            .contentType(MediaType.APPLICATION_JSON).content(body)
            .apply { if (bearer != null) header("Authorization", bearer) },
    )
}

package com.lhs.share.openapi

import com.lhs.share.hub.controller.operator.response.OperatorShareViewResponse
import com.lhs.share.hub.service.operator.OperatorShareService
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.BeforeEach
import org.mockito.ArgumentMatchers
import org.springframework.data.redis.core.StringRedisTemplate
import org.springframework.data.redis.core.script.RedisScript
import org.mockito.Mockito.`when`
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.test.context.bean.override.mockito.MockitoBean
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.patch
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.put
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import java.time.Instant

@org.springframework.test.context.ActiveProfiles("test")
@SpringBootTest(
    properties = [
        "spring.data.mongodb.uri=mongodb://127.0.0.1:1/yuanhub_test_unit?serverSelectionTimeoutMS=50&connectTimeoutMS=50",
        "spring.data.mongodb.auto-index-creation=false",
    ],
)
@AutoConfigureMockMvc
class OperatorShareSecurityTest {
    @org.springframework.test.context.bean.override.mockito.MockitoBean
    lateinit var betaService: com.lhs.share.hub.service.beta.BetaService

    @Autowired
    lateinit var mockMvc: MockMvc

    @MockitoBean
    lateinit var shareService: OperatorShareService

    @MockitoBean
    lateinit var starShares: com.lhs.share.hub.service.star.StarShareService

    @MockitoBean lateinit var limits: StringRedisTemplate

    private fun rateResult(): Long? =
        limits.execute(ArgumentMatchers.any<RedisScript<Long?>>(), ArgumentMatchers.anyList<String>(), ArgumentMatchers.eq("60"))

    @BeforeEach
    fun rateLimitAvailable() {
        `when`(rateResult()).thenReturn(1L)
    }

    @Test
    fun `unavailable rate service refuses both public methods without reading a profile`() {
        `when`(rateResult()).thenReturn(null)
        mockMvc.perform(get("/v1/operator/share/view/code")).andExpect(status().isServiceUnavailable)
        mockMvc.perform(post("/v1/star/share/view").contentType("application/json").content("""{"code":"code"}"""))
            .andExpect(status().isServiceUnavailable)
        org.mockito.Mockito.verifyNoInteractions(shareService, starShares)
    }

    @Test
    fun `only exact anonymous body reads accept one code and never echo malformed credentials`() {
        `when`(shareService.view("code")).thenReturn(OperatorShareViewResponse("代号鸢", "v", null, emptyMap()))
        `when`(starShares.view("code")).thenReturn(
            com.lhs.share.hub.controller.star.response.StarShareResponse("如鸢", listOf("star"), false, null, emptyList()),
        )
        for (scope in listOf("operator", "star")) {
            val path = "/v1/$scope/share/view"
            mockMvc.perform(post(path).contentType("application/json").content("""{"code":"code"}"""))
                .andExpect(status().isOk).andExpect(header().string("Referrer-Policy", "no-referrer"))
                .andExpect(jsonPath("$.data.account_id").doesNotExist())
            for (body in listOf("""{"code":"code","user_id":"other"}""", """{"code":"code","code":"other"}""",
                """{"code":3}""", """{"code":"code"} {}""", "x".repeat(2049))) {
                mockMvc.perform(post(path).contentType("application/json").content(body))
                    .andExpect(status().isNotFound).andExpect(jsonPath("$.error.code").value("share_not_found"))
            }
            mockMvc.perform(post("$path/extra").contentType("application/json").content("{}"))
                .andExpect(status().isUnauthorized)
        }
        for (action in listOf("/v1/accounts/share/v2/preview-content", "/v1/accounts/share/v2/confirm-content",
            "/v1/accounts/share/v2/confirm-view", "/user/share-revocation/verify", "/user/share-revocation/confirm")) {
            mockMvc.perform(post(action).contentType("application/json").content("{}")).andExpect(status().isUnauthorized)
        }
        org.mockito.Mockito.verify(shareService).view("code")
        org.mockito.Mockito.verify(starShares).view("code")
    }

    @Test
    fun `anonymous viewers cannot enable tag publication`() {
        mockMvc.perform(
            patch("/v1/accounts/share").param("account_id", "a").contentType("application/json")
                .content("""{"scope":"operator_tags","enabled":true}"""),
        ).andExpect(status().isUnauthorized)
        org.mockito.Mockito.verifyNoInteractions(shareService)
    }

    @Test
    fun `star views are public but account share commands and private current state are not`() {
        `when`(
            starShares.view("star-code"),
        ).thenReturn(com.lhs.share.hub.controller.star.response.StarShareResponse("如鸢", listOf("star"), false, null, emptyList()))
        mockMvc.perform(get("/v1/star/share/view/star-code")).andExpect(status().isOk)
        mockMvc.perform(get("/v1/accounts/share").param("account_id", "a")).andExpect(status().isUnauthorized)
        mockMvc.perform(
            patch(
                "/v1/accounts/share",
            ).param("account_id", "a").contentType("application/json").content("""{"scope":"star","enabled":true}"""),
        ).andExpect(status().isUnauthorized)
        mockMvc.perform(post("/v1/accounts/share/regenerate").param("account_id", "a")).andExpect(status().isUnauthorized)
        mockMvc.perform(delete("/v1/accounts/share").param("account_id", "a")).andExpect(status().isUnauthorized)
        mockMvc.perform(get("/v1/star-state/current").param("account_id", "a")).andExpect(status().isUnauthorized)
        org.mockito.Mockito.verify(betaService, org.mockito.Mockito.never()).requireAccess(org.mockito.ArgumentMatchers.anyString())
    }

    @Test
    fun `only the view path is public`() {
        `when`(shareService.view("code")).thenReturn(
            OperatorShareViewResponse("代号鸢", "2026-09-03", Instant.EPOCH, emptyMap()),
        )

        mockMvc.perform(get("/v1/operator/share/view/code"))
            .andExpect(status().isOk)

        mockMvc.perform(get("/v1/operator/share").param("account_id", "acc_a"))
            .andExpect(status().isUnauthorized)
        mockMvc.perform(put("/v1/operator/share").param("account_id", "acc_a"))
            .andExpect(status().isUnauthorized)
        mockMvc.perform(post("/v1/operator/share/regenerate").param("account_id", "acc_a"))
            .andExpect(status().isUnauthorized)
        mockMvc.perform(delete("/v1/operator/share").param("account_id", "acc_a"))
            .andExpect(status().isUnauthorized)
    }
}

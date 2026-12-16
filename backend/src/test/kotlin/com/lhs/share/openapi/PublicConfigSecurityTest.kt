package com.lhs.share.openapi

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.security.AccessDeniedHandlerImpl
import com.lhs.share.config.security.AuthenticationEntryPointImpl
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.config.security.JwtAuthenticationTokenFilter
import com.lhs.share.config.security.SecurityConfig
import com.lhs.share.controller.SystemController
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.beta.BetaService
import com.lhs.share.hub.service.recruitment.RecruitmentAccessService
import com.lhs.share.service.ClientVersionStatistics
import com.lhs.share.service.DataTransferService
import com.lhs.share.service.jwt.JwtService
import com.lhs.share.service.jwt.LoginSessions
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.context.properties.EnableConfigurationProperties
import org.springframework.boot.test.autoconfigure.web.servlet.WebMvcTest
import org.springframework.context.annotation.Import
import org.springframework.data.redis.core.StringRedisTemplate
import org.springframework.test.context.ActiveProfiles
import org.springframework.test.context.bean.override.mockito.MockitoBean
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.header
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status

@ActiveProfiles("test")
@WebMvcTest(controllers = [SystemController::class], properties = ["YUANHUB_RELEASE_METADATA_TOKEN=release-fixture"])
@EnableConfigurationProperties(ShareProperties::class)
@Import(
    SecurityConfig::class,
    JwtAuthenticationTokenFilter::class,
    AuthenticationHelper::class,
    AuthenticationEntryPointImpl::class,
    AccessDeniedHandlerImpl::class,
    DataTransferService::class,
)
class PublicConfigSecurityTest {
    @Autowired lateinit var mvc: MockMvc

    @MockitoBean lateinit var statistics: ClientVersionStatistics

    @MockitoBean lateinit var loginSessions: LoginSessions

    @MockitoBean lateinit var jwtService: JwtService

    @MockitoBean lateinit var authorization: AdminAuthorizationService

    @MockitoBean lateinit var betaService: BetaService

    @MockitoBean lateinit var recruitmentAccessService: RecruitmentAccessService

    @MockitoBean lateinit var stringRedisTemplate: StringRedisTemplate

    @Test
    fun `only exact GET is anonymous and never returns private settings`() {
        val path = "/v1/public/config"
        mvc.perform(get(path))
            .andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "no-store"))
            .andExpect(jsonPath("$.status_code").value(200))
            .andExpect(jsonPath("$.data.schema_version").value(1))
            .andExpect(jsonPath("$.data.revision").value(FeatureSettings.current.publicConfig.revision))
            .andExpect(jsonPath("$.data.features.publicMediaUpload").isBoolean)
            .andExpect(jsonPath("$.data.features.externalAnalysis").isBoolean)
            .andExpect(jsonPath("$.data.features.onlineShare").value(FeatureSettings.current.shareMode.code))
            .andExpect(jsonPath("$.data.features.shareOperatorBox").isBoolean)
            .andExpect(jsonPath("$.data.features.shareStarBag").isBoolean)
            .andExpect(jsonPath("$.data.features.crossUserVisibility").isBoolean)
            .andExpect(jsonPath("$.data.features.thirdPartyConnections").isBoolean)
            .andExpect(jsonPath("$.data.features.operatorMatch").isBoolean)
            .andExpect(jsonPath("$.data.features.syncDownload").isBoolean)
            .andExpect(jsonPath("$.data.features.dataSync").isBoolean)
            .andExpect(jsonPath("$.data.features.taskExecution").isBoolean)
            .andExpect(jsonPath("$.data.features.diagnosticsIntake").doesNotExist())
            .andExpect(jsonPath("$.data.features.samplePosts").doesNotExist())
            .andExpect(jsonPath("$.data.input_fingerprint").doesNotExist())
            .andExpect(jsonPath("$.data.items").doesNotExist())
        for (request in listOf(post(path), get("$path/other"), get("/v1/public/other"))) {
            mvc.perform(request).andExpect(status().isUnauthorized)
        }
    }

    @Test
    fun `release metadata requires the configured credential and includes private sources`() {
        val headerName = "X-Release-Metadata"
        for (request in listOf(get("/version"), get("/version").header(headerName, "wrong"))) {
            mvc.perform(request).andExpect(status().isOk).andExpect(jsonPath("$.data.feature_config").doesNotExist())
                .andExpect(jsonPath("$.data.share_state").doesNotExist())
        }
        val expected = FeatureSettings.current.releaseConfig
        mvc.perform(get("/version").header(headerName, "release-fixture"))
            .andExpect(status().isOk)
            .andExpect(header().string("Cache-Control", "private, no-store"))
            .andExpect(jsonPath("$.data.feature_config.schema_version").value(1))
            .andExpect(jsonPath("$.data.feature_config.instance_profile").value(expected.instanceProfile))
            .andExpect(jsonPath("$.data.feature_config.public_revision").value(expected.publicRevision))
            .andExpect(jsonPath("$.data.feature_config.full_revision").value(expected.fullRevision))
            .andExpect(jsonPath("$.data.feature_config.input_fingerprint").value(expected.inputFingerprint))
            .andExpect(jsonPath("$.data.feature_config.items.samplePosts.value").isBoolean)
            .andExpect(jsonPath("$.data.feature_config.items.samplePosts.source").isString)
            .andExpect(jsonPath("$.data.feature_config.items.onlineShare.value").value(FeatureSettings.current.shareMode.code))
            .andExpect(jsonPath("$.data.share_state.operator_mode").value("full"))
            .andExpect(jsonPath("$.data.share_state.star_mode").value("full"))
            .andExpect(jsonPath("$.data.share_state.locked").value(false))
    }
}

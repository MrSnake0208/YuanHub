package com.lhs.share.openapi.diagnostics

import com.fasterxml.jackson.annotation.JsonProperty
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.feature.Feature
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.hub.service.account.SubAccountService
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.openapi.OpenApiPrincipal
import jakarta.servlet.http.HttpServletRequest
import org.springframework.http.HttpStatus
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.util.UriComponentsBuilder
import org.springframework.web.util.UriUtils
import java.math.BigDecimal

internal const val REWARD_SCREENSHOT = "reward_screenshot"
internal const val REWARD_PATH = "/v1/inventory/reward-screenshots/diagnostics"

internal data class RewardPacket(
    val schemaVersion: Int,
    val eventId: String,
    val feature: String,
    val occurredAt: String,
    val reward: RewardScreenshot,
)

data class RewardScreenshot(
    val version: String,
    val source: String,
    val original: List<Int>,
    val crop: List<Int>,
    val size: List<Int>,
    val failure: String? = null,
    val cells: List<RewardCell>,
)

data class RewardCell(
    @param:JsonProperty(required = true) val row: Int,
    @param:JsonProperty(required = true) val col: Int,
    val box: List<Int>,
    val code: String,
    val score: BigDecimal,
    val entityId: String? = null,
    val name: String? = null,
    val count: Int? = null,
    val finalCount: Int? = null,
)

@RequireJwt
@RestController
class RewardScreenshotDiagnosticController(
    private val helper: AuthenticationHelper,
    private val accounts: SubAccountService,
    private val service: MaayuanDiagnosticService,
    private val quotas: MaayuanDiagnosticQuota,
    private val features: FeatureSettings = FeatureSettings.current,
) {
    @PostMapping(REWARD_PATH)
    fun receive(request: HttpServletRequest): ResponseEntity<DiagnosticReceipt> {
        val user = helper.requireUserId()
        if (!features.isEnabled(Feature.DIAGNOSTICS_INTAKE)) diagnosticError(HttpStatus.NOT_FOUND, "diagnostic_request_rejected")
        // Servlet parameter binding can consume a multipart body before the bounded reader.
        val query = UriComponentsBuilder.newInstance().query(request.queryString).build().queryParams
        val accountId = UriUtils.decode(query.getFirst("account_id").orEmpty(), Charsets.UTF_8)
        val principal = OpenApiPrincipal(user, accountId)
        quotas.request(principal)
        if (accountId.isBlank() || accountId.length > 128) diagnosticError(HttpStatus.FORBIDDEN, "diagnostic_request_rejected")
        try {
            accounts.requireAccount(user, accountId)
        } catch (_: InventoryApiException) {
            diagnosticError(HttpStatus.FORBIDDEN, "diagnostic_request_rejected")
        }
        val type = request.getAttribute(DIAGNOSTIC_TYPE) as? String ?: diagnosticError(HttpStatus.BAD_REQUEST, "Invalid multipart")
        val body = request.inputStream.readNBytes(MaayuanDiagnosticFilter.MAX_REQUEST_BYTES + 1)
        return ResponseEntity.ok().header("Cache-Control", "no-store")
            .body(service.receive(principal, body, type, reward = true))
    }
}

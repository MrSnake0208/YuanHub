package com.lhs.share.hub.controller.redeem

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.redeem.RedeemCodeService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.CacheControl
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RequireJwt
@Tag(name = "Redeem Code Admin")
@RestController
@RequestMapping("/v1/admin/redeem-codes", produces = [MediaType.APPLICATION_JSON_VALUE])
class AdminRedeemCodeController(
    private val service: RedeemCodeService,
    private val helper: AuthenticationHelper,
    private val authorization: AdminAuthorizationService,
) {
    @GetMapping
    fun list(@RequestParam(required = false) game: String?): ResponseEntity<ApiResult<RedeemCodeList<AdminRedeemCode>>> {
        requireEditor()
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(RedeemCodeList(service.adminList(game))))
    }

    @PostMapping(consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun create(@RequestBody body: CreateRedeemCodeRequest) = success(service.create(requireEditor(), body))

    @PostMapping("/batch/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(@RequestBody body: BatchRedeemCodesRequest) = success(RedeemCodeList(service.batch(requireEditor(), body, commit = false)))

    @PostMapping("/batch", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun batch(@RequestBody body: BatchRedeemCodesRequest) = success(RedeemCodeList(service.batch(requireEditor(), body, commit = true)))

    @PutMapping("/{id}", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun update(@PathVariable id: String, @RequestBody body: UpdateRedeemCodeRequest) = success(service.update(requireEditor(), id, body))

    @PutMapping("/{id}/enabled", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun setEnabled(@PathVariable id: String, @RequestBody body: SetRedeemCodeEnabledRequest) =
        success(service.setEnabled(requireEditor(), id, body))

    private fun requireEditor(): String {
        val actor = helper.requireUserId()
        if (!authorization.hasPermission(actor, AdminPermission.ACTIVITY_CALENDAR_WRITE)) {
            throw InventoryApiException(HttpStatus.FORBIDDEN, "forbidden", "需要活动日历维护权限")
        }
        return actor
    }
}

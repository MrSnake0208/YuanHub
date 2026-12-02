package com.lhs.share.hub.controller.redeem

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.redeem.RedeemCodeService
import io.swagger.v3.oas.annotations.tags.Tag
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.DeleteMapping
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@Tag(name = "Redeem Codes")
@RestController
@RequestMapping("/v1/redeem-codes", produces = [MediaType.APPLICATION_JSON_VALUE])
class RedeemCodeController(private val service: RedeemCodeService, private val helper: AuthenticationHelper) {
    @GetMapping
    fun list(
        @RequestParam game: String,
        @RequestParam(name = "account_id", required = false) accountId: String?,
        @RequestParam(name = "event_id", required = false) eventId: String?,
    ) =
        ResponseEntity.ok().cacheControl(CacheControl.noStore())
            .body(success(RedeemCodeList(service.list(game, helper.obtainUserId(), accountId, eventId))))

    @RequireJwt
    @PutMapping("/{id}/redemption")
    fun mark(@PathVariable id: String, @RequestParam(name = "account_id") accountId: String) =
        success(service.setRedeemed(helper.requireUserId(), accountId, id, true))

    @RequireJwt
    @DeleteMapping("/{id}/redemption")
    fun unmark(@PathVariable id: String, @RequestParam(name = "account_id") accountId: String) =
        success(service.setRedeemed(helper.requireUserId(), accountId, id, false))
}

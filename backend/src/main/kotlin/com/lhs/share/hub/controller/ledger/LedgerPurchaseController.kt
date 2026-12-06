package com.lhs.share.hub.controller.ledger

import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.ledger.request.LedgerCatalogDecoder
import com.lhs.share.hub.service.ledger.LedgerCatalogException
import com.lhs.share.hub.service.ledger.LedgerPurchaseService
import com.lhs.share.hub.service.ledger.LedgerPurchaseWrite
import org.springframework.http.CacheControl
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RestController
@RequireJwt
@RequestMapping("/hub/ledger/purchases")
class LedgerPurchaseController(
    private val service: LedgerPurchaseService,
    private val helper: AuthenticationHelper,
    mapper: ObjectMapper,
) {
    private val decoder = LedgerCatalogDecoder(mapper)

    @GetMapping
    fun list(@RequestParam("account_id") accountId: String, @RequestParam game: String) =
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(service.list(helper.requireUserId(), accountId, game)))

    @PutMapping
    @AccessLimit(times = 100, second = 60)
    fun setQuantity(@RequestBody body: JsonNode) =
        success(service.setQuantity(helper.requireUserId(), decode(body)))

    private fun decode(body: JsonNode): LedgerPurchaseWrite = try {
        decoder.read(body, LedgerPurchaseWrite::class.java)
    } catch (error: LedgerCatalogException) {
        throw ApiResultException(error.status.value(), error.message)
    }
}

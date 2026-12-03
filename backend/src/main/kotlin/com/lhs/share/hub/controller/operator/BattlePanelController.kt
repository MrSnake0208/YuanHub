package com.lhs.share.hub.controller.operator

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.battlepanel.BattlePanelService
import org.springframework.boot.autoconfigure.condition.ConditionalOnProperty
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

@RestController
@ConditionalOnProperty(name = ["share.battle-panel.enabled"], havingValue = "true")
@RequestMapping("/v1/operator/panel/battle", produces = [MediaType.APPLICATION_JSON_VALUE])
class BattlePanelController(private val panels: BattlePanelService) {
    @RequireJwt
    @AccessLimit(times = 60, second = 60)
    @GetMapping("/catalog")
    fun catalog() = ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(panels.catalog()))

    @RequireJwt
    @AccessLimit(times = 120, second = 60)
    @PostMapping("/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(@RequestBody body: JsonNode): ResponseEntity<*> =
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(panels.preview(body)))
}

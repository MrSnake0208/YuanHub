package com.lhs.share.hub.controller.nav

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.nav.response.NavPreferencesResponse
import com.lhs.share.hub.service.nav.NavPreferencesService
import io.swagger.v3.oas.annotations.Operation
import io.swagger.v3.oas.annotations.media.Content
import io.swagger.v3.oas.annotations.media.ExampleObject
import io.swagger.v3.oas.annotations.media.Schema
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import io.swagger.v3.oas.annotations.parameters.RequestBody as SwaggerRequestBody

@RestController
@RequireJwt
@RequestMapping("/v1/nav/preferences")
class NavPreferencesController(private val service: NavPreferencesService, private val helper: AuthenticationHelper) {
    @GetMapping("/{mode}")
    fun get(@PathVariable mode: String): ResponseEntity<ApiResult<NavPreferencesResponse>> =
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(service.get(helper.requireUserId(), mode)))

    @Operation(
        summary = "保存登录账号的分端导航设置",
        requestBody = SwaggerRequestBody(
            required = true,
            content = [
                Content(
                    mediaType = MediaType.APPLICATION_JSON_VALUE,
                    schema = Schema(type = "object", requiredProperties = ["schema_version", "expected_version", "hidden_items"]),
                    examples = [ExampleObject(value = """{"schema_version":1,"expected_version":0,"hidden_items":["inventory"]}""")],
                ),
            ],
        ),
    )
    @PutMapping("/{mode}", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun save(@PathVariable mode: String, @RequestBody body: ByteArray): ResponseEntity<ApiResult<NavPreferencesResponse>> =
        ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(service.save(helper.requireUserId(), mode, body)))
}

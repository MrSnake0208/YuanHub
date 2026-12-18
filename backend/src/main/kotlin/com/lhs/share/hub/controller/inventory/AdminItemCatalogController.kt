package com.lhs.share.hub.controller.inventory

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.inventory.request.ItemCatalogWriteRequest
import com.lhs.share.hub.controller.inventory.response.AdminItemCatalogEntry
import com.lhs.share.hub.controller.inventory.response.AdminItemCatalogResponse
import com.lhs.share.hub.service.CatalogImageLinks
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.hub.service.inventory.InventoryApiException
import com.lhs.share.hub.service.inventory.ItemCatalogAdminService
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.PutMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestPart
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.multipart.MultipartFile

@RestController
@RequestMapping("/v1/admin/item-catalog", produces = [MediaType.APPLICATION_JSON_VALUE])
@RequireJwt
class AdminItemCatalogController(
    private val service: ItemCatalogAdminService,
    private val helper: AuthenticationHelper,
    private val authorization: AdminAuthorizationService,
    private val imageLinks: CatalogImageLinks,
) {
    @GetMapping("/image-hosts")
    fun imageHosts(): ApiResult<Set<String>> {
        requireEditor()
        return success(imageLinks.allowedHosts)
    }

    @GetMapping
    fun list(): ApiResult<AdminItemCatalogResponse> {
        requireEditor()
        return success(service.list())
    }

    @PostMapping(consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
    fun create(
        @RequestPart("item") item: ItemCatalogWriteRequest,
        @RequestPart("file", required = false) file: MultipartFile?,
    ): ApiResult<AdminItemCatalogEntry> = success(service.create(item, file, requireEditor()))

    @PutMapping("/{id}", consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
    fun update(
        @PathVariable id: String,
        @RequestPart("item") item: ItemCatalogWriteRequest,
        @RequestPart("file", required = false) file: MultipartFile?,
    ): ApiResult<AdminItemCatalogEntry> = success(service.update(id, item, file, requireEditor()))

    private fun requireEditor(): String {
        val actor = helper.requireUserId()
        if (!authorization.hasPermission(actor, AdminPermission.OPERATOR_CATALOG_WRITE)) {
            throw InventoryApiException(HttpStatus.FORBIDDEN, "forbidden", "没有道具目录管理权限")
        }
        return actor
    }
}

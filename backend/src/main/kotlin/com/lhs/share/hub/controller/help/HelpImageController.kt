package com.lhs.share.hub.controller.help

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.controller.media.response.MediaUploadResponse
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.help.HelpArticleService
import com.lhs.share.hub.service.media.MediaStorageService
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.http.MediaType
import org.springframework.transaction.support.TransactionTemplate
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RequestPart
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.multipart.MultipartFile

@RestController
@RequireJwt
class HelpImageController(
    private val helper: AuthenticationHelper,
    private val articles: HelpArticleService,
    private val media: MediaStorageService,
    private val audit: AdminAuditService,
    private val properties: ShareProperties,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
) {
    @PostMapping("/v1/media/upload", params = ["purpose=help"], consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
    fun upload(
        @RequestPart("file") file: MultipartFile,
        @RequestParam(required = false) articleId: String?,
    ): ApiResult<MediaUploadResponse> {
        val actor = helper.requireUserId()
        val snapshot = articles.imageAuditContext(actor, articleId)
        val response = checkNotNull(
            transaction.execute {
                val asset = media.upload(actor, file, publicImageOnly = true)
                audit.record(
                    AdminAuditLog(
                        actorUserId = actor,
                        action = AdminAuditAction.HELP_IMAGE_UPLOADED,
                        targetResource = asset.id,
                        after = snapshot.copy(helpMediaId = asset.id),
                    ),
                )
                MediaUploadResponse.of(asset, properties.info.publicBaseUrl)
            },
        )
        return success(response)
    }
}

package com.lhs.share.openapi

import com.lhs.share.config.accesslimit.AccessLimit
import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.handler.RecruitmentExceptionHandler
import com.lhs.share.hub.service.recruitment.RecruitmentApiException
import com.lhs.share.hub.service.recruitment.RecruitmentSyncService
import com.lhs.share.hub.service.recruitment.syncSize
import jakarta.servlet.http.HttpServletRequest
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.server.ResponseStatusException

@RestController
@RequireJwt
@RequestMapping(
    "/v1/recruitment/sync",
    produces = [MediaType.APPLICATION_JSON_VALUE],
)
class RecruitmentSyncUndoController(
    private val helper: AuthenticationHelper,
    private val service: RecruitmentSyncService,
    private val errors: RecruitmentExceptionHandler,
) {
    @GetMapping("/batches")
    fun batches(
        @RequestParam("account_id", defaultValue = "") account: String,
        @RequestParam("limit", defaultValue = "20") limit: String,
    ): ResponseEntity<*> {
        val data = service.batches(helper.requireUserId(), account, limit.toIntOrNull() ?: 0)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(data))
    }

    @AccessLimit(times = 30, second = 60)
    @PostMapping("/undo/preview", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun preview(request: HttpServletRequest) = undo(request, false)

    @AccessLimit(times = 30, second = 60)
    @PostMapping("/undo/commit", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun commit(request: HttpServletRequest) = undo(request, true)

    private fun undo(request: HttpServletRequest, commit: Boolean): ResponseEntity<*> {
        val user = helper.requireUserId()
        val bytes = request.inputStream.readNBytes(4097)
        syncSize(bytes.size, 4096)
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(service.undo(user, bytes, commit)))
    }

    @ExceptionHandler(RecruitmentApiException::class)
    fun recruitment(error: RecruitmentApiException) = errors.recruitment(error)

    @ExceptionHandler(ResponseStatusException::class)
    fun unauthorized(error: ResponseStatusException) = errors.authentication(error)

    @ExceptionHandler(Exception::class)
    fun unexpected(error: Exception) = errors.unexpected(error)
}

package com.lhs.share.hub.controller.account

import com.lhs.share.config.doc.RequireJwt
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.controller.response.ApiResult
import com.lhs.share.hub.controller.account.response.ManagedShare
import com.lhs.share.hub.controller.account.request.AccountShareScopeRequest
import com.lhs.share.hub.controller.account.request.shareFields
import com.lhs.share.hub.controller.account.request.shareVersion
import com.lhs.share.hub.service.operator.OperatorShareService
import com.lhs.share.hub.service.operator.OperatorShareService.Change
import com.lhs.share.hub.service.sharing.shareInvalid
import io.swagger.v3.oas.annotations.Operation
import jakarta.servlet.http.HttpServletRequest
import jakarta.validation.Valid
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.DeleteMapping
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PatchMapping
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController

@RestController
@RequestMapping("/v1/accounts/share", produces = [MediaType.APPLICATION_JSON_VALUE])
@RequireJwt
class AccountShareController(private val shares: OperatorShareService, private val helper: AuthenticationHelper) {
    @Operation(summary = "读取本人已保存的分享范围、实际可见视图和设置版本")
    @GetMapping("/v2")
    fun settings(@RequestParam(name = "account_id") accountId: String) = success(shares.settings(helper.requireUserId(), accountId))

    @Operation(summary = "变更单项分享范围", description = "新增视图须确认旧链接的影响。公开标签须先预览再确认。")
    @PatchMapping("/v2", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun change(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest): ApiResult<ManagedShare> {
        val body = request.shareFields("scope", "enabled", "acknowledged")
        val scope = body["scope"].textValue() ?: shareInvalid()
        if (!body["enabled"].isBoolean || !body["acknowledged"].isBoolean) shareInvalid()
        return change(accountId, request, Change.Scope(scope, body["enabled"].booleanValue(), body["acknowledged"].booleanValue()))
    }

    @Operation(summary = "按最近关闭代次重新确认一个分享视图")
    @PostMapping("/v2/confirm-view", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun confirmView(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest): ApiResult<ManagedShare> {
        val body = request.shareFields("view", "closed_at")
        val epoch = body["closed_at"]
        if (!epoch.isIntegralNumber || !epoch.canConvertToLong()) shareInvalid()
        return change(accountId, request, Change.ConfirmView(body["view"].textValue() ?: shareInvalid(), epoch.longValue()))
    }

    @Operation(summary = "预览可公开的标签和可见成员，不改变授权")
    @PostMapping("/v2/preview-content")
    fun preview(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest) =
        success(shares.preview(helper.requireUserId(), accountId, request.shareVersion()))

    @Operation(summary = "确认公开本人刚预览的标签和分组")
    @PostMapping("/v2/confirm-content", consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun confirmContent(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest) =
        change(accountId, request, Change.ConfirmContent(request.shareFields("preview")["preview"].textValue() ?: shareInvalid()))

    @Operation(summary = "更换两种视图共用的分享码，旧码失效且标签须重新确认")
    @PostMapping("/v2/regenerate")
    fun rotate(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest) =
        change(accountId, request, Change.Rotate)

    @Operation(summary = "撤销所选档案全部分享并永久作废旧码")
    @DeleteMapping("/v2")
    fun revokeCurrent(@RequestParam(name = "account_id") accountId: String, request: HttpServletRequest) =
        change(accountId, request, Change.Revoke)

    private fun change(accountId: String, request: HttpServletRequest, operation: Change) =
        success(shares.change(helper.requireUserId(), accountId, request.shareVersion(), operation))

    @Operation(summary = "旧版只返回当前可见的分享范围和对应分享码")
    @GetMapping
    fun current(@RequestParam(name = "account_id") accountId: String) = success(shares.getAccountShare(helper.requireUserId(), accountId))

    @Operation(summary = "旧版只能关闭单项分享，新增权限需使用新版确认流程")
    @PatchMapping(consumes = [MediaType.APPLICATION_JSON_VALUE])
    fun scope(@RequestParam(name = "account_id") accountId: String, @Valid @RequestBody request: AccountShareScopeRequest) =
        success(shares.setScope(helper.requireUserId(), accountId, request.scope!!, request.enabled!!))

    @Operation(summary = "旧版换码返回版本冲突，请使用新版确认流程")
    @PostMapping("/regenerate")
    fun regenerate(@RequestParam(name = "account_id") accountId: String) =
        success(shares.regenerateAccountShare(helper.requireUserId(), accountId))

    @Operation(summary = "撤销全部分享")
    @DeleteMapping
    fun revoke(@RequestParam(name = "account_id") accountId: String) = success(shares.revokeAccountShare(helper.requireUserId(), accountId))
}

package com.lhs.share.hub.controller.report.request

import jakarta.validation.constraints.Size

/**
 * 反馈工单应用诊断信息请求
 *
 * 仅在 [FeedbackReportCreateRequest.clientInfoConsent] 为真时随本单设备信息一起保存。
 * @property productVersion YuanHub 产品版本
 * @property frontendCommit 前端 commit 短 SHA
 * @property buildTime 前端构建时间
 */
data class FeedbackDiagnosticsRequest(
    @field:Size(max = 64, message = "产品版本长度不能超过 64 字符")
    val productVersion: String? = null,
    @field:Size(max = 64, message = "前端 commit 长度不能超过 64 字符")
    val frontendCommit: String? = null,
    @field:Size(max = 64, message = "构建时间长度不能超过 64 字符")
    val buildTime: String? = null,
)

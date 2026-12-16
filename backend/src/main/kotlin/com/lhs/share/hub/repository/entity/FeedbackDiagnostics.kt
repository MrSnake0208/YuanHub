package com.lhs.share.hub.repository.entity

/**
 * 反馈工单应用诊断信息
 *
 * 与 [FeedbackClientInfo] 共用本单选择和收件后 30 天的期限。
 * 旧工单没有该字段,读取时该值为 null。
 */
data class FeedbackDiagnostics(
    /** YuanHub 产品版本,例如 0.0.1-beta.1 */
    val productVersion: String? = null,
    /** 用户实际运行的前端 commit 短 SHA;无 Git 环境时为 unknown */
    val frontendCommit: String? = null,
    /** 前端构建时间,ISO-8601 */
    val buildTime: String? = null,
)

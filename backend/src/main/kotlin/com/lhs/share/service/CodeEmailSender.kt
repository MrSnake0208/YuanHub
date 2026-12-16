package com.lhs.share.service

import cn.hutool.extra.mail.MailAccount
import cn.hutool.extra.mail.MailUtil
import com.lhs.share.common.utils.FreeMarkerUtils
import com.lhs.share.config.external.ShareProperties
import java.util.concurrent.atomic.AtomicInteger

internal fun interface CodeEmailSender {
    fun send(email: String, purpose: EmailCodePurpose, code: String)
}

internal fun codeEmailSender(properties: ShareProperties): CodeEmailSender = when (properties.email.provider) {
    ShareProperties.EmailProvider.SMTP -> SmtpCodeEmailSender(properties.mails)
    ShareProperties.EmailProvider.TENCENT_SES -> TencentSesCodeEmailSender(properties.email.ses)
}

internal class SmtpCodeEmailSender(mails: List<ShareProperties.Mail>) : CodeEmailSender {
    private val current = AtomicInteger()
    private val accounts = mails.map {
        MailAccount()
            .setHost(it.host)
            .setPort(it.port)
            .setFrom(it.from)
            .setUser(it.user)
            .setPass(it.pass)
            .setSslEnable(it.ssl)
            .setStarttlsEnable(it.starttls)
    }

    override fun send(email: String, purpose: EmailCodePurpose, code: String) {
        check(accounts.isNotEmpty()) { "Missing share.mails" }
        val account = accounts[Math.floorMod(current.getAndIncrement(), accounts.size)]
        val data = mapOf("content" to "mail-vCode.ftlh", "obj" to code)
        val content = FreeMarkerUtils.parseData("mail-includeHtml.ftlh", data)
        MailUtil.send(account, listOf(email), "Share Backend 验证码", content, true)
    }
}

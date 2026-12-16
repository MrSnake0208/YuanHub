package com.lhs.share.service

import cn.hutool.extra.mail.MailAccount
import cn.hutool.extra.mail.MailUtil
import com.lhs.share.common.utils.FreeMarkerUtils
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.controller.response.ApiResultException
import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.security.SecureRandom
import java.util.concurrent.atomic.AtomicInteger

/**
 * 邮件服务:发送/校验邮箱验证码
 *
 * 验证码按用途和邮箱保存，校验通过或错满五次即消耗。
 * 支持多 SMTP 账号轮询发送;禁发时仍不记录邮件地址和验证码
 */
@Service
class EmailService(
    private val shareProperties: ShareProperties,
    private val codes: EmailCodes,
    @param:Value("\${debug.email.no-send:false}")
    private val flagNoSend: Boolean = false,
) {
    private val log = KotlinLogging.logger { }
    private val mails = shareProperties.mails
    private val currentMailIdx = AtomicInteger()
    private val mailAccounts = mails.map {
        MailAccount()
            .setHost(it.host)
            .setPort(it.port)
            .setFrom(it.from)
            .setUser(it.user)
            .setPass(it.pass)
            .setSslEnable(it.ssl)
            .setStarttlsEnable(it.starttls)
    }

    private fun nextMailAccount() = mailAccounts[currentMailIdx.getAndIncrement() % mailAccounts.size]

    private val random = SecureRandom()
    private val alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"

    fun sendVCode(email: String, purpose: EmailCodePurpose, registration: String? = null) {
        val code = CharArray(6) { alphabet[random.nextInt(alphabet.length)] }.concatToString()
        codes.issue(key(email, purpose, registration), purpose, code, shareProperties.vcode.expire)
        if (flagNoSend) {
            log.warn { "Email delivery disabled" }
        } else {
            val subject = "Share Backend 验证码"
            val dataModel = mapOf(
                "content" to "mail-vCode.ftlh",
                "obj" to code,
            )
            val content = FreeMarkerUtils.parseData("mail-includeHtml.ftlh", dataModel)
            try {
                MailUtil.send(nextMailAccount(), listOf(email), subject, content, true)
                log.info { "Email sent" }
            } catch (e: Exception) {
                log.error { "Email delivery failed (${e.javaClass.simpleName})" }
                throw IllegalStateException("邮件服务异常,请稍后再试或联系管理员")
            }
        }
    }

    // 不同注册流程与重发代次使用不同的验证码键。邮箱投递仍只发往用户输入的地址。
    private fun key(email: String, purpose: EmailCodePurpose, registration: String?): String {
        if (registration == null) return email
        require(purpose == EmailCodePurpose.REGISTER && registration.isNotBlank())
        return "$email\u0000$registration"
    }

    fun verifyVCode(email: String, purpose: EmailCodePurpose, code: String, registration: String? = null) {
        if (!codes.verify(key(email, purpose, registration), purpose, code)) throw ApiResultException(HttpStatus.UNAUTHORIZED.value(), "验证码错误")
    }
}

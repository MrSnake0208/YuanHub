package com.lhs.share.service

import com.lhs.share.config.external.ShareProperties
import com.lhs.share.controller.response.ApiResultException
import io.github.oshai.kotlinlogging.KotlinLogging
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.security.SecureRandom

/**
 * 邮件服务:发送/校验邮箱验证码
 *
 * 验证码按用途和邮箱保存，校验通过或错满五次即消耗。
 * 仅按实例配置选择一种投递方式，禁发时也不记录邮件地址和验证码。
 */
@Service
class EmailService(
    private val shareProperties: ShareProperties,
    private val codes: EmailCodes,
    @param:Value("\${debug.email.no-send:false}")
    flagNoSend: Boolean = false,
) {
    private val log = KotlinLogging.logger { }
    private val sender = if (flagNoSend) null else codeEmailSender(shareProperties)
    private val random = SecureRandom()
    private val alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"

    fun sendVCode(email: String, purpose: EmailCodePurpose, registration: String? = null) {
        val code = CharArray(6) { alphabet[random.nextInt(alphabet.length)] }.concatToString()
        codes.issue(key(email, purpose, registration), purpose, code, shareProperties.vcode.expire)
        if (sender == null) {
            log.warn { "Email delivery disabled" }
            return
        }
        try {
            sender.send(email, purpose, code)
            log.info { "Email accepted by ${shareProperties.email.provider}" }
        } catch (e: Exception) {
            // 上游异常可能含收件人或请求正文。投递结果未知时也不跨服务重发。
            log.error { "Email delivery failed (${shareProperties.email.provider}, ${e.javaClass.simpleName})" }
            throw IllegalStateException("邮件服务异常,请稍后再试或联系管理员")
        }
    }

    // 不同注册流程与重发代次使用不同的验证码键。邮箱投递仍只发往用户输入的地址。
    private fun key(email: String, purpose: EmailCodePurpose, registration: String?): String {
        if (registration == null) return email
        require(purpose == EmailCodePurpose.REGISTER && registration.isNotBlank())
        return "$email\u0000$registration"
    }

    fun verifyVCode(email: String, purpose: EmailCodePurpose, code: String, registration: String? = null) {
        if (!codes.verify(key(email, purpose, registration), purpose, code)) throw ApiResultException(HttpStatus.UNAUTHORIZED.value(), "验证码错误或已过期，请核对或重新获取")
    }
}

package com.lhs.share.service

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.external.ShareProperties
import com.tencentcloudapi.common.Credential
import com.tencentcloudapi.common.profile.ClientProfile
import com.tencentcloudapi.ses.v20201002.SesClient
import com.tencentcloudapi.ses.v20201002.models.SendEmailRequest
import com.tencentcloudapi.ses.v20201002.models.Template
import okhttp3.OkHttpClient
import java.io.IOException
import java.util.concurrent.TimeUnit
import javax.mail.internet.AddressException
import javax.mail.internet.InternetAddress

internal class TencentSesCodeEmailSender(
    config: ShareProperties.Ses,
    http: OkHttpClient = OkHttpClient(),
) : CodeEmailSender {
    private val registerTemplate = config.registerTemplateId
    private val resetTemplate = config.resetPasswordTemplateId
    private val from: String
    private val client: SesClient
    private val json = ObjectMapper()

    init {
        require(config.region in setOf("ap-guangzhou", "ap-hongkong")) { "Invalid SHARE_SES_REGION" }
        require(config.secretId.isNotBlank() && config.secretKey.isNotBlank()) { "Missing SHARE_SES_SECRET_ID or SHARE_SES_SECRET_KEY" }
        require(registerTemplate > 0 && resetTemplate > 0 && registerTemplate != resetTemplate) {
            "SHARE_SES_REGISTER_TEMPLATE_ID and SHARE_SES_RESET_PASSWORD_TEMPLATE_ID must be distinct positive IDs"
        }
        val address = config.fromAddress
        require(validSender(address)) { "Invalid SHARE_SES_FROM_ADDRESS" }
        val name = config.fromName
        require(name.none { it.isISOControl() || it in ":<>" }) { "Invalid SHARE_SES_FROM_NAME" }
        from = if (name.isBlank()) address else "$name <$address>"

        val profile = ClientProfile().apply { httpProfile.httpClient = sesHttpClient(http) }
        client = SesClient(Credential(config.secretId, config.secretKey), config.region, profile)
    }

    private fun validSender(address: String): Boolean {
        if (address.isBlank() || address.any { it.isWhitespace() || it.isISOControl() }) return false
        return try {
            val parsed = InternetAddress(address, true)
            parsed.validate()
            parsed.address == address && !parsed.isGroup
        } catch (_: AddressException) {
            false
        }
    }

    override fun send(email: String, purpose: EmailCodePurpose, code: String) {
        val (templateId, subjectLine) = when (purpose) {
            EmailCodePurpose.REGISTER -> registerTemplate to "YuanHub 注册验证码"
            EmailCodePurpose.RESET_PASSWORD -> resetTemplate to "YuanHub 找回密码验证码"
        }
        val request = SendEmailRequest().apply {
            fromEmailAddress = from
            destination = arrayOf(email)
            subject = subjectLine
            triggerType = 1L
            unsubscribe = "0"
            template = Template().apply {
                templateID = templateId
                templateData = json.writeValueAsString(mapOf("code" to code))
            }
        }
        check(!client.SendEmail(request).messageId.isNullOrBlank()) { "Missing SES message ID" }
    }
}

internal fun sesHttpClient(base: OkHttpClient): OkHttpClient = base.newBuilder()
    .retryOnConnectionFailure(false)
    .followRedirects(false)
    .connectTimeout(3, TimeUnit.SECONDS)
    .callTimeout(10, TimeUnit.SECONDS)
    .addNetworkInterceptor { chain ->
        // OkHttp 对带 Retry-After: 0 的 503 还会重发。先关闭错误响应，避免重复投递。
        val response = chain.proceed(chain.request())
        if (response.code != 200) {
            response.close()
            throw IOException("SES HTTP ${response.code}")
        }
        response
    }
    .build()

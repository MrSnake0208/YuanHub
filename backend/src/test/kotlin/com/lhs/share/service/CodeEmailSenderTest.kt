package com.lhs.share.service

import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import cn.hutool.extra.mail.MailAccount
import cn.hutool.extra.mail.MailUtil
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.external.ShareProperties
import io.mockk.every
import io.mockk.mockk
import io.mockk.mockkStatic
import io.mockk.slot
import io.mockk.verify
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import okio.Buffer
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.slf4j.LoggerFactory
import org.springframework.boot.context.properties.bind.BindException
import org.springframework.boot.context.properties.bind.Binder
import org.springframework.boot.env.YamlPropertySourceLoader
import org.springframework.core.io.ClassPathResource
import org.springframework.mock.env.MockEnvironment
import java.io.IOException
import java.net.SocketTimeoutException

class CodeEmailSenderTest {
    private val json = ObjectMapper()
    private val email = "player@example.com"

    private fun settings(vararg overrides: Pair<String, String>): ShareProperties.Email {
        val env = MockEnvironment()
        overrides.forEach { (name, value) -> env.setProperty(name, value) }
        YamlPropertySourceLoader().load("mail", ClassPathResource("application.yml")).forEach {
            env.propertySources.addLast(it)
        }
        return Binder.get(env).bind("share.email", ShareProperties.Email::class.java).get()
    }

    private fun ses() = settings(
        "SHARE_EMAIL_PROVIDER" to "tencent-ses",
        "SHARE_SES_SECRET_ID" to "test-id",
        "SHARE_SES_SECRET_KEY" to "test-key",
        "SHARE_SES_FROM_ADDRESS" to "noreply@notice.example.com",
        "SHARE_SES_FROM_NAME" to "鸢鸢相抱 - YuanHub",
        "SHARE_SES_REGISTER_TEMPLATE_ID" to "101",
        "SHARE_SES_RESET_PASSWORD_TEMPLATE_ID" to "202",
    )

    @Test
    fun `旧配置默认使用 SMTP 轮询并保留原邮件标题和正文`() {
        val mails = listOf("first", "second").map {
            ShareProperties.Mail(host = "127.0.0.1", port = 1, user = it, from = "$it@example.com")
        }
        val sender = codeEmailSender(ShareProperties(email = settings(), mails = mails))
        val accounts = mutableListOf<MailAccount>()
        val bodies = mutableListOf<String>()
        mockkStatic(MailUtil::class) {
            every { MailUtil.send(capture(accounts), listOf(email), "Share Backend 验证码", capture(bodies), true) } returns "accepted"
            listOf("A1B2C3", "D4E5F6", "G7H8I9").forEach { sender.send(email, EmailCodePurpose.REGISTER, it) }
        }
        assertEquals(listOf("first", "second", "first"), accounts.map { it.user })
        assertTrue(bodies[0].contains("A1B2C3"))
        assertTrue(bodies[1].contains("D4E5F6"))
        assertFalse(bodies[1].contains("A1B2C3"))
    }

    @Test
    fun `只在启用腾讯云真实投递时要求发信配置且不回落到 SMTP`() {
        assertThrows(BindException::class.java) { settings("SHARE_EMAIL_PROVIDER" to "unknown") }
        val incomplete = ShareProperties(email = settings("SHARE_EMAIL_PROVIDER" to "tencent-ses"))
        val codes = mockk<EmailCodes>(relaxUnitFun = true)
        EmailService(incomplete, codes, flagNoSend = true).sendVCode(email, EmailCodePurpose.REGISTER)
        verify(exactly = 1) { codes.issue(email, EmailCodePurpose.REGISTER, any(), 600) }
        assertThrows(IllegalArgumentException::class.java) { EmailService(incomplete, codes) }
        val complete = ShareProperties(email = ses())
        assertTrue(codeEmailSender(complete) is TencentSesCodeEmailSender)
        assertFalse(complete.toString().contains("test-key"))
        assertFalse(complete.email.ses.toString().contains("test-key"))
    }

    @Test
    fun `错误地域发件人凭据或模板配置在初始化阶段被拒绝`() {
        val invalid: List<ShareProperties.Ses.() -> Unit> = listOf(
            { region = "ap-shanghai" },
            { secretId = "" },
            { secretKey = " " },
            { fromAddress = "malformed" },
            { fromAddress = "a@example.com,b@example.com" },
            { fromName = "name\r\nBcc: other@example.com" },
            { registerTemplateId = 0 },
            { resetPasswordTemplateId = -1 },
            { resetPasswordTemplateId = registerTemplateId },
        )
        invalid.forEach { change ->
            assertThrows(IllegalArgumentException::class.java) { TencentSesCodeEmailSender(ses().ses.apply(change)) }
        }
    }

    // SDK 完成签名后由应用拦截器直接应答，不进行 DNS 解析或网络连接。
    private fun interceptedSender(respond: (Request) -> String): TencentSesCodeEmailSender {
        val http = OkHttpClient.Builder().addInterceptor { chain ->
            val request = chain.request()
            Response.Builder()
                .request(request)
                .protocol(Protocol.HTTP_1_1)
                .code(200)
                .message("OK")
                .body(respond(request).toResponseBody("application/json".toMediaType()))
                .build()
        }.build()
        return TencentSesCodeEmailSender(ses().ses, http)
    }

    @Test
    fun `两种用途分别使用对应模板且只发给当前收件人`() {
        val requests = mutableListOf<Request>()
        val sender = interceptedSender {
            requests.add(it)
            """{"Response":{"MessageId":"accepted","RequestId":"test-request"}}"""
        }
        sender.send(email, EmailCodePurpose.REGISTER, "A1B2C3")
        sender.send("reset@example.com", EmailCodePurpose.RESET_PASSWORD, "Z9Y8X7")
        assertEquals(2, requests.size)
        requests.forEachIndexed { index, request ->
            assertTrue(request.isHttps)
            assertEquals("POST", request.method)
            assertEquals("SendEmail", request.header("X-TC-Action"))
            assertEquals("ap-guangzhou", request.header("X-TC-Region"))
            assertTrue(request.header("Authorization")!!.startsWith("TC3-HMAC-SHA256 "))
            val body = json.readTree(Buffer().also { request.body!!.writeTo(it) }.readUtf8())
            assertEquals("鸢鸢相抱 - YuanHub <noreply@notice.example.com>", body["FromEmailAddress"].asText())
            assertEquals(listOf(if (index == 0) email else "reset@example.com"), body["Destination"].map { it.asText() })
            assertFalse(body.has("Cc") || body.has("Bcc") || body.has("Simple"))
            assertEquals(1, body["TriggerType"].asInt())
            assertEquals("0", body["Unsubscribe"].asText())
            val code = if (index == 0) "A1B2C3" else "Z9Y8X7"
            assertFalse(body["Subject"].asText().contains(code))
            assertEquals(if (index == 0) 101 else 202, body["Template"]["TemplateID"].asInt())
            assertEquals(json.readTree("""{"code":"$code"}"""), json.readTree(body["Template"]["TemplateData"].asText()))
        }
    }

    @Test
    fun `非幂等发信不跟随重定向或自动重发 503`() {
        val http = sesHttpClient(OkHttpClient())
        assertFalse(http.retryOnConnectionFailure)
        assertFalse(http.followRedirects)
        assertTrue(http.callTimeoutMillis in 1..10_000)
        val request = Request.Builder().url("https://example.com/").build()
        val busy = Response.Builder()
            .request(request)
            .protocol(Protocol.HTTP_1_1)
            .code(503)
            .message("Unavailable")
            .header("Retry-After", "0")
            .body("".toResponseBody())
            .build()
        val chain = mockk<Interceptor.Chain>()
        every { chain.request() } returns request
        every { chain.proceed(request) } returns busy
        assertThrows(IOException::class.java) { http.networkInterceptors.single().intercept(chain) }
        verify(exactly = 1) { chain.proceed(request) }
    }

    @Test
    fun `拒发超时和缺少消息 ID 均只请求一次且不泄露验证码或收件人`() {
        val responses: List<() -> String> = listOf(
            { """{"Response":{"Error":{"Code":"FailedOperation","Message":"$email"},"RequestId":"test"}}""" },
            { throw SocketTimeoutException(email) },
            { """{"Response":{"RequestId":"test"}}""" },
        )
        responses.forEach { respond ->
            var attempts = 0
            val sender = interceptedSender {
                attempts++
                respond()
            }
            val codes = mockk<EmailCodes>(relaxUnitFun = true)
            val properties = ShareProperties(email = settings("SHARE_EMAIL_PROVIDER" to "tencent-ses"))
            val logger = LoggerFactory.getLogger(EmailService::class.java) as Logger
            val output = ListAppender<ILoggingEvent>().apply { start() }
            logger.addAppender(output)
            try {
                mockkStatic(::codeEmailSender) {
                    every { codeEmailSender(properties) } returns sender
                    val service = EmailService(properties, codes)
                    val thrown = assertThrows(IllegalStateException::class.java) {
                        service.sendVCode(email, EmailCodePurpose.RESET_PASSWORD)
                    }
                    val issued = slot<String>()
                    verify(exactly = 1) { codes.issue(email, EmailCodePurpose.RESET_PASSWORD, capture(issued), 600) }
                    val event = output.list.single()
                    for (value in listOf(email, issued.captured)) {
                        assertFalse(thrown.message.orEmpty().contains(value))
                        assertFalse(event.formattedMessage.contains(value))
                    }
                    assertEquals(null, event.throwableProxy)
                    assertEquals(null, thrown.cause)
                }
                assertEquals(1, attempts)
            } finally {
                logger.detachAppender(output)
                output.stop()
            }
        }
    }
}

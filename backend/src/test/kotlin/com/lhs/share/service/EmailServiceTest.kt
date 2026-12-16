package com.lhs.share.service

import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import com.lhs.share.config.external.ShareProperties
import com.lhs.share.controller.response.ApiResultException
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import org.slf4j.LoggerFactory

class EmailServiceTest {
    private val properties = ShareProperties().apply {
        vcode.expire = 600
    }
    private val codes = mockk<EmailCodes>(relaxUnitFun = true)

    private val emailService = EmailService(properties, codes, flagNoSend = true)

    @Test
    fun `发送六位大写字母数字验证码并绑定注册用途和有效期`() {
        emailService.sendVCode("test@test.com", EmailCodePurpose.REGISTER)
        verify { codes.issue("test@test.com", EmailCodePurpose.REGISTER, match { Regex("[A-Z0-9]{6}").matches(it) }, 600) }
    }

    @Test
    fun `注册发码绑定当前申请和重发代次`() {
        emailService.sendVCode("user@example.com", EmailCodePurpose.REGISTER, "flow:2")
        verify { codes.issue("user@example.com\u0000flow:2", EmailCodePurpose.REGISTER, any(), 600) }
        assertThrows(IllegalArgumentException::class.java) {
            emailService.sendVCode("user@example.com", EmailCodePurpose.RESET_PASSWORD, "flow:2")
        }
    }

    @Test
    fun `禁发日志不带邮箱与验证码`() {
        val logger = LoggerFactory.getLogger(EmailService::class.java) as Logger
        val output = ListAppender<ILoggingEvent>().apply { start() }
        logger.addAppender(output)
        try {
            val email = "private@example.com"
            emailService.sendVCode(email, EmailCodePurpose.REGISTER)
            val issued = io.mockk.slot<String>()
            verify { codes.issue(email, EmailCodePurpose.REGISTER, capture(issued), 600) }
            assertEquals(1, output.list.size)
            output.list.forEach {
                assertEquals(false, it.formattedMessage.contains(email) || it.formattedMessage.contains(issued.captured))
                assertEquals(null, it.throwableProxy)
            }
        } finally {
            logger.detachAppender(output)
            output.stop()
        }
    }

    @Test
    fun `验证码校验失败抛出 401`() {
        every { codes.verify(any(), any(), any()) } returns false

        val ex = assertThrows(ApiResultException::class.java) {
            emailService.verifyVCode("test@test.com", EmailCodePurpose.RESET_PASSWORD, "WRONG")
        }
        assertEquals(401, ex.statusCode)
    }

    @Test
    fun `验证码校验成功`() {
        every { codes.verify(any(), any(), any()) } returns true

        emailService.verifyVCode("test@test.com", EmailCodePurpose.RESET_PASSWORD, "ABC123")

        verify { codes.verify("test@test.com", EmailCodePurpose.RESET_PASSWORD, "ABC123") }
    }
}

package com.lhs.share.handler

import ch.qos.logback.classic.Level
import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Test
import org.slf4j.LoggerFactory
import org.springframework.http.HttpMethod
import org.springframework.web.servlet.resource.NoResourceFoundException

class GlobalExceptionHandlerLoggingTest {
    private val handler = GlobalExceptionHandler()
    private val logger = LoggerFactory.getLogger(GlobalExceptionHandler::class.java) as Logger

    @Test
    fun `resource names and exception details stay out of normal and debug logs`() {
        val originalLevel = logger.level
        val appender = ListAppender<ILoggingEvent>().apply { start() }
        logger.addAppender(appender)

        try {
            for (level in listOf(Level.INFO, Level.DEBUG)) {
                appender.list.clear()
                logger.level = level
                handler.handleNoResourceFoundException(missingResourceException())
                handler.apiResultException(com.lhs.share.controller.response.ApiResultException(400, "secret-body"))
                handler.handleException(
                    RuntimeException("secret-body"),
                    org.springframework.mock.web.MockHttpServletRequest("GET", "/secret-path"),
                    org.springframework.mock.web.MockHttpServletResponse(),
                )
                assertThat(appender.list).hasSize(3)
                appender.list.forEach {
                    assertThat(it.formattedMessage).doesNotContain("med_missing.png", "secret-body", "secret-path")
                    assertThat(it.throwableProxy).isNull()
                }
            }
        } finally {
            logger.detachAppender(appender)
            appender.stop()
            logger.level = originalLevel
        }
    }

    private fun missingResourceException() = NoResourceFoundException(HttpMethod.GET, "med_missing.png")
}

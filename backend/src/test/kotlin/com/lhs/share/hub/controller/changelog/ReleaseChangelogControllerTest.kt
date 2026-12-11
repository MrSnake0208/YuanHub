package com.lhs.share.hub.controller.changelog

import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.SerializationFeature
import com.fasterxml.jackson.datatype.jsr310.JavaTimeModule
import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.handler.ChangelogExceptionHandler
import com.lhs.share.hub.repository.ChangelogEntryRepository
import com.lhs.share.hub.repository.MediaAssetRepository
import com.lhs.share.hub.repository.entity.ChangelogEntry
import com.lhs.share.hub.repository.entity.ChangelogRevisionState
import com.lhs.share.hub.service.changelog.ChangelogContentValidator
import com.lhs.share.hub.service.changelog.ReleaseChangelogService
import io.mockk.every
import io.mockk.mockk
import io.mockk.slot
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNotNull
import org.junit.jupiter.api.Test
import org.springframework.http.MediaType
import org.springframework.http.converter.json.MappingJackson2HttpMessageConverter
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.request.MockHttpServletRequestBuilder
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders

class ReleaseChangelogControllerTest {
    private val repository = mockk<ChangelogEntryRepository>()
    private val mediaRepository = mockk<MediaAssetRepository>(relaxed = true)
    private val mapper = jacksonObjectMapper()
        .registerModule(JavaTimeModule())
        .setPropertyNamingStrategy(PropertyNamingStrategies.SNAKE_CASE)
        .disable(SerializationFeature.WRITE_DATES_AS_TIMESTAMPS)
    private val validator = ChangelogContentValidator(mapper, mediaRepository)
    private val service = ReleaseChangelogService(repository, validator, mapper)

    private fun mockMvc(token: String): MockMvc = MockMvcBuilders
        .standaloneSetup(ReleaseChangelogController(service, mapper, token))
        .setControllerAdvice(ChangelogExceptionHandler())
        .setMessageConverters(MappingJackson2HttpMessageConverter(mapper))
        .build()

    private fun request(body: String, credential: String? = TOKEN): MockHttpServletRequestBuilder {
        val builder = post("/v1/release/changelog-draft").contentType(MediaType.APPLICATION_JSON).content(body)
        return if (credential == null) builder else builder.header("X-Release-Changelog", credential)
    }

    private val body = """
        {
          "versionLabel": "0.6.1",
          "title": "YuanHub v0.6.1",
          "releaseDate": "2026-12-11",
          "sections": [
            {"label": "新功能", "items": [{"module": "示例模块", "text": "新增一条可读的说明。"}]},
            {"label": "问题修复", "items": [{"module": "", "text": "修复一个显示问题。"}]}
          ]
        }
    """.trimIndent()

    @Test
    fun `未配置令牌时接口不可见`() {
        mockMvc("").perform(request(body))
            .andExpect(status().isNotFound)

        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `令牌不符时拒绝写入`() {
        mockMvc(TOKEN).perform(request(body, credential = "wrong-token"))
            .andExpect(status().isForbidden)

        mockMvc(TOKEN).perform(request(body, credential = null))
            .andExpect(status().isForbidden)

        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `正常创建草稿并生成分类标题与加粗模块`() {
        every { repository.existsByVersionLabelIn(listOf("v0.6.1", "0.6.1")) } returns false
        every { repository.save(any()) } answers { firstArg() }
        val saved = slot<ChangelogEntry>()

        mockMvc(TOKEN).perform(request(body))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.status").value("created"))
            .andExpect(jsonPath("$.data.version_label").value("v0.6.1"))

        verify { repository.save(capture(saved)) }
        val revision = saved.captured.workingRevision
        assertNotNull(revision)
        assertEquals(ChangelogRevisionState.DRAFT, revision?.state)
        assertEquals(false, revision?.notify)
        assertEquals("system:release", saved.captured.createdBy)
        assertEquals("2026-12-11", revision?.releaseDate?.toString())

        val content = (revision?.body?.get("content") as List<*>)
        val heading = content[0] as Map<*, *>
        assertEquals("heading", heading["type"])
        assertEquals(3, (heading["attrs"] as Map<*, *>)["level"])
        val list = content[1] as Map<*, *>
        assertEquals("bulletList", list["type"])
        val inline = ((list["content"] as List<*>)[0] as Map<*, *>)
            .let { (it["content"] as List<*>)[0] as Map<*, *> }
            .let { it["content"] as List<*> }
        val bold = inline[0] as Map<*, *>
        assertEquals("示例模块", bold["text"])
        assertEquals("bold", (bold["marks"] as List<*>)[0].let { (it as Map<*, *>)["type"] })
        assertEquals(" 新增一条可读的说明。", (inline[1] as Map<*, *>)["text"])
    }

    @Test
    fun `重复版本号幂等且不新建条目`() {
        every { repository.existsByVersionLabelIn(listOf("v0.6.1", "0.6.1")) } returns true

        mockMvc(TOKEN).perform(request(body))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.status").value("exists"))

        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `已存在的无 v 版本号同样视为重复`() {
        // 站内已有不带 v 的 0.6.0 时，发布链路传 v0.6.0 也不能重复建草稿。
        every { repository.existsByVersionLabelIn(listOf("v0.6.0", "0.6.0")) } returns true
        val bare = """{"versionLabel":"v0.6.0","sections":[{"label":"新功能","items":[{"module":"模块","text":"说明。"}]}]}"""

        mockMvc(TOKEN).perform(request(bare))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.data.status").value("exists"))
            .andExpect(jsonPath("$.data.version_label").value("v0.6.0"))

        verify { repository.existsByVersionLabelIn(listOf("v0.6.0", "0.6.0")) }
        verify(exactly = 0) { repository.save(any()) }
    }

    @Test
    fun `超出条目上限时返回校验错误`() {
        val items = (1..101).joinToString(",") { """{"module":"模块","text":"第 $it 条"}""" }
        val oversized = """{"versionLabel":"0.6.2","sections":[{"label":"新功能","items":[$items]}]}"""
        every { repository.existsByVersionLabelIn(listOf("v0.6.2", "0.6.2")) } returns false

        mockMvc(TOKEN).perform(request(oversized))
            .andExpect(status().isUnprocessableEntity)
            .andExpect(jsonPath("$.error.code").value("schema_validation_failed"))

        verify(exactly = 0) { repository.save(any()) }
    }

    private companion object {
        const val TOKEN = "test-changelog-draft-token"
    }
}

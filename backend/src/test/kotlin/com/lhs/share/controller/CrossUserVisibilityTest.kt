package com.lhs.share.controller

import com.lhs.share.config.feature.FeatureDisabledException
import com.lhs.share.config.feature.FeatureSettings
import com.lhs.share.controller.response.user.MaaUserInfo
import com.lhs.share.hub.controller.request.HubPostCreateRequest
import com.lhs.share.hub.repository.HubPostRepository
import com.lhs.share.hub.service.HubPostService
import com.lhs.share.hub.service.HubUserInfoService
import com.lhs.share.service.UserService
import io.mockk.Called
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import org.springframework.data.domain.PageImpl

class CrossUserVisibilityTest {
    private val users = mockk<UserService>()
    private val closed = FeatureSettings.resolve(
        mapOf("YUANHUB_FEATURE_CROSS_USER_VISIBILITY" to "false", "YUANHUB_FEATURE_SAMPLE_POSTS" to "true"),
    )

    @Test
    fun `closed public profiles and search never query users even for self`() {
        val controller = UserController(users, mockk(), mockk(), mockk(), closed)
        assertEquals("crossUserVisibility", assertThrows(FeatureDisabledException::class.java) { controller.getUserInfo("self") }.publicKey)
        assertThrows(FeatureDisabledException::class.java) { controller.searchUsers("someone") }
        verify { users wasNot Called }
    }

    @Test
    fun `open public profiles and search retain existing responses`() {
        val controller = UserController(users, mockk(), mockk(), mockk(), FeatureSettings.resolve(emptyMap()))
        val profile = MaaUserInfo("u", "用户")
        every { users.getRequired("u") } returns profile
        every { users.search("用户", any()) } returns PageImpl(listOf(profile))
        assertEquals(profile, controller.getUserInfo("u").data)
        assertEquals(listOf(profile), controller.searchUsers("用户").data)
    }

    @Test
    fun `sample posts cannot expose author or persist posts when profiles closed`() {
        val posts = mockk<HubPostRepository>()
        val authors = mockk<HubUserInfoService>()
        val service = HubPostService(posts, authors, closed)
        assertThrows(FeatureDisabledException::class.java) { service.listByUser("u") }
        assertThrows(FeatureDisabledException::class.java) { service.getById("post") }
        assertThrows(FeatureDisabledException::class.java) { service.list() }
        assertThrows(FeatureDisabledException::class.java) { service.create("u", HubPostCreateRequest("标题", "正文")) }
        verify { listOf(posts, authors) wasNot Called }
    }
}

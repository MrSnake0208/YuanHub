package com.lhs.share.hub.service.battlepanel

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.config.security.AuthenticationHelper
import com.lhs.share.hub.controller.operator.BattlePanelController
import com.lhs.share.hub.controller.operator.BattlePanelDraftController
import com.lhs.share.hub.service.battle.BattleDraftService
import com.lhs.share.hub.service.operator.OperatorApiException
import io.mockk.mockk
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test
import org.springframework.boot.test.context.runner.ApplicationContextRunner
import java.util.function.Supplier

class BattlePanelRequestTest {
    @Test
    fun `trial and draft controllers are registered only when explicitly enabled`() {
        val context = ApplicationContextRunner()
            .withUserConfiguration(BattlePanelController::class.java, BattlePanelDraftController::class.java)
            .withBean(BattlePanelService::class.java, Supplier { BattlePanelService("", "") })
            .withBean(BattleDraftService::class.java, Supplier { mockk<BattleDraftService>() })
            .withBean(AuthenticationHelper::class.java, Supplier { mockk<AuthenticationHelper>() })

        context.run {
            assertThat(it).doesNotHaveBean(BattlePanelController::class.java)
            assertThat(it).doesNotHaveBean(BattlePanelDraftController::class.java)
        }
        context.withPropertyValues("share.battle-panel.enabled=true").run {
            assertThat(it).hasSingleBean(BattlePanelController::class.java)
            assertThat(it).hasSingleBean(BattlePanelDraftController::class.java)
        }
    }

    @Test fun `malformed requests return 422 before loading the engine`() {
        val service = BattlePanelService("", "")
        val mapper = jacksonObjectMapper()
        for (json in listOf(
            """{"members":[null]}""",
            """{"members":[{"id":1,"stones":[null]}]}""",
            """{"members":[{"id":1,"oddities":{"101":null}}]}""",
            """{"members":[{"id":1.2}]}""",
        )) {
            assertEquals(
                422,
                assertThrows(OperatorApiException::class.java) {
                    service.preview(mapper.readTree(json))
                }.status.value(),
            )
        }
    }
}

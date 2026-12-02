package com.lhs.share.hub.service.battlepanel

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.lhs.share.hub.service.operator.OperatorApiException
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Test

class BattlePanelRequestTest {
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

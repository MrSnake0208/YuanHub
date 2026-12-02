package com.lhs.share.hub.service.battlepanel

import com.fasterxml.jackson.databind.JsonNode
import java.nio.file.Path

interface BattlePanelEngine {
    fun catalog(): Map<String, Any?>
    fun preview(body: JsonNode): List<*>
}

fun interface BattlePanelEngineProvider {
    fun open(rulesFile: Path): BattlePanelEngine
}

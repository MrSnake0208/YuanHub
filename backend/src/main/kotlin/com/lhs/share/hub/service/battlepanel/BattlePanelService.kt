package com.lhs.share.hub.service.battlepanel

import com.fasterxml.jackson.databind.JsonNode
import com.lhs.share.hub.service.operator.OperatorApiException
import jakarta.annotation.PreDestroy
import org.slf4j.LoggerFactory
import org.springframework.beans.factory.annotation.Value
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.net.URLClassLoader
import java.nio.file.Files
import java.nio.file.Path
import java.util.ServiceConfigurationError
import java.util.ServiceLoader

@Service
class BattlePanelService(
    @param:Value("\${share.battle-panel.rules:}") private val rulesFile: String,
    @param:Value("\${share.battle-panel.engine:}") private val engineFile: String,
) {
    private val installation = lazy {
        if (rulesFile.isBlank() || engineFile.isBlank()) unavailable()
        val rules = Path.of(rulesFile)
        val engine = Path.of(engineFile)
        if (!Files.isRegularFile(rules) || !Files.isRegularFile(engine)) unavailable()

        val providerType = BattlePanelEngineProvider::class.java
        val loader = URLClassLoader(arrayOf(engine.toUri().toURL()), providerType.classLoader)
        try {
            val provider = ServiceLoader.load(providerType, loader).single()
            provider.open(rules) to loader
        } catch (error: Throwable) {
            runCatching(loader::close).exceptionOrNull()?.let(error::addSuppressed)
            if (error !is Exception && error !is ServiceConfigurationError && error !is LinkageError) throw error
            LoggerFactory.getLogger(javaClass).warn("Could not load battle panel engine", error)
            unavailable()
        }
    }

    fun catalog() = installation.value.first.catalog()

    internal fun preview(body: JsonNode): List<*> {
        checkInput(body.isObject && body.path("members").isArray && body.path("members").size() in 1..5, "请选择一至五名密探")
        for (member in body.path("members")) {
            val id = member.path("id")
            checkInput(member.isObject && id.isIntegralNumber && id.canConvertToInt(), "密探输入格式无效")
            for ((key, limit) in listOf("discs" to 3, "stones" to 6)) {
                val list = member.get(key) ?: continue
                val validRows = list.all { if (key == "discs") it.isIntegralNumber else it.isObject }
                checkInput(list.isArray && list.size() <= limit && validRows, "命盘或星石输入格式无效")
            }
            for (key in listOf("oddities", "base_override")) {
                val attrs = member.get(key) ?: continue
                if (key == "base_override" && attrs.isNull) continue
                checkInput(
                    attrs.isObject && attrs.size() <= 4 && attrs.all { it.isIntegralNumber && it.canConvertToInt() },
                    "奇闻或战斗基础格式无效",
                )
            }
        }
        return installation.value.first.preview(body)
    }

    @PreDestroy
    fun close() {
        if (installation.isInitialized()) installation.value.second.close()
    }

    private fun unavailable(): Nothing {
        throw OperatorApiException(HttpStatus.SERVICE_UNAVAILABLE, "battle_rules_unavailable", "当前环境尚未配置入战计算")
    }

    private fun checkInput(valid: Boolean, message: String) {
        if (!valid) throw OperatorApiException(HttpStatus.UNPROCESSABLE_ENTITY, "invalid_battle_panel", message)
    }
}

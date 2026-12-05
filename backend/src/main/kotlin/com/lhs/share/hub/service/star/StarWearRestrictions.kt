package com.lhs.share.hub.service.star

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.fasterxml.jackson.module.kotlin.readValue
import com.lhs.share.hub.repository.entity.OperatorCatalogEntity
import org.springframework.core.io.ClassPathResource

internal object StarWearRestrictions {
    private data class Rule(val subProf: List<String> = emptyList(), val prof: List<String> = emptyList(), val reason: String)

    private val rules = ClassPathResource("star/wear-restrictions.json").inputStream.use { stream ->
        jacksonObjectMapper().readValue<Map<String, Rule>>(stream)
    }
    private val subProfCodes = mapOf("神纪" to "shenji", "诡道" to "guidao", "破军" to "pojun", "岐黄" to "qihuang", "龙盾" to "longdun")

    fun isRestricted(name: String) = name in rules

    fun rejection(name: String, operator: OperatorCatalogEntity?): String? {
        val rule = rules[name] ?: return null
        val bySubProf = rule.subProf.isNotEmpty()
        val values = if (bySubProf) operator?.subProf.orEmpty() else operator?.prof.orEmpty()
        val known = values.map(String::trim).filterNot { it.isEmpty() || it == "未知" }
        val matches = if (bySubProf) {
            known.any { (subProfCodes[it] ?: it) in rule.subProf }
        } else {
            known.any { it in rule.prof }
        }
        if (matches) return null
        return if (known.isEmpty()) "缺少${if (bySubProf) "从属" else "属性"}资料，${rule.reason}" else rule.reason
    }
}

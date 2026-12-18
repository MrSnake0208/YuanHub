package com.lhs.share.hub.repository

import com.fasterxml.jackson.module.kotlin.jacksonObjectMapper
import com.fasterxml.jackson.module.kotlin.readValue
import com.lhs.share.hub.service.operator.OperatorApiException
import org.bson.Document
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Repository
import java.security.MessageDigest
import java.util.HexFormat

// Only materialized lookup data is accepted. Never execute code from a model.
internal class GrowthModel(
    val tiers: Map<Int, GrowthTier>,
    val refs: List<GrowthReference>,
    val extras: Map<Int, List<Int>>,
    val awake: List<Int>,
)

internal class GrowthReference(
    val name: String,
    val job: String,
    val rarity: Int,
    val index: Int,
    val alternate: Boolean,
    val sparse: Boolean,
)

internal class GrowthTier(val base: Map<String, List<Int>>, val curves: List<GrowthCurve>)

internal class GrowthCurve(
    val plan: List<Int>,
    val level: List<List<Int>>,
    val br: List<List<Int>>,
    val potential: List<List<Int>>,
    val star: List<List<Int>>,
    val alternate: List<Int>,
)

@Repository
class GrowthModelRepository(@param:Qualifier("hubMongoTemplate") private val mongo: MongoTemplate) {
    private val reader = jacksonObjectMapper()

    @Volatile
    private var cached: Pair<String, GrowthModel>? = null

    internal fun active(expected: String? = null): Pair<String, GrowthModel> {
        val version = mongo.findById("active", Document::class.java, "operator_growth_model_states")
            ?.getString("version") ?: unavailable()
        if (expected != null && expected != version) {
            throw OperatorApiException(HttpStatus.CONFLICT, "growth_changed", "模型已切换，请重新载入")
        }
        return cached?.takeIf { it.first == version } ?: load(version)
    }

    @Synchronized
    private fun load(version: String): Pair<String, GrowthModel> {
        cached?.takeIf { it.first == version }?.let { return it }
        val doc = mongo.findById(version, Document::class.java, "operator_growth_models") ?: unavailable()
        val payload = doc.getString("payload") ?: unavailable()
        val digest = MessageDigest.getInstance("SHA-256").digest(payload.toByteArray())
        if (HexFormat.of().formatHex(digest) != doc.getString("sha256")) unavailable()
        val data = try {
            reader.readValue<GrowthModel>(payload)
        } catch (_: Exception) {
            // Parser errors can contain fragments of private input.
            unavailable()
        }
        return (version to data).also { cached = it }
    }

    private fun unavailable(): Nothing =
        throw OperatorApiException(HttpStatus.SERVICE_UNAVAILABLE, "growth_unavailable", "当前环境尚无可用的成长模型")
}

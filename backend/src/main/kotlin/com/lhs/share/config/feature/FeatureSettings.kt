package com.lhs.share.config.feature

import io.github.oshai.kotlinlogging.KotlinLogging
import java.security.MessageDigest
import java.util.Collections
import java.util.HexFormat

private const val PROFILE = "YUANHUB_INSTANCE_PROFILE"
private const val PRESET = "YUANHUB_FEATURE_PRESET"
private const val SCHEMA_VERSION = 1
private val log = KotlinLogging.logger { }

data class FeatureValue(val value: Any, val source: String) {
    fun enabled(): Boolean = value == true || value == ShareMode.FULL || value == ShareMode.STRUCTURED
}

data class PublicFeatureConfig(
    val revision: String,
    val features: Map<String, Any>,
    val schemaVersion: Int = SCHEMA_VERSION,
)

data class ReleaseFeatureConfig(
    val instanceProfile: String,
    val inputFingerprint: String,
    val fullRevision: String,
    val publicRevision: String,
    val items: Map<String, FeatureValue>,
    val schemaVersion: Int = SCHEMA_VERSION,
)

class FeatureDisabledException(feature: Feature) : RuntimeException("该功能在当前站点未开放") {
    val publicKey = feature.key.takeIf { feature.isPublic }
}

/** 进程只解析一次。业务只接受已登记的强类型能力，公开响应从白名单单独构造。 */
class FeatureSettings private constructor(
    val publicConfig: PublicFeatureConfig,
    internal val releaseConfig: ReleaseFeatureConfig,
) {
    val shareMode: ShareMode get() = releaseConfig.items.getValue(Feature.ONLINE_SHARE.key).value as ShareMode

    fun isEnabled(feature: Feature): Boolean = releaseConfig.items.getValue(feature.key).enabled()

    /** 纯上传等新增授权不能继承兼容预设。 */
    fun isExplicitlyEnabled(feature: Feature): Boolean =
        isEnabled(feature) && releaseConfig.items.getValue(feature.key).source == "override"

    fun require(feature: Feature) {
        if (!isEnabled(feature)) throw FeatureDisabledException(feature)
    }

    companion object {
        val current: FeatureSettings by lazy { resolve(System.getenv()) }

        internal fun resolve(environment: Map<String, String>): FeatureSettings {
            verifyFeatureRegistry()
            val profile = environment[PROFILE]
            check(profile == null || profile == "controlled") { "$PROFILE 只允许 controlled" }
            val controlled = profile == "controlled"
            val inputs = environment.filterKeys { it.startsWith("YUANHUB_FEATURE_") }
            val supported = Feature.entries.map { it.envName } + PRESET
            for (name in inputs.keys) check(name in supported) { "不支持的功能变量: $name" }
            check(!controlled || PRESET in inputs) { "受控实例必须声明 $PRESET" }
            val preset = inputs[PRESET] ?: "full"
            check(preset == "full" || preset == "core") { "$PRESET 只允许 full 或 core" }

            val items = linkedMapOf<String, FeatureValue>()
            for (feature in Feature.entries) {
                val raw = inputs[feature.envName]
                val base = when {
                    raw != null -> FeatureValue(feature.parse(raw), "override")
                    controlled && feature.policy == Feature.Policy.STRICT -> FeatureValue(feature.core, "controlled-default")
                    else -> FeatureValue(if (preset == "full") feature.full else feature.core, "preset($preset)")
                }
                val blockedBy = feature.requires.firstOrNull { !items.getValue(it).enabled() }
                items[feature.key] = if (blockedBy != null && base.source != "controlled-default") {
                    log.info { "${feature.key} 依赖的 $blockedBy 已关闭" }
                    FeatureValue(feature.core, "dependency")
                } else {
                    base
                }
            }

            check(!controlled || !items.getValue(Feature.EXTERNAL_ANALYSIS.key).enabled()) {
                "受控实例不允许原始外部分析"
            }
            val visible = Feature.entries.filter { it.isPublic }.associate { it.key to items.getValue(it.key).value }
            val publicConfig = PublicFeatureConfig("p-" + digest(visible), Collections.unmodifiableMap(visible))
            val releaseConfig = ReleaseFeatureConfig(
                instanceProfile = profile ?: "uncontrolled",
                inputFingerprint = if (inputs.isEmpty()) "" else "sha256:" + digest(inputs),
                fullRevision = "f-" + digest(items.mapValues { it.value.value }),
                publicRevision = publicConfig.revision,
                items = Collections.unmodifiableMap(items),
            )
            return FeatureSettings(publicConfig, releaseConfig)
        }

        private fun digest(values: Map<String, *>): String {
            val canonical = values.toSortedMap().entries.joinToString("") { (key, value) -> "$key=$value\n" }
            return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(canonical.toByteArray()))
        }
    }
}

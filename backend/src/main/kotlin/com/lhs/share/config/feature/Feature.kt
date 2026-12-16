package com.lhs.share.config.feature

import com.fasterxml.jackson.annotation.JsonValue

enum class ShareMode(@get:JsonValue val code: String) {
    FULL("full"), STRUCTURED("structured"), DISABLED("disabled");

    override fun toString(): String = code
}

/** 依赖必须先登记。业务从 FeatureSettings 读取已解析的值。 */
enum class Feature(
    val key: String,
    val isPublic: Boolean,
    internal val full: Any = true,
    internal val core: Any = false,
    internal val policy: Policy = Policy.STRICT,
    internal val requires: List<String> = emptyList(),
    internal val since: String = "0.1.100",
) {
    PUBLIC_MEDIA_UPLOAD("publicMediaUpload", isPublic = true),
    CROSS_USER_VISIBILITY("crossUserVisibility", isPublic = true),
    SAMPLE_POSTS("samplePosts", isPublic = false, requires = listOf("crossUserVisibility")),
    EXTERNAL_ANALYSIS("externalAnalysis", isPublic = true),
    ONLINE_SHARE("onlineShare", isPublic = true, full = ShareMode.FULL, core = ShareMode.DISABLED),
    SHARE_OPERATOR_BOX("shareOperatorBox", isPublic = true, requires = listOf("onlineShare")),
    SHARE_STAR_BAG("shareStarBag", isPublic = true, requires = listOf("onlineShare")),
    THIRD_PARTY_CONNECTIONS("thirdPartyConnections", isPublic = true),
    OPERATOR_MATCH("operatorMatch", isPublic = true, requires = listOf("thirdPartyConnections")),
    SYNC_DOWNLOAD("syncDownload", isPublic = true, requires = listOf("thirdPartyConnections")),
    DATA_SYNC("dataSync", isPublic = true, policy = Policy.COMPAT, requires = listOf("thirdPartyConnections")),
    TASK_EXECUTION("taskExecution", isPublic = true, requires = listOf("thirdPartyConnections")),
    DIAGNOSTICS_INTAKE("diagnosticsIntake", isPublic = false, requires = listOf("thirdPartyConnections")),
    ;

    internal val envName = "YUANHUB_FEATURE_$name"
    internal val type: String get() = if (this == ONLINE_SHARE) "ENUM(full|structured|disabled)" else "BOOL"

    internal fun parse(raw: String): Any = when (this) {
        ONLINE_SHARE -> ShareMode.entries.singleOrNull { it.code == raw } ?: error("$envName 只允许 full、structured 或 disabled")
        else -> raw.toBooleanStrictOrNull() ?: error("$envName 只允许 true 或 false")
    }

    internal enum class Policy { STRICT, COMPAT }
}

private const val MANIFEST = "/yuanhub/feature-settings.tsv"

internal fun verifyFeatureRegistry(manifest: List<String> = readManifest()) {
    val registered = mutableSetOf<String>()
    val expected = buildList {
        add("key\tenvName\ttype\tfull\tcore\tpolicy\tpublic\trequires\tsince")
        for (feature in Feature.entries) {
            with(feature) {
                check(requires.all { it in registered }) { "$key 依赖未先注册的能力" }
                check(registered.add(key)) { "能力重复注册: $key" }
                check(policy != Feature.Policy.COMPAT || key == "dataSync") { "$key 不允许使用 COMPAT" }
                val dependencies = requires.joinToString(",").ifEmpty { "-" }
                check(parse(full.toString()) == full && parse(core.toString()) == core)
                add("$key\t$envName\t$type\t$full\t$core\t$policy\t$isPublic\t$dependencies\t$since")
            }
        }
        add("# protections=I1,I2,I3,I4,I5,I6,I7,I8,I9,T1,T2,T3,T4")
    }
    check(manifest == expected) { "$MANIFEST 与能力注册表不一致" }
}

private fun readManifest(): List<String> =
    checkNotNull(Feature::class.java.getResourceAsStream(MANIFEST)) { "缺少 $MANIFEST" }.bufferedReader().use { it.readLines() }

package com.lhs.share.config.feature

/** 只登记已覆盖全部执行点的布尔能力。依赖必须先登记。 */
enum class Feature(
    val key: String,
    val isPublic: Boolean,
    internal val full: Boolean = true,
    internal val policy: Policy = Policy.STRICT,
    internal val requires: List<String> = emptyList(),
    internal val since: String = "0.1.100",
) {
    PUBLIC_MEDIA_UPLOAD("publicMediaUpload", isPublic = true),
    SAMPLE_POSTS("samplePosts", isPublic = false),
    EXTERNAL_ANALYSIS("externalAnalysis", isPublic = true),
    ;

    internal val envName = "YUANHUB_FEATURE_$name"
    internal val core = false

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
                add("$key\t$envName\tBOOL\t$full\t$core\t$policy\t$isPublic\t$dependencies\t$since")
            }
        }
    }
    check(manifest == expected) { "$MANIFEST 与能力注册表不一致" }
}

private fun readManifest(): List<String> =
    checkNotNull(Feature::class.java.getResourceAsStream(MANIFEST)) { "缺少 $MANIFEST" }.bufferedReader().use { it.readLines() }

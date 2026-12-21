package com.lhs.share.hub.service.consent

import com.fasterxml.jackson.core.JsonParser
import com.fasterxml.jackson.databind.DeserializationFeature
import com.fasterxml.jackson.databind.JsonNode
import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.config.feature.FeatureSettings
import org.springframework.context.annotation.Bean
import org.springframework.context.annotation.Configuration
import org.springframework.http.HttpStatus
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.security.MessageDigest
import java.time.Instant
import java.util.HexFormat

class ConsentException(val status: HttpStatus, val code: String, message: String) : RuntimeException(message)

internal fun unavailable(): Nothing =
    throw ConsentException(HttpStatus.SERVICE_UNAVAILABLE, "state_unavailable", "暂时无法确认当前版本，请稍后再试。")
internal fun changed(): Nothing =
    throw ConsentException(HttpStatus.CONFLICT, "document_changed", "版本已变化，请查看本次更新。")
internal fun conflict(): Nothing =
    throw ConsentException(HttpStatus.CONFLICT, "choice_changed", "选择已变化，请重新核对。")
internal fun missing(): Nothing =
    throw ConsentException(HttpStatus.UNPROCESSABLE_ENTITY, "registration_precondition_missing", "请核对本次说明和选择。")

internal fun digest(bytes: ByteArray): String =
    HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes))

/** Only approved, already announced documents belong here. No drafts or player-specific values. */
data class DocumentVersion(
    val kind: String,
    val id: String,
    val generation: Long,
    val publishedAt: Instant,
    val effectiveAt: Instant,
    val summary: String,
    val sha256: String,
    val purposes: Map<String, Long>,
    val withdrawnAt: Instant? = null,
)

data class PublishedDocument(val version: DocumentVersion, val text: String)

data class DocumentIndex(
    val enabled: Boolean,
    val site: String,
    val contact: String,
    val terms: DocumentVersion,
    val privacy: DocumentVersion,
    val upcoming: DocumentVersion?,
    val history: List<DocumentVersion>,
    val requiredAt: Instant,
    val enforcementActive: Boolean,
)

class DocumentCatalog private constructor(
    val site: String,
    private val contact: String,
    private val requiredAt: Instant,
    private val versions: List<PublishedDocument>,
) {
    val enabled get() = versions.isNotEmpty()

    fun index(now: Instant = Instant.now()): DocumentIndex {
        val history = versions.map { it.version }.filter { !it.publishedAt.isAfter(now) }
        val live = history.filter { it.withdrawnAt?.isAfter(now) != false }
        fun current(kind: String) = live.lastOrNull { it.kind == kind && !it.effectiveAt.isAfter(now) } ?: unavailable()
        val terms = current("S")
        return DocumentIndex(
            true, site, contact, terms, current("P"),
            live.firstOrNull { it.kind == "S" && it.generation > terms.generation && it.effectiveAt.isAfter(now) },
            history.asReversed(), requiredAt, !now.isBefore(requiredAt),
        )
    }

    fun document(kind: String, id: String? = null, now: Instant = Instant.now()): PublishedDocument {
        if (enabled && kind in setOf("S", "P")) {
            val version = id ?: index(now).let { if (kind == "S") it.terms.id else it.privacy.id }
            versions.singleOrNull { it.version.kind == kind && it.version.id == version && !it.version.publishedAt.isAfter(now) }
                ?.let { return it }
        }
        throw ConsentException(HttpStatus.NOT_FOUND, "document_not_found", "找不到此版本。")
    }

    companion object {
        private val key = Regex("[A-Za-z0-9][A-Za-z0-9_.-]{0,63}")
        private val sha = Regex("[a-f0-9]{64}")
        private val draft = Regex(
            """【待|尚未生效|审阅稿|待填|待确认|待补充|待定稿|草稿|占位符|\{\{|\b(?:TODO|TBD|FIXME|DRAFT)\b""",
            RegexOption.IGNORE_CASE,
        )
        private val packageFields = setOf("approved", "site", "contact", "required_at", "documents")
        private val versionFields = setOf("kind", "id", "generation", "published_at", "effective_at", "summary", "sha256", "text")
        private val purposes = setOf("sharing", "tools", "feedbackDevice")
        private val mapper = ObjectMapper().enable(JsonParser.Feature.STRICT_DUPLICATE_DETECTION)
            .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS)
        internal val legacy = DocumentCatalog("", "", Instant.MAX, emptyList())

        internal fun fromPath(root: Path, checksum: String?, controlled: Boolean): DocumentCatalog {
            if (!controlled && checksum == null) return legacy
            require(checksum != null && sha.matches(checksum)) { "未指定生效文档的 SHA-256" }
            val file = root.resolve("$checksum.json")
            require(Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS) && Files.size(file) in 1..4_194_304)
            val bytes = Files.readAllBytes(file)
            require(digest(bytes) == checksum) { "文档发布包摘要不符" }
            return parse(bytes).also { it.index() }
        }

        internal fun parse(bytes: ByteArray): DocumentCatalog {
            val root = mapper.readTree(bytes)
            require(root.isObject && root.fieldNames().asSequence().toSet() == packageFields)
            fun JsonNode.string(name: String, max: Int): String = requireNotNull(path(name).textValue()).also {
                require(it.isNotBlank() && it.length <= max && !it.contains('\u0000') && !draft.containsMatchIn(it))
            }
            fun JsonNode.revision(name: String) = path(name).let {
                require(it.isIntegralNumber && it.canConvertToLong() && it.longValue() in 1..9_007_199_254_740_991L)
                it.longValue()
            }
            require(root.path("approved").isBoolean && root.path("approved").booleanValue())
            val site = root.string("site", 64).also { require(key.matches(it)) }
            val contact = root.string("contact", 254)
            require(Regex("""(?:qq-group:[1-9][0-9]{4,10}|[a-zA-Z0-9._+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,})""").matches(contact))
            val required = Instant.parse(root.string("required_at", 40))
            val list = root.path("documents")
            require(list.isArray && list.size() in 2..256)
            val documents = list.map { node ->
                val kind = node.string("kind", 1)
                require(kind in setOf("S", "P"))
                val fields = if (kind == "P") versionFields + "purposes" else versionFields
                require(node.fieldNames().asSequence().toSet() - "withdrawn_at" == fields)
                val id = node.string("id", 64).also { require(key.matches(it)) }
                val content = node.string("text", 120_000)
                val checksum = digest(content.toByteArray())
                require(node.string("sha256", 64) == checksum)
                val scope = if (kind == "P") {
                    val p = node.path("purposes")
                    require(p.isObject && p.fieldNames().asSequence().toSet() == purposes)
                    purposes.associateWith { p.revision(it) }
                } else emptyMap()
                val meta = DocumentVersion(
                    kind, id, node.revision("generation"),
                    Instant.parse(node.string("published_at", 40)), Instant.parse(node.string("effective_at", 40)),
                    node.string("summary", 600), checksum, scope,
                    node.get("withdrawn_at")?.let { Instant.parse(node.string("withdrawn_at", 40)) },
                )
                require(meta.publishedAt <= meta.effectiveAt && meta.publishedAt <= Instant.now())
                require(meta.withdrawnAt == null || (meta.withdrawnAt in meta.publishedAt..<meta.effectiveAt && meta.withdrawnAt <= Instant.now()))
                PublishedDocument(meta, content)
            }.sortedBy { it.version.effectiveAt }
            require(documents.distinctBy { it.version.kind to it.version.id.lowercase() }.size == documents.size)
            for (kind in listOf("S", "P")) {
                val series = documents.map { it.version }.filter { it.kind == kind && it.withdrawnAt == null }
                require(series.isNotEmpty() && series.first().effectiveAt <= required)
                for ((prior, next) in series.zipWithNext()) {
                    require(prior.effectiveAt < next.effectiveAt && prior.generation <= next.generation)
                    require(prior.purposes.all { (key, revision) -> next.purposes.getValue(key) >= revision })
                    if (kind == "S" && next.generation != prior.generation) require(next.publishedAt < next.effectiveAt)
                    if (kind == "P" && next.generation != prior.generation) require(next.purposes != prior.purposes)
                }
            }
            return DocumentCatalog(site, contact, required, documents)
        }
    }
}

@Configuration
class DocumentConfiguration {
    @Bean
    fun consentWebConfiguration(service: ConsentService) = com.lhs.share.config.security.ConsentWebConfiguration(service)

    @Bean
    fun documentCatalog(settings: FeatureSettings): DocumentCatalog =
        DocumentCatalog.fromPath(
            Path.of("shared/documents"), System.getenv("YUANHUB_DOCUMENTS_SHA256"),
            settings.releaseConfig.instanceProfile == "controlled",
        )
}

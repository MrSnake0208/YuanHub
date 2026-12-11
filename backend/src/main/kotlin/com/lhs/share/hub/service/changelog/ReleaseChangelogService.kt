package com.lhs.share.hub.service.changelog

import com.fasterxml.jackson.databind.ObjectMapper
import com.fasterxml.jackson.databind.node.ArrayNode
import com.lhs.share.hub.controller.changelog.request.ReleaseChangelogDraftRequest
import com.lhs.share.hub.controller.changelog.request.ReleaseChangelogItem
import com.lhs.share.hub.controller.changelog.response.ReleaseChangelogDraftResult
import com.lhs.share.hub.repository.ChangelogEntryRepository
import com.lhs.share.hub.repository.entity.ChangelogEntry
import com.lhs.share.hub.repository.entity.ChangelogRevisionState
import com.lhs.share.hub.repository.entity.ChangelogWorkingRevision
import com.lhs.share.hub.repository.entity.toChangelogDate
import org.springframework.dao.DuplicateKeyException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant

/**
 * Turns one frontend release into a changelog draft.
 *
 * This path is deliberately separate from [ChangelogService]: it is authorised by a write
 * token instead of admin permissions, it can only create drafts (never publish), and it is
 * idempotent per version label so a retried workflow step is harmless.
 */
@Service
class ReleaseChangelogService(
    private val repository: ChangelogEntryRepository,
    private val validator: ChangelogContentValidator,
    private val objectMapper: ObjectMapper,
) {
    fun createDraft(request: ReleaseChangelogDraftRequest): ReleaseChangelogDraftResult {
        val requestedLabel = normalize(request.versionLabel, "version_label", MAX_VERSION)
        val bareVersion = requestedLabel.removePrefix("v")
        if (!VERSION.matches(bareVersion)) invalid("version_label", "版本号须为 X.Y.Z，可包含预发布后缀（例如 -beta.1）")
        val versionLabel = "v$bareVersion"
        if (versionLabel.length > MAX_VERSION) invalid("version_label", "version_label 长度不能超过 $MAX_VERSION")
        val title = normalizeChangelogTitle(request.title ?: "YuanHub $versionLabel")
        val now = Instant.now()
        val today = now.toChangelogDate()
        val releaseDate = parseChangelogReleaseDate(request.releaseDate, today) ?: today
        val requested = request.sections.orEmpty()
        if (requested.size > MAX_SECTIONS) invalid("sections", "分类不能超过 $MAX_SECTIONS 个")
        val sections = mutableListOf<Pair<String, List<ReleaseChangelogItem>>>()
        var entries = 0
        requested.forEach { section ->
            val label = normalize(section.label, "sections.label", MAX_LABEL)
            val items = section.items.orEmpty()
            if (label.isEmpty()) {
                if (items.isNotEmpty()) invalid("sections.label", "分类标题不能为空")
                return@forEach
            }
            if (items.isEmpty()) return@forEach
            entries += items.size
            sections += label to items
        }
        if (entries == 0) invalid("sections", "至少需要一条更新条目")
        if (entries > MAX_ITEMS) invalid("sections", "条目不能超过 $MAX_ITEMS 条")

        val body = objectMapper.createObjectNode().also { doc ->
            doc.put("type", "doc")
            val content = doc.putArray("content")
            sections.forEach { (label, items) -> appendSection(content, label, items) }
        }
        val validated = validator.validate(body, SYSTEM_AUTHOR, emptySet())
        if (repository.existsByVersionLabelIn(listOf(versionLabel, bareVersion))) {
            return ReleaseChangelogDraftResult("exists", null, versionLabel)
        }
        val entry = ChangelogEntry(
            id = "chg_release_$versionLabel",
            createdBy = SYSTEM_AUTHOR,
            createdAt = now,
            updatedBy = SYSTEM_AUTHOR,
            updatedAt = now,
            workingRevision = ChangelogWorkingRevision(
                revision = 1,
                state = ChangelogRevisionState.DRAFT,
                title = title,
                versionLabel = versionLabel,
                body = validated.body,
                mediaIds = validated.mediaIds,
                authoredBy = SYSTEM_AUTHOR,
                updatedBy = SYSTEM_AUTHOR,
                updatedAt = now,
                releaseDate = releaseDate,
                notify = request.notify ?: false,
            ),
        )
        // MongoDB 的 _id 唯一性保证并发请求只有一个能插入，不覆盖已有草稿。
        val saved = try {
            repository.insert(entry)
        } catch (_: DuplicateKeyException) {
            return ReleaseChangelogDraftResult("exists", null, versionLabel)
        }
        return ReleaseChangelogDraftResult("created", saved.id, versionLabel)
    }

    /** One h3 per category, then a bullet list whose items bold the module name. */
    private fun appendSection(content: ArrayNode, label: String, items: List<ReleaseChangelogItem>) {
        val heading = content.addObject()
        heading.put("type", "heading")
        heading.putObject("attrs").put("level", 3)
        heading.putArray("content").addObject().put("type", "text").put("text", label)
        val list = content.addObject()
        list.put("type", "bulletList")
        val listContent = list.putArray("content")
        items.forEach { item ->
            val text = normalize(item.text, "sections.items.text", MAX_TEXT)
            if (text.isEmpty()) invalid("sections.items.text", "条目描述不能为空")
            val module = item.module?.trim().orEmpty().takeIf { it.isNotEmpty() }
            if (module != null && module.length > MAX_MODULE) {
                invalid("sections.items.module", "模块名不能超过 $MAX_MODULE 个字符")
            }
            val paragraph = listContent.addObject().put("type", "listItem").putArray("content").addObject()
            paragraph.put("type", "paragraph")
            val inline = paragraph.putArray("content")
            if (module == null) {
                inline.addObject().put("type", "text").put("text", text)
            } else {
                inline.addObject().put("type", "text").put("text", module).putArray("marks").addObject().put("type", "bold")
                inline.addObject().put("type", "text").put("text", " $text")
            }
        }
    }

    private fun normalize(value: String?, field: String, max: Int): String {
        val normalized = value?.trim().orEmpty()
        if (normalized.length > max) invalid(field, "$field 长度不能超过 $max")
        return normalized
    }

    private fun invalid(field: String, message: String): Nothing = throw ChangelogApiException(
        HttpStatus.UNPROCESSABLE_ENTITY,
        "schema_validation_failed",
        message,
        field,
    )

    private companion object {
        const val SYSTEM_AUTHOR = "system:release"

        // Keep the version grammar aligned with scripts/release_gate.py.
        val VERSION = Regex("""(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?""")
        const val MAX_VERSION = 40
        const val MAX_LABEL = 60
        const val MAX_MODULE = 40
        const val MAX_TEXT = 500
        const val MAX_SECTIONS = 12
        const val MAX_ITEMS = 100
    }
}

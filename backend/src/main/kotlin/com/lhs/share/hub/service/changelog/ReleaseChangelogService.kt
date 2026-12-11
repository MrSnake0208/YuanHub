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
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import java.time.Instant
import java.time.LocalDate
import java.time.format.DateTimeParseException
import java.util.UUID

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
    @Transactional(transactionManager = "hubTransactionManager")
    fun createDraft(request: ReleaseChangelogDraftRequest): ReleaseChangelogDraftResult {
        // 站内后台新建条目的 versionLabel 形如 v0.6.0；这里统一成同一写法再入库。
        val requestedLabel = normalize(request.versionLabel, "version_label", MAX_VERSION)
        if (!VERSION_LABEL.matches(requestedLabel)) invalid("version_label", "版本号只能包含字母、数字、点和连字符")
        val bareVersion = requestedLabel.removePrefix("v").removePrefix("V")
        if (bareVersion.isEmpty()) invalid("version_label", "版本号不能只有 v")
        val versionLabel = "v$bareVersion"
        if (versionLabel.length > MAX_VERSION) invalid("version_label", "version_label 长度不能超过 $MAX_VERSION")
        if (repository.existsByVersionLabelIn(listOf(versionLabel, bareVersion))) {
            return ReleaseChangelogDraftResult("exists", null, versionLabel)
        }
        val title = normalize(request.title ?: "YuanHub $versionLabel", "title", MAX_TITLE)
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

        val now = Instant.now()
        val body = objectMapper.createObjectNode().also { doc ->
            doc.put("type", "doc")
            val content = doc.putArray("content")
            sections.forEach { (label, items) -> appendSection(content, label, items) }
        }
        val validated = validator.validate(body, SYSTEM_AUTHOR, emptySet())
        val entry = ChangelogEntry(
            id = "chg_${UUID.randomUUID().toString().replace("-", "")}",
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
                releaseDate = parseReleaseDate(request.releaseDate, now.toChangelogDate()),
                notify = request.notify ?: false,
            ),
        )
        val saved = try {
            repository.save(entry)
        } catch (_: OptimisticLockingFailureException) {
            throw ChangelogApiException(HttpStatus.CONFLICT, "version_conflict", "内容已被其他人修改，请刷新后重试")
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

    private fun parseReleaseDate(value: String?, today: LocalDate): LocalDate {
        if (value == null) return today
        if (value.length != 10) invalid("release_date", "日期格式须为 YYYY-MM-DD")
        val date = try {
            LocalDate.parse(value)
        } catch (_: DateTimeParseException) {
            invalid("release_date", "请填写有效日期（YYYY-MM-DD）")
        }
        if (date.isAfter(today)) invalid("release_date", "日期不能晚于北京时间今天")
        return date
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
        val VERSION_LABEL = Regex("^[vV]?[0-9A-Za-z][0-9A-Za-z.+-]*$")
        const val MAX_VERSION = 40
        const val MAX_TITLE = 120
        const val MAX_LABEL = 60
        const val MAX_MODULE = 40
        const val MAX_TEXT = 500
        const val MAX_SECTIONS = 12
        const val MAX_ITEMS = 100
    }
}

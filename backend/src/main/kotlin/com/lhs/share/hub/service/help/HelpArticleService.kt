package com.lhs.share.hub.service.help

import com.lhs.share.common.controller.PagedDTO
import com.lhs.share.hub.controller.help.request.HelpArticleCreateRequest
import com.lhs.share.hub.controller.help.request.HelpArticleDraftRequest
import com.lhs.share.hub.controller.help.response.HelpArticleAdminDetail
import com.lhs.share.hub.controller.help.response.HelpArticleAdminItem
import com.lhs.share.hub.controller.help.response.HelpArticleOptions
import com.lhs.share.hub.controller.help.response.HelpArticlePublicDetail
import com.lhs.share.hub.controller.help.response.HelpArticlePublicItem
import com.lhs.share.hub.controller.help.response.HelpArticlePublicationInfo
import com.lhs.share.hub.controller.help.response.HelpArticleStatus
import com.lhs.share.hub.controller.help.response.HelpPageOption
import com.lhs.share.hub.controller.help.response.HelpRevisionItem
import com.lhs.share.hub.repository.HelpArticleRepository
import com.lhs.share.hub.repository.HelpArticleRevisionRepository
import com.lhs.share.hub.repository.HelpCategoryCatalogRepository
import com.lhs.share.hub.repository.entity.AdminAuditAction
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.AdminAuditSnapshot
import com.lhs.share.hub.repository.entity.HELP_UNCATEGORIZED
import com.lhs.share.hub.repository.entity.HelpArticle
import com.lhs.share.hub.repository.entity.HelpArticleContent
import com.lhs.share.hub.repository.entity.HelpArticlePublication
import com.lhs.share.hub.repository.entity.HelpArticleRevision
import com.lhs.share.hub.repository.entity.HelpCategory
import com.lhs.share.hub.repository.entity.HelpCategoryCatalog
import com.lhs.share.hub.repository.entity.HelpRevisionAction
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.mongodb.MongoException
import org.springframework.beans.factory.annotation.Qualifier
import org.springframework.dao.DuplicateKeyException
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.data.domain.PageRequest
import org.springframework.data.domain.Sort
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.support.TransactionTemplate
import java.time.Instant
import java.util.UUID

class HelpArticleApiException(
    val status: HttpStatus,
    val code: String,
    override val message: String,
    val lines: List<Int>? = null,
) : RuntimeException(message)

@Service
class HelpArticleService(
    private val repository: HelpArticleRepository,
    private val revisions: HelpArticleRevisionRepository,
    private val categories: HelpCategoryCatalogRepository,
    private val authorization: AdminAuthorizationService,
    private val audit: AdminAuditService,
    @param:Qualifier("hubTransactionTemplate") private val transaction: TransactionTemplate,
) {
    fun publicArticles(): List<HelpArticlePublicItem> {
        val categories = categoryList()
        return repository.findPublic().map { publicDetail(it, categories) }
            .sortedWith(compareBy({ it.categoryOrder }, { it.sortOrder }, { it.id }))
            .map { item ->
                HelpArticlePublicItem(
                    item.id, item.title, item.aliases, item.revision, item.publishedAt,
                    item.categoryId, item.categoryName, item.categoryOrder, item.pageKeys, item.sortOrder,
                )
            }
    }

    fun publicArticle(id: String): HelpArticlePublicDetail = publicDetail(find(id), categoryList())

    fun publicForPage(pageKey: String): List<HelpArticlePublicDetail> {
        if (PAGES.none { it.key == pageKey }) invalid("未知的关联页面")
        val categories = categoryList()
        return repository.findPublicForPage(pageKey).map { publicDetail(it, categories) }
            .sortedWith(compareBy({ it.sortOrder }, { it.id }))
    }

    fun searchPublic(query: String): List<HelpArticlePublicDetail> {
        val term = query.trim()
        if (term.isEmpty() || query.length > 120 || term.any(Char::isISOControl)) invalid("关键词须为 1 至 120 个字符")
        val sort = Sort.by("published.content.sortOrder", "id")
        val categories = categoryList()
        return repository.searchPublic(Regex.escape(term), PageRequest.of(0, 20, sort)).map { publicDetail(it, categories) }
    }

    private fun publicDetail(article: HelpArticle, categories: List<HelpCategory>): HelpArticlePublicDetail {
        if (article.deletedAt != null) notFound()
        val published = article.published ?: notFound()
        val content = published.content
        val categoryOrder = categories.indexOfFirst { it.id == content.categoryId }
        val category = categories.getOrElse(categoryOrder) { UNCATEGORIZED }
        return HelpArticlePublicDetail(
            article.id, content.title, content.markdown, "/help/${article.id}", published.revision, published.publishedAt,
            content.aliases, category.id, category.name, categoryOrder.takeIf { it >= 0 } ?: categories.lastIndex,
            content.pageKeys, content.sortOrder,
        )
    }

    fun imageAuditContext(actor: String, articleId: String?): AdminAuditSnapshot {
        requireWrite(actor)
        val article = articleId?.let(::find)
        if (article?.deletedAt != null) conflict("help_article_deleted_state", "已删除的文章不能上传图片")
        return AdminAuditSnapshot(helpArticleId = article?.id, helpVersion = article?.version)
    }

    fun options(actor: String): HelpArticleOptions {
        requireWrite(actor)
        return HelpArticleOptions(categoryList(), PAGES)
    }

    fun adminArticles(actor: String): List<HelpArticleAdminItem> {
        requireWrite(actor)
        return repository.findAll(Sort.by("working.sortOrder", "id")).map {
            HelpArticleAdminItem(
                it.id, it.working.title, status(it), it.working.aliases, it.working.categoryId, it.working.pageKeys,
                it.working.sortOrder, checkNotNull(it.version), it.deletedBy, it.deletedAt,
            )
        }
    }

    fun adminArticle(actor: String, id: String): HelpArticleAdminDetail {
        requireWrite(actor)
        return detail(find(id))
    }

    fun history(actor: String, id: String, page: Int, size: Int): PagedDTO<HelpRevisionItem> {
        requireWrite(actor)
        find(id)
        if (page < 1 || size !in 1..100) invalid("请提供有效的页码和每页条数")
        val history = revisions.findByArticleIdOrderByVersionDesc(id, PageRequest.of(page - 1, size))
        return PagedDTO(
            history.hasNext(),
            page,
            history.totalElements,
            history.content.map {
                HelpRevisionItem(it.version, it.action, it.actor, it.createdAt)
            },
        )
    }

    fun historyVersion(actor: String, id: String, version: Long): HelpArticleRevision {
        requireWrite(actor)
        return revision(id, version)
    }

    fun create(actor: String, request: HelpArticleCreateRequest): HelpArticleAdminDetail = atomic(actor) {
        if (!SLUG.matches(request.id)) {
            invalid("文章 ID 须为 2 至 48 个小写英文字母、数字或连字符，首尾须为字母或数字")
        }
        val working = content(request.title, request.aliases, request.markdown, request.categoryId, request.pageKeys, request.sortOrder)
        val article = try {
            repository.insert(HelpArticle(id = request.id, working = working, updatedBy = actor, updatedAt = Instant.now()))
        } catch (_: DuplicateKeyException) {
            throw HelpArticleApiException(HttpStatus.CONFLICT, "help_article_id_conflict", "这个文章 ID 已被使用")
        }
        append(actor, HelpRevisionAction.CREATED, null, article)
        detail(article)
    }

    fun saveDraft(actor: String, id: String, request: HelpArticleDraftRequest): HelpArticleAdminDetail =
        change(actor, id, request.expectedVersion, HelpRevisionAction.SAVED) { article ->
            val old = article.working
            article.copy(
                working = content(
                    request.title,
                    request.aliases,
                    request.markdown,
                    request.categoryId ?: old.categoryId,
                    request.pageKeys ?: old.pageKeys,
                    request.sortOrder ?: old.sortOrder,
                ),
            )
        }

    fun publish(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail =
        change(actor, id, expectedVersion, HelpRevisionAction.PUBLISHED) { article ->
            if (article.working.markdown.isBlank()) invalid("发布前请填写 Markdown 正文")
            HelpMarkdown.validate(article.working.markdown)
            val revision = article.lastRevision + 1
            val published = HelpArticlePublication(
                article.working,
                revision,
                Instant.now(),
                actor,
                checkNotNull(article.version) + 1,
            )
            article.copy(published = published, lastRevision = revision, withdrawn = false)
        }

    fun withdraw(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail =
        change(actor, id, expectedVersion, HelpRevisionAction.WITHDRAWN) { article ->
            if (article.published == null) conflict("help_article_not_published", "当前文章没有可撤下的公开版本")
            article.copy(published = null, withdrawn = true)
        }

    fun delete(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail =
        change(actor, id, expectedVersion, HelpRevisionAction.DELETED) {
            it.copy(deletedAt = Instant.now(), deletedBy = actor, published = null)
        }

    fun restore(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail =
        change(actor, id, expectedVersion, HelpRevisionAction.RESTORED) {
            it.copy(deletedAt = null, deletedBy = null, published = null, withdrawn = false)
        }

    fun restoreHistory(actor: String, id: String, expectedVersion: Long?, sourceVersion: Long): HelpArticleAdminDetail =
        change(actor, id, expectedVersion, HelpRevisionAction.HISTORY_RESTORED, sourceVersion) { article ->
            val old = revision(id, sourceVersion).content
            val catalog = catalog()
            if (catalog.entries.any { it.id == old.categoryId }) {
                categories.save(catalog)
                article.copy(working = old)
            } else {
                article.copy(working = old.copy(categoryId = HELP_UNCATEGORIZED))
            }
        }

    fun createCategory(actor: String, rawName: String): List<HelpCategory> = atomic(actor) {
        val catalog = catalog()
        if (catalog.entries.size >= 100) invalid("最多可创建 100 个分类")
        val category = HelpCategory(UUID.randomUUID().toString(), categoryName(catalog, rawName))
        categories.save(catalog.copy(entries = catalog.entries + category))
        categoryAudit(actor, AdminAuditAction.HELP_CATEGORY_CREATED, category.id, after = categorySnapshot(category))
        catalog.entries + category + UNCATEGORIZED
    }

    fun renameCategory(actor: String, id: String, rawName: String): List<HelpCategory> = atomic(actor) {
        val catalog = catalog()
        val previous = category(catalog, id)
        val next = previous.copy(name = categoryName(catalog, rawName, id))
        val entries = catalog.entries.map { if (it.id == id) next else it }
        categories.save(catalog.copy(entries = entries))
        categoryAudit(actor, AdminAuditAction.HELP_CATEGORY_RENAMED, id, categorySnapshot(previous), categorySnapshot(next))
        entries + UNCATEGORIZED
    }

    fun moveCategory(actor: String, id: String, delta: Int): List<HelpCategory> = atomic(actor) {
        val catalog = catalog()
        val previous = category(catalog, id)
        val entries = catalog.entries.toMutableList()
        val index = entries.indexOf(previous)
        if (delta !in listOf(-1, 1) || index + delta !in entries.indices) invalid("无法移到指定位置")
        entries.removeAt(index)
        entries.add(index + delta, previous)
        categories.save(catalog.copy(entries = entries))
        categoryAudit(
            actor,
            AdminAuditAction.HELP_CATEGORY_REORDERED,
            id,
            AdminAuditSnapshot(helpCategoryOrder = catalog.entries.map { it.id }),
            AdminAuditSnapshot(helpCategoryOrder = entries.map { it.id }),
        )
        entries + UNCATEGORIZED
    }

    fun deleteCategory(actor: String, id: String): List<HelpCategory> = atomic(actor) {
        val catalog = catalog()
        val previous = category(catalog, id)
        val entries = catalog.entries.filterNot { it.id == id }
        categories.save(catalog.copy(entries = entries))
        repository.findInCategory(id).forEach { article ->
            val published = article.published
            persist(
                actor,
                HelpRevisionAction.CATEGORY_REMOVED,
                article,
                article.copy(
                    working = article.working.withoutCategory(id),
                    published = published?.copy(content = published.content.withoutCategory(id)),
                ),
            )
        }
        categoryAudit(actor, AdminAuditAction.HELP_CATEGORY_DELETED, id, before = categorySnapshot(previous))
        entries + UNCATEGORIZED
    }

    private fun HelpArticleContent.withoutCategory(id: String) = if (categoryId == id) copy(categoryId = HELP_UNCATEGORIZED) else this

    private fun categoryAudit(
        actor: String,
        action: AdminAuditAction,
        id: String,
        before: AdminAuditSnapshot? = null,
        after: AdminAuditSnapshot? = null,
    ) {
        audit.record(AdminAuditLog(actorUserId = actor, action = action, targetResource = id, before = before, after = after))
    }

    private fun categorySnapshot(category: HelpCategory) =
        AdminAuditSnapshot(helpCategoryId = category.id, helpCategoryName = category.name)

    private fun category(catalog: HelpCategoryCatalog, id: String): HelpCategory {
        if (id == HELP_UNCATEGORIZED) invalid("未分类为固定分类")
        return catalog.entries.firstOrNull { it.id == id }
            ?: throw HelpArticleApiException(HttpStatus.NOT_FOUND, "help_category_not_found", "分类不存在，请重新加载")
    }

    private fun categoryName(catalog: HelpCategoryCatalog, raw: String, exclude: String? = null): String {
        val name = raw.trim()
        if (name.isEmpty() || name.length > 24) invalid("分类名称须为 1 至 24 个字符")
        if ((catalog.entries + UNCATEGORIZED).any { it.id != exclude && it.name.equals(name, ignoreCase = true) }) {
            conflict("help_category_name_conflict", "分类名称已被使用")
        }
        return name
    }

    private fun catalog() = categories.findById("categories").orElseGet { HelpCategoryCatalog() }

    private fun categoryList() = catalog().entries + UNCATEGORIZED

    private fun revision(id: String, version: Long): HelpArticleRevision = revisions.findById("$id:$version").orElseThrow {
        HelpArticleApiException(HttpStatus.NOT_FOUND, "help_revision_not_found", "找不到该历史版本")
    }

    private fun change(
        actor: String,
        id: String,
        expectedVersion: Long?,
        action: HelpRevisionAction,
        sourceVersion: Long? = null,
        update: (HelpArticle) -> HelpArticle,
    ): HelpArticleAdminDetail = atomic(actor) {
        if (expectedVersion == null || expectedVersion < 0) invalid("请提供有效的文章版本")
        val article = find(id)
        if (article.version != expectedVersion) versionConflict()
        if ((article.deletedAt != null) != (action == HelpRevisionAction.RESTORED)) {
            conflict("help_article_deleted_state", "文章删除状态已变化，请重新加载")
        }
        detail(persist(actor, action, article, update(article), sourceVersion))
    }

    private fun persist(
        actor: String,
        action: HelpRevisionAction,
        previous: HelpArticle,
        next: HelpArticle,
        sourceVersion: Long? = null,
    ): HelpArticle {
        val saved = repository.save(next.copy(updatedBy = actor, updatedAt = Instant.now()))
        if (!revisions.existsByArticleId(previous.id)) {
            revisions.insert(snapshot(previous, HelpRevisionAction.BASELINE))
        }
        append(actor, action, previous, saved, sourceVersion)
        return saved
    }

    private fun append(actor: String, action: HelpRevisionAction, before: HelpArticle?, after: HelpArticle, sourceVersion: Long? = null) {
        revisions.insert(snapshot(after, action))
        audit.record(
            AdminAuditLog(
                actorUserId = actor,
                action = AdminAuditAction.valueOf("HELP_ARTICLE_${action.name}"),
                targetResource = after.id,
                before = before?.let { AdminAuditSnapshot(helpArticleId = it.id, helpVersion = it.version) },
                after = AdminAuditSnapshot(helpArticleId = after.id, helpVersion = after.version, helpSourceVersion = sourceVersion),
            ),
        )
    }

    private fun snapshot(article: HelpArticle, action: HelpRevisionAction): HelpArticleRevision {
        val version = checkNotNull(article.version)
        return HelpArticleRevision(
            "${article.id}:$version",
            article.id,
            version,
            action,
            article.updatedBy,
            article.updatedAt,
            article.working,
        )
    }

    private fun status(article: HelpArticle): HelpArticleStatus = when {
        article.deletedAt != null -> HelpArticleStatus.DELETED
        article.published != null && article.working == article.published.content -> HelpArticleStatus.PUBLISHED
        article.published != null -> HelpArticleStatus.UNPUBLISHED_CHANGES
        article.withdrawn ?: (article.lastRevision > 0) -> HelpArticleStatus.WITHDRAWN
        else -> HelpArticleStatus.DRAFT
    }

    private fun detail(article: HelpArticle) = HelpArticleAdminDetail(
        article.id, status(article), checkNotNull(article.version), article.working,
        article.published?.let { HelpArticlePublicationInfo(it.revision, it.publishedAt, it.publishedBy, it.historyVersion) },
        article.deletedBy, article.deletedAt, article.updatedBy, article.updatedAt,
    )

    private fun content(
        title: String,
        aliases: List<String?>,
        markdown: String,
        categoryId: String,
        pageKeys: List<String>,
        sortOrder: Int,
    ): HelpArticleContent {
        if (title.isBlank() || title.length > 120) invalid("问题标题须为 1 至 120 个字符")
        if (aliases.size > 10) invalid("常用问法最多填写 10 条")
        val normalizedAliases = aliases.map {
            if (it.isNullOrBlank() || it.length > 120) invalid("每条常用问法须为 1 至 120 个字符")
            it.trim()
        }
        if (markdown.length > 50_000) invalid("Markdown 正文最多 50000 个字符")
        if (pageKeys.size > PAGES.size || pageKeys.any { key -> PAGES.none { it.key == key } }) invalid("包含未知的关联页面")
        if (categoryId != HELP_UNCATEGORIZED) {
            val catalog = catalog()
            category(catalog, categoryId)
            // 分类分配与删除争用同一文档，防止并发编辑重新挂回已删除的分类。
            categories.save(catalog)
        }
        return HelpArticleContent(title.trim(), normalizedAliases, markdown, categoryId, pageKeys.distinct().sorted(), sortOrder)
    }

    private fun requireWrite(actor: String) = authorization.requirePermission(actor, AdminPermission.HELP_CENTER_WRITE)

    private fun find(id: String): HelpArticle = repository.findById(id).orElse(null) ?: notFound()

    private fun <T : Any> atomic(actor: String, write: () -> T): T {
        requireWrite(actor)
        try {
            return checkNotNull(transaction.execute { write() })
        } catch (error: RuntimeException) {
            if (error is OptimisticLockingFailureException || generateSequence<Throwable>(error) { it.cause }
                    .filterIsInstance<MongoException>().any { it.code == 112 || it.hasErrorLabel("TransientTransactionError") }
            ) {
                versionConflict()
            }
            throw error
        }
    }

    private fun notFound(): Nothing = throw HelpArticleApiException(HttpStatus.NOT_FOUND, "help_article_not_found", "帮助文章不存在或已下线")

    private fun invalid(message: String): Nothing =
        throw HelpArticleApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    private fun versionConflict(): Nothing = conflict("version_conflict", "帮助内容已被其他人修改，请重新加载")

    private fun conflict(code: String, message: String): Nothing = throw HelpArticleApiException(HttpStatus.CONFLICT, code, message)

    companion object {
        private val SLUG = Regex("[a-z0-9][a-z0-9-]{0,46}[a-z0-9]")
        private val UNCATEGORIZED = HelpCategory(HELP_UNCATEGORIZED, "未分类")
        private val PAGES = listOf(
            HelpPageOption("star", "星石识别"),
            HelpPageOption("battle-images", "配队与操作图"),
            HelpPageOption("inventory", "库存"),
            HelpPageOption("operator", "密探名册"),
            HelpPageOption("recruitment", "招募档案"),
        )
    }
}

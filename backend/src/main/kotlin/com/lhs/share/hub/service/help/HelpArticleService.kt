package com.lhs.share.hub.service.help

import com.lhs.share.hub.controller.help.request.HelpArticleCreateRequest
import com.lhs.share.hub.controller.help.request.HelpArticleDraftRequest
import com.lhs.share.hub.controller.help.response.HelpArticleAdminDetail
import com.lhs.share.hub.controller.help.response.HelpArticleAdminItem
import com.lhs.share.hub.controller.help.response.HelpArticlePublicDetail
import com.lhs.share.hub.controller.help.response.HelpArticlePublicItem
import com.lhs.share.hub.controller.help.response.HelpArticlePublicationInfo
import com.lhs.share.hub.controller.help.response.HelpArticleStatus
import com.lhs.share.hub.repository.HelpArticleRepository
import com.lhs.share.hub.repository.entity.HelpArticle
import com.lhs.share.hub.repository.entity.HelpArticleContent
import com.lhs.share.hub.repository.entity.HelpArticlePublication
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import org.springframework.dao.DuplicateKeyException
import org.springframework.dao.OptimisticLockingFailureException
import org.springframework.data.domain.Sort
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.time.Instant

class HelpArticleApiException(
    val status: HttpStatus,
    val code: String,
    override val message: String,
) : RuntimeException(message)

@Service
class HelpArticleService(
    private val repository: HelpArticleRepository,
    private val authorization: AdminAuthorizationService,
) {
    fun publicArticles(): List<HelpArticlePublicItem> = repository.findByPublishedIsNotNullOrderByIdAsc().map { article ->
        val published = requireNotNull(article.published)
        HelpArticlePublicItem(article.id, published.content.title, published.content.aliases, published.revision, published.publishedAt)
    }

    fun publicArticle(id: String): HelpArticlePublicDetail {
        val published = find(id).published ?: notFound()
        return HelpArticlePublicDetail(
            id,
            published.content.title,
            published.content.markdown,
            "/help/$id",
            published.revision,
            published.publishedAt,
        )
    }

    fun adminArticles(actor: String): List<HelpArticleAdminItem> {
        requireWrite(actor)
        return repository.findAll(Sort.by("id")).map { HelpArticleAdminItem(it.id, it.working.title, status(it)) }
    }

    fun adminArticle(actor: String, id: String): HelpArticleAdminDetail {
        requireWrite(actor)
        return detail(find(id))
    }

    fun create(actor: String, request: HelpArticleCreateRequest): HelpArticleAdminDetail {
        requireWrite(actor)
        if (!SLUG.matches(request.id)) invalid("文章 ID 须为 2 至 48 个小写英文字母、数字或连字符，首尾须为字母或数字")
        val working = content(request.title, request.aliases, request.markdown)
        val saved = try {
            repository.insert(HelpArticle(id = request.id, working = working))
        } catch (_: DuplicateKeyException) {
            throw HelpArticleApiException(HttpStatus.CONFLICT, "help_article_id_conflict", "这个文章 ID 已被使用")
        }
        return detail(saved)
    }

    fun saveDraft(actor: String, id: String, request: HelpArticleDraftRequest): HelpArticleAdminDetail {
        val article = forUpdate(actor, id, request.expectedVersion)
        return save(article.copy(working = content(request.title, request.aliases, request.markdown)))
    }

    fun publish(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail {
        val article = forUpdate(actor, id, expectedVersion)
        if (article.working.markdown.isBlank()) invalid("发布前请填写 Markdown 正文")
        val revision = article.lastRevision + 1
        val published = HelpArticlePublication(article.working, revision, Instant.now(), actor)
        return save(article.copy(published = published, lastRevision = revision))
    }

    fun withdraw(actor: String, id: String, expectedVersion: Long?): HelpArticleAdminDetail {
        val article = forUpdate(actor, id, expectedVersion)
        if (article.published == null) {
            throw HelpArticleApiException(HttpStatus.CONFLICT, "help_article_not_published", "当前文章没有可撤下的公开版本")
        }
        return save(article.copy(published = null))
    }

    private fun requireWrite(actor: String) = authorization.requirePermission(actor, AdminPermission.HELP_CENTER_WRITE)

    private fun find(id: String): HelpArticle = repository.findById(id).orElse(null) ?: notFound()

    private fun forUpdate(actor: String, id: String, expectedVersion: Long?): HelpArticle {
        requireWrite(actor)
        if (expectedVersion == null || expectedVersion < 0) invalid("请提供有效的文章版本")
        val article = find(id)
        if (article.version != expectedVersion) versionConflict()
        return article
    }

    private fun save(article: HelpArticle): HelpArticleAdminDetail = try {
        detail(repository.save(article))
    } catch (_: OptimisticLockingFailureException) {
        versionConflict()
    }

    private fun status(article: HelpArticle): HelpArticleStatus = when {
        article.published != null && article.working == article.published.content -> HelpArticleStatus.PUBLISHED
        article.published != null -> HelpArticleStatus.UNPUBLISHED_CHANGES
        article.lastRevision > 0 -> HelpArticleStatus.WITHDRAWN
        else -> HelpArticleStatus.DRAFT
    }

    private fun detail(article: HelpArticle) = HelpArticleAdminDetail(
        article.id,
        status(article),
        checkNotNull(article.version),
        article.working,
        article.published?.let { HelpArticlePublicationInfo(it.revision, it.publishedAt, it.publishedBy) },
    )

    private fun content(title: String, aliases: List<String?>, markdown: String): HelpArticleContent {
        if (title.isBlank() || title.length > 120) invalid("问题标题须为 1 至 120 个字符")
        if (aliases.size > 10) invalid("常用问法最多填写 10 条")
        val normalizedAliases = aliases.map {
            if (it.isNullOrBlank() || it.length > 120) invalid("每条常用问法须为 1 至 120 个字符")
            it.trim()
        }
        if (markdown.length > 50_000) invalid("Markdown 正文最多 50000 个字符")
        return HelpArticleContent(title.trim(), normalizedAliases, markdown)
    }

    private fun notFound(): Nothing =
        throw HelpArticleApiException(HttpStatus.NOT_FOUND, "help_article_not_found", "帮助文章不存在或已下线")

    private fun invalid(message: String): Nothing =
        throw HelpArticleApiException(HttpStatus.UNPROCESSABLE_ENTITY, "schema_validation_failed", message)

    private fun versionConflict(): Nothing =
        throw HelpArticleApiException(HttpStatus.CONFLICT, "version_conflict", "文章已被其他人修改，请重新加载")

    companion object {
        private val SLUG = Regex("[a-z0-9][a-z0-9-]{0,46}[a-z0-9]")
    }
}

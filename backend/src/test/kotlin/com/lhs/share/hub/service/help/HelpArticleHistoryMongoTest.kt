package com.lhs.share.hub.service.help

import com.lhs.share.controller.response.ApiResultException
import com.lhs.share.hub.controller.help.AdminHelpArticleController
import com.lhs.share.hub.controller.help.HelpArticleController
import com.lhs.share.hub.controller.help.request.HelpArticleCreateRequest
import com.lhs.share.hub.controller.help.request.HelpArticleDraftRequest
import com.lhs.share.hub.controller.help.response.HelpArticleStatus
import com.lhs.share.hub.repository.AdminAuditLogRepository
import com.lhs.share.hub.repository.HelpArticleRepository
import com.lhs.share.hub.repository.HelpArticleRevisionRepository
import com.lhs.share.hub.repository.HelpCategoryCatalogRepository
import com.lhs.share.hub.repository.entity.AdminAuditLog
import com.lhs.share.hub.repository.entity.HELP_UNCATEGORIZED
import com.lhs.share.hub.repository.entity.HelpArticle
import com.lhs.share.hub.repository.entity.HelpArticleContent
import com.lhs.share.hub.repository.entity.HelpArticleRevision
import com.lhs.share.hub.repository.entity.HelpCategoryCatalog
import com.lhs.share.hub.repository.entity.HelpRevisionAction
import com.lhs.share.hub.service.admin.AdminAuditService
import com.lhs.share.hub.service.admin.AdminAuthorizationService
import com.lhs.share.hub.service.admin.AdminPermission
import com.lhs.share.testinfra.TestMongo
import io.mockk.every
import io.mockk.mockk
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertThrows
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Tag
import org.junit.jupiter.api.Test
import org.springframework.data.mongodb.MongoTransactionManager
import org.springframework.data.mongodb.core.MongoTemplate
import org.springframework.data.mongodb.core.SimpleMongoClientDatabaseFactory
import org.springframework.data.mongodb.repository.support.MongoRepositoryFactory
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.transaction.support.TransactionTemplate

@Tag("integration")
class HelpArticleHistoryMongoTest {
    private val database = TestMongo.database("help")
    private val client = TestMongo.client()
    private val mongo = MongoTemplate(SimpleMongoClientDatabaseFactory(client, database))
    private val factory = MongoRepositoryFactory(mongo)
    private val articles = factory.getRepository(HelpArticleRepository::class.java)
    private val revisions = factory.getRepository(HelpArticleRevisionRepository::class.java)
    private val categories = factory.getRepository(HelpCategoryCatalogRepository::class.java)
    private val auditLogs = factory.getRepository(AdminAuditLogRepository::class.java)
    private val auth = mockk<AdminAuthorizationService>()
    private val audit = AdminAuditService(auditLogs, auth)
    private val transaction = TransactionTemplate(MongoTransactionManager(mongo.mongoDatabaseFactory))
    private val service = service(audit)
    private val request = HelpArticleCreateRequest("star-help", "识别星石", "原始正文", listOf("截图方式"), pageKeys = listOf("star"))
    private val actor = "editor"

    @BeforeEach
    fun setup() {
        listOf(HelpArticle::class.java, HelpArticleRevision::class.java, AdminAuditLog::class.java, HelpCategoryCatalog::class.java)
            .forEach { mongo.createCollection(it) }
        every { auth.requirePermission(actor, AdminPermission.HELP_CENTER_WRITE) } returns Unit
        every { auth.requirePermission("reader", AdminPermission.HELP_CENTER_WRITE) } throws ApiResultException(403, "权限不足")
    }

    @AfterEach
    fun close() {
        client.close()
    }

    @Test
    fun `write endpoints require help permission and do not create history or audit`() {
        val helper = mockk<com.lhs.share.config.security.AuthenticationHelper>()
        every { helper.requireUserId() } returns "reader"
        val mvc = MockMvcBuilders.standaloneSetup(AdminHelpArticleController(service, helper))
            .setControllerAdvice(com.lhs.share.handler.HelpArticleExceptionHandler())
            .build()
        mvc.perform(
            post("/v1/admin/help/articles").contentType("application/json").content(
                """{"id":"star-help","title":"星石","markdown":"说明"}""",
            ),
        ).andExpect(status().isForbidden)
        assertFalse(articles.existsById(request.id))
        assertEquals(0L, revisions.count())
        assertEquals(0L, auditLogs.count())
    }

    @Test
    fun `history appends and restoring an older draft preserves the published snapshot`() {
        val first = service.create(actor, request)
        val old = service.historyVersion(actor, request.id, first.version)
        val new = service.saveDraft(actor, request.id, draft(first.version, "发布这一版"))
        val published = service.publish(actor, request.id, new.version)
        val restored = service.restoreHistory(actor, request.id, published.version, first.version)
        assertEquals("原始正文", restored.working.markdown)
        assertEquals("发布这一版", service.publicArticle(request.id).markdown)
        assertEquals(old, service.historyVersion(actor, request.id, first.version))
        val page = service.history(actor, request.id, 1, 2)
        assertTrue(page.hasNext)
        assertEquals(4L, page.total)
        assertEquals(listOf(HelpRevisionAction.HISTORY_RESTORED, HelpRevisionAction.PUBLISHED), page.data.map { it.action })
        assertEquals(4L, auditLogs.count())
    }

    @Test
    fun `deleting a publication hides every public query and restoring requires publishing again`() {
        val first = service.create(actor, request)
        val published = service.publish(actor, request.id, first.version)
        assertEquals(request.id, service.searchPublic("截图").single().id)
        assertEquals(request.id, service.publicForPage("star").single().id)
        val deleted = service.delete(actor, request.id, published.version)
        val mvc = MockMvcBuilders.standaloneSetup(HelpArticleController(service))
            .setControllerAdvice(com.lhs.share.handler.HelpArticleExceptionHandler())
            .build()
        mvc.perform(get("/v1/help/articles/{id}", request.id)).andExpect(status().isNotFound)
        assertTrue(service.publicArticles().isEmpty())
        assertTrue(service.publicForPage("star").isEmpty())
        assertTrue(service.searchPublic("截图").isEmpty())
        val restored = service.restore(actor, request.id, deleted.version)
        assertEquals(HelpArticleStatus.DRAFT, restored.status)
        assertTrue(service.publicArticles().isEmpty())
        service.publish(actor, request.id, restored.version)
        assertEquals(2L, service.publicArticle(request.id).revision)
    }

    @Test
    fun `audit failure rolls back article change history and audit including the old document baseline`() {
        val legacy = articles.insert(HelpArticle(id = request.id, working = HelpArticleContent("旧标题", emptyList(), "旧正文")))
        val failingAudit = mockk<AdminAuditService>()
        every { failingAudit.record(any()) } answers {
            audit.record(firstArg())
            error("模拟审计故障")
        }
        assertThrows(IllegalStateException::class.java) {
            service(failingAudit).saveDraft(actor, request.id, draft(checkNotNull(legacy.version), "修改"))
        }
        assertEquals(legacy, articles.findById(request.id).orElseThrow())
        assertEquals(0L, revisions.count())
        assertEquals(0L, auditLogs.count())
    }

    @Test
    fun `draft accepts unsupported markup but publication reports source lines and writes nothing`() {
        val draft = service.create(actor, request.copy(markdown = "# 标题\n\n|甲|乙|\n|---|---|\n\n```js\ncode\n```\n\n文字 <b>原始</b>"))
        val failure = assertThrows(HelpArticleApiException::class.java) { service.publish(actor, request.id, draft.version) }
        assertEquals("help_markdown_unsupported", failure.code)
        assertEquals(listOf(6, 10), failure.lines)
        assertEquals(1L, revisions.count())
        assertEquals(1L, auditLogs.count())
        assertTrue(service.publicArticles().isEmpty())
    }

    @Test
    fun `category deletion moves the public and draft metadata and preserves their independent content`() {
        val category = service.createCategory(actor, "星石").first()
        val draft = service.create(actor, request.copy(categoryId = category.id))
        val published = service.publish(actor, request.id, draft.version)
        service.saveDraft(actor, request.id, draft(published.version, "新的草稿", listOf("inventory")))
        assertEquals(listOf("star"), service.publicArticle(request.id).pageKeys)
        service.deleteCategory(actor, category.id)
        assertEquals(HELP_UNCATEGORIZED, service.publicArticle(request.id).categoryId)
        assertEquals("原始正文", service.publicArticle(request.id).markdown)
        val edited = service.adminArticle(actor, request.id)
        assertEquals(HELP_UNCATEGORIZED, edited.working.categoryId)
        assertEquals(listOf("inventory"), edited.working.pageKeys)
        assertEquals("新的草稿", edited.working.markdown)
        assertEquals(category.id, service.historyVersion(actor, request.id, draft.version).content.categoryId)
    }

    private fun draft(version: Long, markdown: String, keys: List<String>? = null) =
        HelpArticleDraftRequest(request.title, markdown, request.aliases, version, pageKeys = keys)

    private fun service(audit: AdminAuditService) = HelpArticleService(articles, revisions, categories, auth, audit, transaction)
}

package com.lhs.share.hub.service.consent

import com.fasterxml.jackson.databind.ObjectMapper
import com.lhs.share.hub.controller.consent.DocumentController
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.assertThrows
import org.springframework.mock.web.MockHttpServletRequest
import java.nio.file.Files
import java.nio.file.Path
import java.time.Instant

internal fun documents(
    start: String = "2025-01-01T00:00:00Z",
    content: String = "告知中包含 <script>unsafe()</script> 等普通文本。",
    approved: Boolean = true,
    future: String = "2100-01-01T00:00:00Z",
): ByteArray {
    val date = "2024-02-01T00:00:00Z"
    fun row(kind: String, id: String, generation: Int, effective: String) = buildMap<String, Any> {
        put("kind", kind)
        put("id", id)
        put("generation", generation)
        put("effective_at", effective)
        put("published_at", date)
        put("summary", "版本 $id 的摘要")
        put("text", content)
        put("sha256", digest(content.toByteArray()))
        if (kind == "P") put("purposes", mapOf("sharing" to 1, "tools" to generation, "feedbackDevice" to 1))
    }
    return ObjectMapper().writeValueAsBytes(
        mapOf(
            "approved" to approved, "contact" to "support@example.com", "site" to "example", "required_at" to start,
            "documents" to listOf(
                row("S", "one", 1, date), row("P", "privacy", 1, date),
                row("S", "fixed", 1, "2024-12-01T00:00:00Z"),
                row("P", "tools", 2, future), row("S", "next", 2, "2101-01-01T00:00:00Z"),
            ),
        ),
    )
}

class DocumentCatalogTest {
    @Test
    fun `contact accepts email or explicit group only`() {
        val source = documents().decodeToString()
        fun parse(contact: String) = DocumentCatalog.parse(source.replace("support@example.com", contact).toByteArray())
        for (contact in listOf("support@example.com", "qq-group:123456789")) {
            val catalog = parse(contact)
            assertEquals(contact, catalog.index().contact)
            val html = requireNotNull(DocumentController(catalog).read("S", null, MockHttpServletRequest()).body)
            assertTrue(html.contains(contact.removePrefix("qq-group:")))
            assertEquals('@' in contact, html.contains("mailto:"))
        }
        for (invalid in listOf("123456789", "qq-group:00000", "qq-group:1234", "qq-group:123456789012", "qq-group:12345<")) {
            assertThrows<IllegalArgumentException> { parse(invalid) }
        }
    }


    @Test
    fun `sealed bundles reject draft summaries and stray fields even with a valid content digest`() {
        val source = documents().decodeToString()
        val invalid = listOf(
            source.replace("版本 fixed 的摘要", "待补充"),
            source.replaceFirst("\"approved\":true", "\"approved\":true,\"extra\":1"),
            source.replaceFirst("\"kind\":\"S\"", "\"kind\":\"S\",\"extra\":1"),
            source.replace("\"id\":\"fixed\"", "\"id\":\"ONE\""),
        )
        invalid.forEach { assertThrows<IllegalArgumentException> { DocumentCatalog.parse(it.toByteArray()) } }
    }

    @Test
    fun `independent versions do not turn a correction or purpose change into general acceptance`() {
        val catalog = DocumentCatalog.parse(documents())
        val before = catalog.index(Instant.parse("2024-12-10T00:00:00Z"))
        assertFalse(before.enforcementActive)
        assertEquals("fixed", before.terms.id)
        assertEquals(1L, before.terms.generation)
        assertEquals("next", before.upcoming?.id)
        val notice = catalog.index(Instant.parse("2100-01-01T00:00:00Z"))
        assertTrue(notice.enforcementActive)
        assertEquals(before.terms, notice.terms)
        assertEquals(2L, notice.privacy.purposes["tools"])
        assertEquals(1L, notice.privacy.purposes["sharing"])
        assertEquals(2L, catalog.index(Instant.parse("2101-01-01T00:00:00Z")).terms.generation)
        assertThrows<ConsentException> { catalog.document("S", "missing") }
    }

    @Test
    fun `controlled instances require an approved pinned bundle with no drafts or silent fallback`() {
        val dir = Files.createTempDirectory(Path.of("build"), "doc-catalog-")
        val bytes = documents()
        val hash = digest(bytes)
        val file = dir.resolve("$hash.json")
        try {
            assertFalse(DocumentCatalog.fromPath(dir, null, false).enabled)
            assertThrows<IllegalArgumentException> { DocumentCatalog.fromPath(dir, null, true) }
            assertThrows<IllegalArgumentException> { DocumentCatalog.fromPath(dir, "../invalid", false) }
            assertThrows<IllegalArgumentException> { DocumentCatalog.parse(documents(approved = false)) }
            assertThrows<IllegalArgumentException> { DocumentCatalog.parse(documents(content = "【待填姓名】")) }
            Files.write(file, bytes)
            assertTrue(DocumentCatalog.fromPath(dir, hash, true).enabled)
            Files.writeString(file, "{}")
            assertThrows<IllegalArgumentException> { DocumentCatalog.fromPath(dir, hash, true) }
        } finally {
            Files.deleteIfExists(file)
            Files.delete(dir)
        }
    }
}

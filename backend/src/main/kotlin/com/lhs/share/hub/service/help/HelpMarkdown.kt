package com.lhs.share.hub.service.help

import org.commonmark.ext.gfm.tables.TableBlock
import org.commonmark.ext.gfm.tables.TablesExtension
import org.commonmark.node.FencedCodeBlock
import org.commonmark.node.HtmlBlock
import org.commonmark.node.HtmlInline
import org.commonmark.node.Image
import org.commonmark.node.IndentedCodeBlock
import org.commonmark.node.Node
import org.commonmark.parser.IncludeSourceSpans
import org.commonmark.parser.Parser
import org.springframework.http.HttpStatus
import java.net.URI

internal object HelpMarkdown {
    private val parser = Parser.builder()
        .extensions(listOf(TablesExtension.create()))
        .includeSourceSpans(IncludeSourceSpans.BLOCKS_AND_INLINES)
        .build()

    fun validate(markdown: String) {
        val issues = sortedMapOf<Int, MutableSet<String>>()
        val remaining = ArrayDeque<Node>().apply { add(parser.parse(markdown)) }
        while (remaining.isNotEmpty()) {
            val node = remaining.removeLast()
            val reason = when (node) {
                is TableBlock -> "表格"
                is FencedCodeBlock, is IndentedCodeBlock -> "代码块"
                is HtmlBlock, is HtmlInline -> "原始 HTML"
                is Image -> if (isAbsoluteImageUrl(node.destination)) null else "图片须使用完整公开网址"
                else -> null
            }
            if (reason != null) {
                val line = (node.sourceSpans.firstOrNull()?.lineIndex ?: 0) + 1
                issues.getOrPut(line) { linkedSetOf() }.add(reason)
            }
            generateSequence(node.lastChild) { it.previous }.forEach(remaining::addLast)
        }
        if (issues.isNotEmpty()) {
            val summary = issues.entries.take(12).joinToString("、") { (line, kinds) -> "第 ${line} 行（${kinds.joinToString("、")}）" }
            throw HelpArticleApiException(
                HttpStatus.UNPROCESSABLE_ENTITY,
                "help_markdown_unsupported",
                "发布前请修正 $summary" + if (issues.size > 12) "，共 ${issues.size} 行" else "",
                issues.keys.toList(),
            )
        }
    }

    private fun isAbsoluteImageUrl(value: String): Boolean {
        val url = runCatching { URI(value) }.getOrNull() ?: return false
        return (url.scheme.equals("https", true) || url.scheme.equals("http", true)) && url.host != null && url.userInfo == null
    }
}

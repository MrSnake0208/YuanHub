package com.lhs.share.hub.controller.consent

import com.lhs.share.controller.response.ApiResult.Companion.success
import com.lhs.share.hub.service.consent.DocumentCatalog
import com.lhs.share.hub.service.consent.missing
import jakarta.servlet.http.HttpServletRequest
import org.springframework.http.CacheControl
import org.springframework.http.MediaType
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.util.HtmlUtils
import java.time.Instant

/** Independent, anonymous reading route. Never boot the SPA or include third-party assets. */
@RestController
class DocumentController(private val catalog: DocumentCatalog) {
    @GetMapping("/v1/public/documents", produces = [MediaType.APPLICATION_JSON_VALUE])
    fun index(request: HttpServletRequest): ResponseEntity<*> {
        if (request.queryString != null) missing()
        val result = if (catalog.enabled) success(catalog.index()) else success(mapOf("enabled" to false))
        return ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(result)
    }

    @GetMapping("/v1/public/documents/{kind}/versions/{id}", produces = [MediaType.APPLICATION_JSON_VALUE])
    fun version(@PathVariable kind: String, @PathVariable id: String, request: HttpServletRequest) =
        if (request.queryString != null) missing() else
            ResponseEntity.ok().cacheControl(CacheControl.noStore()).body(success(catalog.document(kind, id)))

    @GetMapping("/documents/{kind:S|P}", "/documents/{kind:S|P}/versions/{id}", produces = ["text/html;charset=UTF-8"])
    fun read(@PathVariable kind: String, @PathVariable(required = false) id: String?, request: HttpServletRequest): ResponseEntity<String> {
        if (request.queryString != null) missing()
        val now = Instant.now()
        val document = catalog.document(kind, id, now)
        val index = catalog.index(now)
        val meta = document.version
        val title = if (kind == "S") "用户服务协议" else "隐私政策"
        val current = if (kind == "S") index.terms else index.privacy
        val label = when {
            meta.withdrawnAt?.let { it <= now } == true -> "已撤回"
            current.id == meta.id -> "当前生效"
            meta.effectiveAt > now -> "即将生效"
            else -> "历史版本"
        }
        val history = index.history.filter { it.kind == kind }.joinToString("　") {
            """<a href="/documents/$kind/versions/${it.id}">${it.id}</a>"""
        }
        val body = document.text.lineSequence().joinToString("\n") { line ->
            val escaped = HtmlUtils.htmlEscape(line.removePrefix("## ").removePrefix("# "), "UTF-8")
            when {
                line.startsWith("# ") || line.startsWith("## ") -> "<h2>$escaped</h2>"
                line.isBlank() -> ""
                else -> "<p>$escaped</p>"
            }
        }
        val contact = if (index.contact.startsWith("qq-group:")) {
            val group = index.contact.removePrefix("qq-group:")
            "QQ 群 $group，入群后请私聊管理员。请勿在群里公开账号资料。"
        } else {
            """<a href="mailto:${index.contact}">${index.contact}</a>"""
        }
        val html = """<!doctype html><html lang="zh-CN"><head><meta charset="utf-8">
            <meta name="viewport" content="width=device-width,initial-scale=1">
            <title>$title · YuanHub</title>
            <style>body{max-width:44rem;margin:auto;padding:1.25rem;color:#493b2c;background:#fffdf6;
            font:1rem/1.8 system-ui,sans-serif;overflow-wrap:anywhere}h1,h2{line-height:1.4}h2{font-size:1.25rem;margin-top:1.6em}
            a{color:#79431f;text-underline-offset:.2em}aside{padding:1em;background:#f6edd0}nav a{display:inline-block;padding:.45em}</style></head>
            <body><nav><a href="/documents/S">用户服务协议</a><a href="/documents/P">隐私政策</a></nav>
            <main><h1>$title</h1><aside>$label · ${meta.id} · 生效时间 ${meta.effectiveAt}<br>${HtmlUtils.htmlEscape(meta.summary, "UTF-8")}</aside>
            <p>联系站务　$contact</p>$body
            <h2>全部版本</h2><nav>$history</nav></main></body></html>"""
        return ResponseEntity.ok().cacheControl(CacheControl.noStore())
            .header("Referrer-Policy", "no-referrer").header("X-Content-Type-Options", "nosniff")
            .header("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'")
            .body(html)
    }
}

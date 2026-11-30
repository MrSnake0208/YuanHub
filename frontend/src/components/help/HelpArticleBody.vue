<template>
  <DocumentBody class="help-article-body" :tokens="tokens" :resolve-link="resolveHelpLink" />
</template>

<script setup>
import { computed } from 'vue'
import DocumentBody from '@/components/developers/DocumentBody.js'
import { markdownAnchorHash, parseMarkdownDocument } from '@/utils/markdownDocument.js'

const props = defineProps({ markdown: { type: String, required: true } })
const tokens = computed(() => parseMarkdownDocument(props.markdown).tokens)

function resolveHelpLink(href) {
  const value = String(href || '').replace(/&amp;/g, '&').trim()
  if (!value || /[\u0000-\u001f\u007f\\]/u.test(value) || value.startsWith('//')) return null
  if (value.startsWith('#')) {
    const hash = markdownAnchorHash(value)
    return hash ? { href: hash, internal: true } : null
  }
  try {
    if (/^https?:\/\//i.test(value)) return { href: new URL(value).href }
    if (!value.startsWith('/')) return null
    const url = new URL(value, 'https://help.invalid')
    if (url.pathname.startsWith('//')) return null
    return { href: url.pathname + url.search + url.hash, internal: true }
  } catch {
    return null
  }
}
</script>

<style scoped>
.help-article-body { min-width: 0; overflow-wrap: anywhere; }
.help-article-body :deep(a) { color: var(--theme-info-text, var(--brand-blue)); text-underline-offset: 3px; }
.help-article-body :deep(.document-table-scroll table) { width: max-content; min-width: 100%; }
.help-article-body :deep(:is(td, th)) { max-width: 24rem; }
</style>

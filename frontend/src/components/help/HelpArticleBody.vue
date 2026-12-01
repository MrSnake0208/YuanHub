<template>
  <DocumentBody class="help-article-body" :class="{ 'help-qq-body': qq }" :tokens="tokens" :resolve-link="resolveHelpLink" :resolve-image="resolveHelpImage"
    :on-open-image="zoom ? image => $emit('open-image', image) : undefined" :anchor-headings="!embedded" :qq="qq" />
</template>

<script setup>
import { computed } from 'vue'
import DocumentBody from '@/components/developers/DocumentBody.js'
import { resolveHelpImage } from '@/utils/helpImageUrl.js'
import { markdownAnchorHash, parseMarkdownDocument } from '@/utils/markdownDocument.js'

const props = defineProps({ markdown: { type: String, required: true }, zoom: Boolean, embedded: Boolean, qq: Boolean })
defineEmits(['open-image'])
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
.help-article-body :deep(img) { display: inline-block; max-width: 100%; height: auto; border-radius: 8px; vertical-align: middle; }
.help-article-body :deep(.help-image-button) { display: inline-block; max-width: 100%; border: 0; padding: 0; background: transparent; cursor: zoom-in; vertical-align: middle; }
.help-article-body :deep(a) { color: var(--theme-info-text, var(--brand-blue)); text-underline-offset: 3px; }
.help-article-body :deep(.document-table-scroll table) { width: max-content; min-width: 100%; }
.help-article-body :deep(:is(td, th)) { max-width: 24rem; }
.help-qq-body :deep(h2) { font-size: 17px; }
.help-qq-body :deep(h3) { font-size: 15px; }
.help-qq-body :deep(p) { margin-block: 6px; }
</style>

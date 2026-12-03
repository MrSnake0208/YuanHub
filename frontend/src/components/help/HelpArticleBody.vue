<template>
  <DocumentBody class="help-article-body" :class="{ 'help-qq-body': qqDraft }" :tokens="tokens" :resolve-link="resolveHelpLink" :resolve-image="resolveHelpImage"
    :on-open-image="zoom ? preview => $emit('open-image', preview) : undefined" :anchor-headings="!embedded" :qq-issues="qqDraft?.byToken">
    <template #qq-unsupported="{ issue }">
      <span class="qq-unsupported" :class="{ 'qq-unsupported--inline': issue.token.block === false }">
        {{ qqIssueLines(issue) }}包含{{ issue.label }}。QQ 不会显示这段内容，请在发布前改写。
      </span>
    </template>
  </DocumentBody>
</template>

<script setup>
import { computed } from 'vue'
import DocumentBody from '@/components/developers/DocumentBody.js'
import { resolveHelpImage } from '@/utils/helpImageUrl.js'
import { qqIssueLines } from '@/utils/helpQqMarkdown.js'
import { markdownAnchorHash, parseMarkdownDocument } from '@/utils/markdownDocument.js'

const props = defineProps({ markdown: { type: String, required: true }, zoom: Boolean, embedded: Boolean, qqDraft: Object })
defineEmits(['open-image'])
const tokens = computed(() => props.qqDraft?.tokens ?? parseMarkdownDocument(props.markdown).tokens)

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
.qq-unsupported {
  display: block;
  margin-block: 8px;
  padding: 8px 10px;
  border: 1px solid var(--theme-danger-line, var(--line));
  border-inline-start: 3px solid var(--theme-danger-text, var(--rouge));
  border-radius: 6px;
  background: var(--theme-danger-wash, var(--cream));
  color: var(--theme-danger-text, var(--rouge));
  font-size: 13px;
  line-height: 1.5;
}
.qq-unsupported--inline {
  display: inline;
  padding: 0 4px;
  margin-inline: 2px;
  border-inline-start-width: 1px;
}
</style>

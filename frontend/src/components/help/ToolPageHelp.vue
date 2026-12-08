<template>
  <div class="tool-page-help" :aria-busy="loading">
    <p v-if="loading" role="status">正在读取帮助…</p>
    <template v-else>
      <div v-if="error" class="tool-help-error" role="alert">
        <span>暂时无法读取帮助文章。</span><button class="tool-help-toggle touch-target" type="button" @click="load">重试</button>
      </div>
      <slot v-else-if="!articles.length">
        <p>这一页还没有帮助文章。 <RouterLink class="tool-help-link" to="/help">去帮助中心</RouterLink></p>
      </slot>
      <article v-else-if="articles.length === 1">
        <header class="tool-help-head">
          <h2>{{ articles[0].title }}</h2>
          <RouterLink class="tool-help-link" :to="articleLink(articles[0])">完整版 <ExternalLink :size="12" aria-hidden="true" /></RouterLink>
        </header>
        <div :id="bodyId" class="tool-help-body" :class="{ 'is-collapsed': long && !expanded }" :inert="long && !expanded">
          <div ref="singleBody"><HelpArticleBody :markdown="articles[0].markdown" embedded /></div>
        </div>
        <button v-if="long" class="tool-help-toggle touch-target" type="button" :aria-expanded="expanded" :aria-controls="bodyId"
          @click="expanded = !expanded">
          {{ expanded ? '收起正文' : '展开全文' }} <ChevronDown :size="14" aria-hidden="true" :class="{ up: expanded }" />
        </button>
      </article>
      <ul v-else class="tool-help-list">
        <li v-for="article in articles" :key="article.id">
          <div class="tool-help-row">
            <button class="tool-help-item-toggle" type="button" :aria-expanded="selected === article.id"
              :aria-controls="bodyId + '-' + article.id" @click="selected = selected === article.id ? null : article.id">
              <span><strong>{{ article.title }}</strong><small v-if="article.summary">{{ article.summary }}</small></span>
              <ChevronDown :size="15" aria-hidden="true" :class="{ up: selected === article.id }" />
            </button>
            <RouterLink class="tool-help-link touch-target" :to="articleLink(article)">完整版 <ExternalLink :size="12" aria-hidden="true" /></RouterLink>
          </div>
          <div :id="bodyId + '-' + article.id" v-show="selected === article.id">
            <HelpArticleBody v-if="selected === article.id" :markdown="article.markdown" embedded />
          </div>
        </li>
      </ul>
    </template>
  </div>
</template>

<script setup>
import { ref, useId, watch } from 'vue'
import { ChevronDown, ExternalLink } from '@lucide/vue'
import { listPageHelpArticles } from '@/api/helpArticles.js'
import { markdownText, parseMarkdownDocument } from '@/utils/markdownDocument.js'
import HelpArticleBody from './HelpArticleBody.vue'

const props = defineProps({ pageKey: { type: String, required: true } })
const bodyId = useId()
const articles = ref([])
const loading = ref(false)
const error = ref(false)
const expanded = ref(false)
const long = ref(false)
const selected = ref(null)
const singleBody = ref(null)
const articleLink = article => ({ name: 'help-article', params: { id: article.id } })

function firstDescription(tokens) {
  for (const token of tokens) {
    if (token.type === 'paragraph' || token.type === 'text') {
      const text = token.tokens ? markdownText(token.tokens.filter(item => item.type !== 'image')) : token.text
      if (text?.trim()) return text
    }
    if (token.type === 'blockquote' || token.type === 'list') {
      const text = firstDescription(token.tokens || token.items.flatMap(item => item.tokens))
      if (text) return text
    }
  }
  return ''
}

function summary(article) {
  const text = (firstDescription(parseMarkdownDocument(article.markdown).tokens) || article.aliases?.[0] || '')
    .replace(/\s+/g, ' ').trim()
  return text.length > 78 ? text.slice(0, 78) + '…' : text
}

async function load() {
  const pageKey = props.pageKey
  loading.value = true
  error.value = false
  long.value = false
  expanded.value = false
  selected.value = null
  articles.value = []
  try {
    const result = await listPageHelpArticles(pageKey)
    if (pageKey === props.pageKey) articles.value = result.map(item => ({ ...item, summary: result.length > 1 ? summary(item) : '' }))
  } catch {
    if (pageKey === props.pageKey) error.value = true
  } finally {
    if (pageKey === props.pageKey) loading.value = false
  }
}

watch(() => props.pageKey, load, { immediate: true })
watch(singleBody, (element, _, onCleanup) => {
  if (!element) return
  const update = () => { long.value = element.scrollHeight > 220 }
  update()
  if (typeof ResizeObserver === 'undefined') return
  const observer = new ResizeObserver(update)
  observer.observe(element)
  onCleanup(() => observer.disconnect())
}, { flush: 'post' })
</script>

<style scoped>
.tool-page-help { min-width: 0; overflow-wrap: anywhere; }
.tool-help-head, .tool-help-row, .tool-help-error { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.tool-help-head { padding-bottom: 10px; margin-bottom: 10px; border-bottom: 1px solid var(--line); }
.tool-help-head h2 { margin: 0; font: 800 15.5px/1.4 var(--font-b); }
.tool-help-body.is-collapsed { max-height: 220px; overflow: hidden; position: relative; }
.tool-help-body.is-collapsed::after { content: ""; position: absolute; inset: auto 0 0; height: 52px; background: linear-gradient(to bottom, transparent, var(--surface)); pointer-events: none; }
.tool-help-link, .tool-help-toggle { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; color: var(--theme-info-text, var(--brand-blue)); font: 700 13px/1.4 var(--font-b); }
.tool-help-toggle { padding: 4px 0; border: 0; background: transparent; cursor: pointer; min-height: var(--control-h-sm); }
.tool-help-list { margin: 0; padding: 0; list-style: none; }
.tool-help-list li + li { border-top: 1px solid var(--line); }
.tool-help-row { padding: 6px 0; }
.tool-help-item-toggle { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px; border: 0; border-radius: 6px; background: transparent; color: var(--ink); font: inherit; text-align: left; cursor: pointer; }
.tool-help-item-toggle[aria-expanded="true"] { background: var(--cream); }
.tool-help-item-toggle small { display: block; color: var(--ink-60); margin-top: 4px; }
.tool-help-item-toggle svg { flex: none; }
.up { transform: rotate(180deg); }
@media (hover: hover) { .tool-help-item-toggle:hover { background: var(--cream); } }
</style>

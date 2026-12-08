<template>
  <div class="tool-page-help" :aria-busy="loading">
    <p v-if="loading" role="status">正在读取帮助…</p>
    <template v-else>
      <div v-if="error" class="tool-help-error" role="alert">
        <span>暂时无法读取帮助文章。</span><button class="tool-help-toggle touch-target" type="button" @click="load">重试</button>
      </div>

      <!-- 0 篇：不是死胡同，原地搜全部帮助；页面仍可用默认插槽提供自定义帮助内容 -->
      <div v-else-if="!articles.length" class="tool-help-none">
        <slot>
          <p>这一页还没有专门的帮助文章，可以直接搜：</p>
          <label class="tool-help-search">
            <Search :size="17" aria-hidden="true" />
            <span class="sr-only">搜索全部帮助</span>
            <input v-model="query" type="search" placeholder="输入问题或关键词" @input="loadIndex()" />
          </label>
          <p v-if="indexLoading" class="tool-help-muted" role="status">正在读取帮助…</p>
          <div v-else-if="indexError" class="tool-help-error" role="alert">
            <span>暂时无法搜索帮助文章。</span><button class="tool-help-toggle touch-target" type="button" @click="loadIndex(true)">重试</button>
          </div>
          <ul v-else-if="query.trim()" class="tool-help-mini-results">
            <li v-for="article in hits" :key="article.id">
              <RouterLink class="tool-help-link" :to="articleLink(article)">{{ article.title }}</RouterLink>
            </li>
            <li v-if="!hits.length" class="tool-help-muted">没有匹配的问题。<RouterLink class="tool-help-link" :to="feedbackLink">去反馈中心提问</RouterLink></li>
          </ul>
        </slot>
      </div>

      <!-- 1 篇：直接读正文，长文折叠 -->
      <article v-else-if="articles.length === 1">
        <header class="tool-help-head">
          <h2>{{ articles[0].title }}</h2>
          <RouterLink class="tool-help-link" :to="articleLink(articles[0])">完整版 <ExternalLink :size="12" aria-hidden="true" /></RouterLink>
        </header>
        <div :id="bodyId" class="tool-help-body" :class="{ 'is-collapsed': long && !expanded }" :inert="long && !expanded">
          <div ref="singleBody"><HelpArticleBody :markdown="articles[0].markdown" embedded zoom @open-image="imagePreview = $event" /></div>
        </div>
        <button v-if="long" class="tool-help-toggle touch-target" type="button" :aria-expanded="expanded" :aria-controls="bodyId"
          @click="expanded = !expanded">
          {{ expanded ? '收起正文' : '展开全文' }} <ChevronDown :size="14" aria-hidden="true" :class="{ up: expanded }" />
        </button>
      </article>

      <!-- 多篇：桌面左右分栏，手机手风琴，默认打开第一篇 -->
      <div v-else class="tool-help-many">
        <ul class="tool-help-list">
          <li v-for="article in articles" :key="article.id" :class="{ 'is-active': selected === article.id }">
            <button class="tool-help-item-toggle" type="button" :aria-expanded="selected === article.id"
              :aria-controls="bodyId + '-' + article.id" @click="toggle(article.id)">
              <span><strong>{{ article.title }}</strong><small v-if="article.summary">{{ article.summary }}</small></span>
              <ChevronDown :size="15" aria-hidden="true" class="tool-help-acc-icon" :class="{ up: selected === article.id }" />
              <ChevronRight :size="15" aria-hidden="true" class="tool-help-split-icon" />
            </button>
            <div :id="bodyId + '-' + article.id" v-show="selected === article.id" class="tool-help-acc-body">
              <HelpArticleBody v-if="selected === article.id" :markdown="article.markdown" embedded zoom @open-image="imagePreview = $event" />
              <RouterLink class="tool-help-link" :to="articleLink(article)">在帮助中心打开 <ExternalLink :size="12" aria-hidden="true" /></RouterLink>
            </div>
          </li>
        </ul>
        <div v-if="current" class="tool-help-detail">
          <header class="tool-help-head">
            <h2>{{ current.title }}</h2>
            <RouterLink class="tool-help-link" :to="articleLink(current)">完整版 <ExternalLink :size="12" aria-hidden="true" /></RouterLink>
          </header>
          <HelpArticleBody :markdown="current.markdown" embedded zoom @open-image="imagePreview = $event" />
        </div>
      </div>
    </template>
    <ImageLightbox v-if="imagePreview" v-model:index="imagePreview.index" :images="imagePreview.images" />
  </div>
</template>

<script setup>
import { computed, ref, useId, watch } from 'vue'
import { ChevronDown, ChevronRight, ExternalLink, Search } from '@lucide/vue'
import ImageLightbox from '@/components/ImageLightbox.vue'
import { listHelpArticles, listPageHelpArticles } from '@/api/helpArticles.js'
import { VIEWPORT_MEDIA } from '@/config/viewport.js'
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
const imagePreview = ref(null)
const query = ref('')
const indexArticles = ref(null)
const indexLoading = ref(false)
const indexError = ref(false)

const feedbackLink = { path: '/feedback', query: { new: '1' } }
const articleLink = article => ({ name: 'help-article', params: { id: article.id } })
const current = computed(() => articles.value.find(article => article.id === selected.value) || null)

// 0 篇时的原地搜索：标题 + 常用问法、忽略大小写子串匹配，最多 5 条
const hits = computed(() => {
  const term = query.value.trim().toLowerCase()
  if (!term || !indexArticles.value) return []
  return indexArticles.value
    .filter(article => [article.title, ...(article.aliases || [])].some(text => text.toLowerCase().includes(term)))
    .slice(0, 5)
})

let indexRequestId = 0
async function loadIndex(force = false) {
  if (!force && (indexLoading.value || indexArticles.value)) return
  const currentId = ++indexRequestId
  indexLoading.value = true
  indexError.value = false
  try {
    const result = await listHelpArticles()
    if (currentId === indexRequestId) indexArticles.value = result
  } catch {
    if (currentId === indexRequestId) indexError.value = true
  } finally {
    if (currentId === indexRequestId) indexLoading.value = false
  }
}

function toggle(id) {
  // 桌面左右分栏：点选切换；手机手风琴：再点可收起
  const desktop = window.matchMedia(VIEWPORT_MEDIA.desktop).matches
  selected.value = desktop ? id : (selected.value === id ? null : id)
}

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
  return text.length > 40 ? text.slice(0, 40) + '…' : text
}

async function load() {
  const pageKey = props.pageKey
  loading.value = true
  error.value = false
  long.value = false
  expanded.value = false
  selected.value = null
  articles.value = []
  imagePreview.value = null
  query.value = ''
  try {
    const result = await listPageHelpArticles(pageKey)
    if (pageKey !== props.pageKey) return
    articles.value = result.map(item => ({ ...item, summary: result.length > 1 ? summary(item) : '' }))
    // 桌面分栏默认选中第一篇；手机手风琴同样默认展开第一篇，减少一次点击
    if (articles.value.length > 1) selected.value = articles.value[0].id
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
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
  border: 0;
}
.tool-help-head, .tool-help-error { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.tool-help-head { padding-bottom: 10px; margin-bottom: 10px; border-bottom: 1px solid var(--line); }
.tool-help-head h2 { margin: 0; font: 800 15.5px/1.4 var(--font-b); }
.tool-help-body { line-height: 1.8; }
.tool-help-body.is-collapsed { max-height: 220px; overflow: hidden; position: relative; }
.tool-help-body.is-collapsed::after { content: ""; position: absolute; inset: auto 0 0; height: 52px; background: linear-gradient(to bottom, transparent, var(--surface)); pointer-events: none; }
.tool-help-link, .tool-help-toggle { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; color: var(--theme-info-text, var(--brand-blue)); font: 700 13px/1.4 var(--font-b); }
.tool-help-toggle { padding: 4px 0; border: 0; background: transparent; cursor: pointer; min-height: var(--control-h-sm); }
/* 0 篇：原地搜索 */
.tool-help-none { display: grid; gap: 10px; max-width: 560px; }
.tool-help-none p { margin: 0; }
.tool-help-search {
  display: flex;
  align-items: center;
  gap: 8px;
  height: var(--control-h-lg);
  padding: 0 8px 0 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink-60);
}
.tool-help-search:focus-within { border-color: var(--tea); }
.tool-help-search input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font: 500 15px/1.4 var(--font-b);
}
.tool-help-search input, .tool-help-search input:focus, .tool-help-search input:focus-visible {
  min-height: 0;
  padding: 0;
  border-radius: 0;
  box-shadow: none;
}
.tool-help-search input::-webkit-search-cancel-button { display: none; }
.tool-help-mini-results { margin: 0; padding: 0; list-style: none; }
.tool-help-mini-results li { padding: 6px 0; }
.tool-help-muted { color: var(--ink-60); }
/* 多篇：桌面左右分栏，手机手风琴 */
.tool-help-many { display: grid; gap: 12px; align-items: start; }
.tool-help-list { margin: 0; padding: 0; list-style: none; }
.tool-help-list li + li { border-top: 1px solid var(--line); }
.tool-help-item-toggle { flex: 1; min-width: 0; display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 8px; border: 0; border-radius: 6px; background: transparent; color: var(--ink); font: inherit; text-align: left; cursor: pointer; }
.tool-help-item-toggle[aria-expanded="true"] { background: var(--cream); }
.tool-help-item-toggle small { display: block; color: var(--ink-60); margin-top: 4px; }
.tool-help-item-toggle svg { flex: none; }
.tool-help-acc-body { padding: 4px 8px 12px; line-height: 1.8; }
.tool-help-acc-icon, .tool-help-detail, .tool-help-split-icon { display: none; }
/* 内嵌图片限高，点开放大（ImageLightbox），不必跳出功能页 */
.tool-page-help :deep(.help-article-body img) { width: auto; max-width: min(100%, 480px); max-height: 240px; object-fit: contain; }
.tool-page-help :deep(.help-article-body h2) { margin: 18px 0 6px; font: 800 15.5px/1.5 var(--font-b); }
.tool-page-help :deep(.help-article-body h2:first-child) { margin-top: 0; }
.up { transform: rotate(180deg); }
@media (hover: hover) { .tool-help-item-toggle:hover { background: var(--cream); } }
@media (max-width: 767px) { .tool-help-search { height: 48px; } }
@media (min-width: 1200px) {
  .tool-help-many { grid-template-columns: 300px minmax(0, 1fr); gap: 20px; }
  .tool-help-list { border-right: 1px solid var(--line); padding-right: 12px; }
  .tool-help-list li + li { border-top: 0; }
  .tool-help-list li.is-active .tool-help-item-toggle { background: var(--cream); }
  .tool-help-acc-body { display: none; }
  .tool-help-split-icon { display: block; }
  .tool-help-detail { display: block; max-width: 760px; line-height: 1.8; }
}
</style>

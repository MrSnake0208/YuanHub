<template>
  <div class="help-page">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-title">
        <div class="wrap">
          <router-link to="/help" class="page-header-back"><ArrowLeft :size="16" aria-hidden="true" />帮助中心</router-link>
          <h1 class="page-header-title">{{ article?.title || '帮助文章' }}</h1>
          <p v-if="article" class="article-meta">
            <span>{{ article.category_name || '未分类' }}</span>
            <time v-if="article.published_at" :datetime="article.published_at">更新于 {{ formatDate(article.published_at) }}</time>
          </p>
        </div>
      </header>
      <div class="wrap help-content" :aria-busy="loading">
        <article ref="reading" class="help-panel help-reading" aria-label="文章正文">
          <p v-if="loading" role="status">正在加载文章…</p>
          <p v-else-if="missing" role="status">这篇帮助文章不存在或已下线。</p>
          <div v-else-if="error" role="alert">
            <p class="help-error">暂时无法读取文章，请稍后重试。</p>
            <button class="help-button" type="button" @click="load">重试</button>
          </div>
          <HelpArticleBody v-else-if="article" :markdown="article.markdown" zoom @open-image="imagePreview = $event" />
        </article>
      </div>
      <ImageLightbox v-if="imagePreview" v-model:index="imagePreview.index" :images="imagePreview.images" />
    </main>
  </div>
</template>

<script setup>
import { onBeforeUnmount, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import ImageLightbox from '@/components/ImageLightbox.vue'
import HelpArticleBody from '@/components/help/HelpArticleBody.vue'
import { getHelpArticle } from '@/api/helpArticles.js'
import { markdownAnchorHash } from '@/utils/markdownDocument.js'
import '@/styles/page-header.css'
import './help.css'

const route = useRoute()
const article = ref(null)
const imagePreview = ref(null)
const formatDate = value => new Date(value).toLocaleDateString('zh-CN')
const reading = ref(null)
const loading = ref(true)
const missing = ref(false)
const error = ref(false)
let requestId = 0

async function load() {
  const id = route.params.id
  const current = ++requestId
  if (typeof id !== 'string' || route.name !== 'help-article') return
  imagePreview.value = null
  article.value = null
  loading.value = true
  missing.value = false
  error.value = false
  try {
    const detail = await getHelpArticle(id)
    if (current !== requestId) return
    if (typeof detail?.markdown !== 'string') throw new Error('Invalid article')
    article.value = detail
  } catch (cause) {
    if (current !== requestId) return
    missing.value = cause.code === 'help_article_not_found' && cause.status === 404
    error.value = !missing.value
  } finally {
    if (current === requestId) loading.value = false
  }
}

watch(() => route.params.id, load, { immediate: true })
watch([article, () => route.hash], ([detail, hash]) => {
  if (!detail || !hash) return
  const anchor = markdownAnchorHash(hash)
  if (!anchor) return
  const heading = document.getElementById(decodeURIComponent(anchor.slice(1)))
  if (!heading || !reading.value?.contains(heading)) return
  heading.scrollIntoView({ block: 'start' })
  heading.focus({ preventScroll: true })
}, { flush: 'post' })
onBeforeUnmount(() => { requestId += 1 })
</script>

<style scoped>
.article-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; margin: 10px 0 0; color: var(--ink-60); font-size: 13px; }
.article-meta span { padding: 3px 9px; border-radius: 999px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); font-weight: 700; }
.help-reading { max-width: 56rem; }
.page-header-back { gap: 6px; }
</style>

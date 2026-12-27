<template>
  <div class="help-page">
    <main id="main-content">
      <div class="wrap help-content help-article-wrap" :aria-busy="loading">
        <div class="help-article-grid" :class="{ 'has-rail': hasRailContent }">
          <article ref="reading" class="help-panel help-reading" aria-label="文章正文">
            <router-link to="/help" class="help-back"><ArrowLeft :size="14" aria-hidden="true" />帮助中心</router-link>
            <header class="help-reading-head">
              <p v-if="article" class="help-meta">
                <span class="help-tag">{{ featureName(article) }}</span>
                <time v-if="article.published_at" :datetime="article.published_at">更新于 {{ formatDate(article.published_at) }}</time>
              </p>
              <h1>{{ article?.title || '帮助文章' }}</h1>
            </header>
            <div v-if="loading" class="help-skeleton-article" role="status" aria-label="正在加载文章">
              <span class="skeleton-fill" /><span class="skeleton-fill" /><span class="skeleton-fill" /><span class="skeleton-fill is-block" /><span class="skeleton-fill" />
            </div>
            <div v-else-if="missing" class="help-state">
              <p role="status">这篇帮助文章不存在或已下线。</p>
              <router-link class="help-feedback-link" to="/help">回帮助中心搜一搜 <ArrowRight :size="15" aria-hidden="true" /></router-link>
            </div>
            <div v-else-if="error" class="help-state" role="alert">
              <p class="help-error">暂时无法加载这篇文章。</p>
              <button class="help-button" type="button" @click="load">重试</button>
            </div>
            <template v-else-if="article">
              <!-- 手机 / 平板：目录与相关功能放在正文顶部 -->
              <div v-if="headings.length > 1 || toolLinks.length" class="help-inline-aids">
                <details v-if="headings.length > 1" class="help-toc-inline">
                  <summary>本文目录 · {{ headings.length }} 节</summary>
                  <ol>
                    <li v-for="item in headings" :key="item.id" :class="{ 'is-sub': item.depth === 3 }">
                      <a :href="'#' + item.id" @click.prevent="jump(item.id)">{{ item.title }}</a>
                    </li>
                  </ol>
                </details>
                <div v-for="tool in toolLinks" :key="tool.key" class="help-tool-link-inline">
                  <span>适用于</span>
                  <router-link :to="tool.path">{{ tool.name }} <ArrowRight :size="14" aria-hidden="true" /></router-link>
                </div>
              </div>

              <p v-if="hasTable" class="help-table-hint">表格较宽，可左右滑动查看</p>
              <HelpArticleBody :markdown="article.markdown" zoom @open-image="imagePreview = $event" />

              <footer class="help-article-end">
                <nav v-if="prev || next" class="help-pager" aria-label="同功能文章">
                  <router-link v-if="prev" class="help-pager-item" :to="articleLink(prev)"><small>上一篇</small>{{ prev.title }}</router-link>
                  <span v-else />
                  <router-link v-if="next" class="help-pager-item is-next" :to="articleLink(next)"><small>下一篇</small>{{ next.title }}</router-link>
                </nav>
                <div class="help-ask">
                  <span>按步骤做了还是不行？</span>
                  <router-link class="help-button help-ask-btn" :to="feedbackLink">去反馈中心提问</router-link>
                </div>
              </footer>
            </template>
          </article>

          <aside v-if="hasRailContent" class="help-article-rail" :class="{ 'is-siblings-empty': !siblings.length }" aria-label="本文目录与相关内容">
            <section v-if="headings.length > 1" class="help-rail-block help-rail-toc">
              <h2>本文目录</h2>
              <ol>
                <li v-for="item in headings" :key="item.id" :class="{ 'is-sub': item.depth === 3 }">
                  <a :href="'#' + item.id" @click.prevent="jump(item.id)">{{ item.title }}</a>
                </li>
              </ol>
            </section>
            <section v-if="toolLinks.length" class="help-rail-block help-rail-tools">
              <h2>去对应功能</h2>
              <router-link v-for="tool in toolLinks" :key="tool.key" :to="tool.path" class="help-tool-btn">
                {{ tool.name }} <ArrowRight :size="15" aria-hidden="true" />
              </router-link>
            </section>
            <section v-if="siblings.length" class="help-rail-block">
              <h2>{{ featureName(article) }}的其他问题</h2>
              <ul class="help-sibling-list">
                <li v-for="item in siblings" :key="item.id">
                  <router-link :to="articleLink(item)">{{ item.title }}</router-link>
                </li>
              </ul>
            </section>
          </aside>
        </div>
      </div>
      <ImageLightbox v-if="imagePreview" v-model:index="imagePreview.index" :images="imagePreview.images" />
      <SiteFooter />
    </main>
  </div>
</template>

<script setup>
import SiteFooter from '@/components/SiteFooter.vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { ArrowLeft, ArrowRight } from '@lucide/vue'
import ImageLightbox from '@/components/ImageLightbox.vue'
import HelpArticleBody from '@/components/help/HelpArticleBody.vue'
import { featureName, helpFeature, sameFeatureArticles } from '@/components/help/helpFeatures.js'
import { getHelpArticle, listHelpArticles } from '@/api/helpArticles.js'
import { markdownAnchorHash, parseMarkdownDocument } from '@/utils/markdownDocument.js'
import './help.css'

const route = useRoute()
const article = ref(null)
const imagePreview = ref(null)
const reading = ref(null)
const loading = ref(true)
const missing = ref(false)
const error = ref(false)
const directory = ref([])
let requestId = 0

const feedbackLink = { path: '/feedback', query: { new: '1' } }
const articleLink = article => ({ name: 'help-article', params: { id: article.id } })
const formatDate = value => new Date(value).toLocaleDateString('zh-CN')

const headings = computed(() => article.value ? parseMarkdownDocument(article.value.markdown).headings : [])
const toolLinks = computed(() => (article.value?.page_keys || []).map(helpFeature).filter(Boolean))
const hasTable = computed(() => /^\s*\|.*\|\s*$/m.test(article.value?.markdown || ''))
const featurePeers = computed(() => article.value ? sameFeatureArticles(directory.value, article.value) : [])
const peerIndex = computed(() => featurePeers.value.findIndex(item => item.id === article.value?.id))
const prev = computed(() => featurePeers.value[peerIndex.value - 1])
const next = computed(() => featurePeers.value[peerIndex.value + 1])
// 上一篇 / 下一篇已在文末出现，右栏的「其他问题」不再重复列出
const siblings = computed(() => featurePeers.value.filter(item => ![article.value?.id, prev.value?.id, next.value?.id].includes(item.id)))

const hasRailContent = computed(() => headings.value.length > 1 || toolLinks.value.length > 0 || siblings.value.length > 0)

// 上下篇与「其他问题」需要文章列表；加载失败时静默降级，不影响正文
async function loadDirectory() {
  try {
    directory.value = await listHelpArticles()
  } catch {
    directory.value = []
  }
}

onMounted(loadDirectory)

function jump(id) {
  const element = document.getElementById(id)
  if (!element) return
  window.scrollTo({ top: element.getBoundingClientRect().top + window.scrollY - 80, behavior: 'smooth' })
  element.focus({ preventScroll: true })
}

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

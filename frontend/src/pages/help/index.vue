<template>
  <div class="help-page">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-title">
        <div class="wrap">
          <h1 class="page-header-title">帮助中心</h1>
        </div>
      </header>
      <section class="wrap help-content help-home" :aria-busy="loading" aria-label="常见问题">
        <!-- 第一层：搜索 + 按功能找 -->
        <div class="help-hero">
          <label class="help-hero-search">
            <Search :size="22" aria-hidden="true" />
            <span class="sr-only">搜索常见问题</span>
            <input v-model="query" :disabled="!ready" type="search" placeholder="遇到什么问题？例如：星石怎么导入" />
            <button v-if="query" type="button" class="help-search-clear" aria-label="清空搜索" @click="clearAll">
              <X :size="16" aria-hidden="true" />
            </button>
          </label>
          <nav v-if="ready && pageEntries.length" class="help-features" aria-label="按功能找">
            <span class="help-features-label">按功能找</span>
            <button v-for="page in pageEntries" :key="page.key" type="button" class="help-feature"
              :class="{ 'is-on': pageFilter === page.key }" :aria-pressed="pageFilter === page.key"
              @click="toggleFeature(page.key)">
              <component :is="page.icon" :size="18" aria-hidden="true" />
              <span>{{ page.name }}</span>
              <span class="help-feature-count">{{ page.count }}</span>
            </button>
          </nav>
        </div>

        <!-- 状态 -->
        <div v-if="loading" class="help-skeleton-card" role="status" aria-label="正在加载帮助文章">
          <span class="skeleton-fill" /><span class="skeleton-fill" /><span class="skeleton-fill" /><span class="skeleton-fill" /><span class="skeleton-fill" />
        </div>
        <div v-else-if="error" class="help-state" role="alert">
          <p class="help-error">暂时无法加载帮助文章。</p>
          <button class="help-button" type="button" @click="load">重试</button>
        </div>
        <div v-else-if="!articles.length" class="help-state">
          <p>帮助文章还在整理中。</p>
          <router-link class="help-button help-button--primary help-ask-btn" :to="feedbackLink">去反馈中心提问</router-link>
        </div>

        <!-- 搜索 / 按功能筛选：原位替换下方两层 -->
        <div v-else-if="searching" class="help-search-results">
          <template v-if="results.length">
            <div class="help-search-results-head">
              <p role="status">
                <template v-if="pageFilter && !term">{{ filterName }}的帮助 · {{ results.length }} 篇</template>
                <template v-else>找到 {{ results.length }} 篇</template>
              </p>
              <button type="button" class="help-text-btn" @click="clearAll">看全部问题</button>
            </div>
            <ul class="help-result-list">
              <li v-for="entry in results" :key="entry.article.id">
                <router-link class="help-result-row" :to="articleLink(entry.article)">
                  <span class="help-result-main">
                    <strong><Mark :text="entry.article.title" :term="term" /></strong>
                    <small v-if="entry.matchedAlias">问法：<Mark :text="entry.matchedAlias" :term="term" /></small>
                  </span>
                  <span class="help-tag">{{ featureName(entry.article) }}</span>
                  <ChevronRight :size="18" aria-hidden="true" class="help-result-arrow" />
                </router-link>
              </li>
            </ul>
          </template>
          <div v-else class="help-noresult">
            <p class="help-noresult-title" role="status">
              <template v-if="pageFilter">在「{{ filterName }}」的帮助里</template>没有找到「{{ query.trim() }}」相关的问题
            </p>
            <div class="help-noresult-actions">
              <router-link class="help-button help-button--primary help-ask-btn" :to="feedbackLink">去反馈中心提问</router-link>
              <button type="button" class="help-button help-ask-btn" @click="clearAll">清空搜索，看全部问题</button>
            </div>
            <div v-if="popular.length" class="help-noresult-more">
              <h2>也可以看看大家最常问的</h2>
              <ul>
                <li v-for="item in popular" :key="item.id">
                  <router-link :to="articleLink(item)">{{ item.title }}</router-link>
                </li>
              </ul>
            </div>
          </div>
        </div>

        <!-- 默认：第二层「大家最常问」+ 第三层「全部问题」 -->
        <div v-else class="help-home-body">
          <section v-if="popular.length" class="help-featured" aria-labelledby="help-featured-title">
            <h2 id="help-featured-title">大家最常问</h2>
            <ol>
              <li v-for="(item, index) in popular" :key="item.id">
                <router-link :to="articleLink(item)">
                  <span class="help-featured-no">{{ index + 1 }}</span>
                  <span class="help-featured-title">{{ item.title }}</span>
                  <span class="help-tag">{{ featureName(item) }}</span>
                  <ChevronRight :size="18" aria-hidden="true" class="help-arrow" />
                </router-link>
              </li>
            </ol>
          </section>
          <section class="help-index" :class="{ 'help-index--full': !popular.length }" aria-labelledby="help-index-title">
            <h2 id="help-index-title">全部问题<span class="help-count">{{ articles.length }}</span></h2>
            <div class="help-index-groups">
              <section v-for="group in groups" :key="group.key" class="help-index-group">
                <h3>{{ group.name }}</h3>
                <ul>
                  <li v-for="item in visibleArticles(group)" :key="item.id">
                    <router-link :to="articleLink(item)">{{ item.title }}</router-link>
                  </li>
                  <li v-if="group.articles.length > GROUP_LIMIT">
                    <button type="button" class="help-index-more" :aria-expanded="!!expandedGroups[group.key]"
                      @click="expandedGroups[group.key] = !expandedGroups[group.key]">
                      {{ expandedGroups[group.key] ? '收起' : `展开其余 ${group.articles.length - GROUP_LIMIT} 条` }}
                    </button>
                  </li>
                </ul>
              </section>
            </div>
            <p class="help-index-ask">
              没找到答案？<router-link :to="feedbackLink">去反馈中心提问 <ArrowRight :size="14" aria-hidden="true" /></router-link>
            </p>
          </section>
        </div>
      </section>
    </main>
  </div>
</template>

<script setup>
import { computed, h, onMounted, reactive, ref } from 'vue'
import { ArrowRight, ChevronRight, Search, X } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import { listHelpArticles } from '@/api/helpArticles.js'
import { HELP_FEATURES, featureGroups, featureName, helpFeature } from '@/components/help/helpFeatures.js'
import '@/styles/page-header.css'
import './help.css'

const POPULAR_LIMIT = 5
// 单组超过 6 条折叠，避免长组把索引撑成长墙
const GROUP_LIMIT = 6
const feedbackLink = { path: '/feedback', query: { new: '1' } }
const articleLink = article => ({ name: 'help-article', params: { id: article.id } })

const articles = ref([])
const query = ref('')
const loading = ref(true)
const error = ref(false)
const pageFilter = ref('')
const expandedGroups = reactive({})

const ready = computed(() => !loading.value && !error.value && articles.value.length > 0)
const term = computed(() => query.value.trim().toLowerCase())
const searching = computed(() => ready.value && (!!term.value || !!pageFilter.value))
const filterName = computed(() => helpFeature(pageFilter.value)?.name || '')

// 「大家最常问」：sort_order 最小的 5 篇（同 sort_order 按接口返回顺序）；
// 文章总数不足 6 篇时不显示，避免与「全部问题」重复。
const popular = computed(() => {
  if (articles.value.length < POPULAR_LIMIT + 1) return []
  return [...articles.value]
    .sort((a, b) => (a.sort_order ?? 0) - (b.sort_order ?? 0))
    .slice(0, POPULAR_LIMIT)
})

const groups = computed(() => featureGroups(articles.value))
const visibleArticles = group => expandedGroups[group.key] ? group.articles : group.articles.slice(0, GROUP_LIMIT)

const pageEntries = computed(() => HELP_FEATURES.map(feature => ({
  key: feature.key,
  name: feature.name,
  icon: feature.icon,
  count: articles.value.filter(article => (article.page_keys || []).includes(feature.key)).length
})).filter(page => page.count))

// 关键词与功能筛选可叠加：先按功能缩小，再按关键词匹配（标题 + 问法，忽略大小写子串）
const results = computed(() => {
  const base = pageFilter.value
    ? articles.value.filter(article => (article.page_keys || []).includes(pageFilter.value))
    : articles.value
  const t = term.value
  if (!t) return base.map(article => ({ article, matchedAlias: '' }))
  return base.flatMap(article => {
    const inTitle = article.title.toLowerCase().includes(t)
    const alias = (article.aliases || []).find(text => text.toLowerCase().includes(t))
    if (!inTitle && !alias) return []
    return [{ article, matchedAlias: inTitle ? '' : alias }]
  })
})

function clearAll() {
  pageFilter.value = ''
  query.value = ''
}

function toggleFeature(key) {
  pageFilter.value = pageFilter.value === key ? '' : key
}

async function load() {
  loading.value = true
  error.value = false
  try {
    articles.value = await listHelpArticles()
  } catch {
    error.value = true
  } finally {
    loading.value = false
  }
}

onMounted(load)

// 搜索命中词高亮
const Mark = props => {
  const text = String(props.text ?? '')
  const t = props.term
  if (!t) return text
  const at = text.toLowerCase().indexOf(t)
  if (at < 0) return text
  return [text.slice(0, at), h('mark', { class: 'help-hit' }, text.slice(at, at + t.length)), text.slice(at + t.length)]
}
Mark.props = ['text', 'term']
</script>

<template>
  <div class="help-page">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context page-header--keep-title">
        <div class="wrap">
          <h1 class="page-header-title">帮助中心</h1>
        </div>
      </header>
      <section class="wrap help-content" :aria-busy="loading" aria-label="常见问题">
        <div class="help-panel help-directory">
          <p v-if="loading" role="status">正在加载帮助文章…</p>
          <div v-else-if="error" role="alert">
            <p class="help-error">暂时无法加载帮助文章，请稍后重试。</p>
            <button class="help-button" type="button" @click="load">重试</button>
          </div>
          <p v-else-if="!articles.length">暂无已发布的帮助文章。</p>
          <template v-else>
            <label class="help-search">
              搜索常见问题
              <input v-model="query" type="search" placeholder="输入问题或关键词" />
            </label>
            <p v-if="!results.length" role="status">没有匹配的问题，试试其他关键词。</p>
            <section v-for="group in groups" :key="group.id" class="help-category">
              <h2>{{ group.name }}</h2>
              <ul class="help-results">
                <li v-for="article in group.articles" :key="article.id">
                  <router-link :to="{ name: 'help-article', params: { id: article.id } }">
                    <strong>{{ article.title }}</strong>
                    <span v-if="article.aliases.length">{{ article.aliases.join(' · ') }}</span>
                  </router-link>
                </li>
              </ul>
            </section>
          </template>
        </div>
      </section>
    </main>
  </div>
</template>

<script setup>
import { computed, onMounted, ref } from 'vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import { listHelpArticles } from '@/api/helpArticles.js'
import '@/styles/page-header.css'
import './help.css'

const articles = ref([])
const query = ref('')
const loading = ref(true)
const error = ref(false)
const results = computed(() => {
  const term = query.value.trim().toLowerCase()
  return articles.value.filter(article => [article.title, ...article.aliases].some(text => text.toLowerCase().includes(term)))
})

const groups = computed(() => {
  const byCategory = new Map()
  for (const article of results.value) {
    const id = article.category_id || 'uncategorized'
    if (!byCategory.has(id)) byCategory.set(id, { id, name: article.category_name || '未分类', articles: [] })
    byCategory.get(id).articles.push(article)
  }
  return [...byCategory.values()]
})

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
</script>

<style scoped>
.help-directory { max-width: 52rem; }
.help-search { display: grid; max-width: 28rem; gap: 6px; font-weight: 700; }
.help-search input {
  min-width: 0;
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--cream);
  color: var(--ink);
  font: 400 16px/1.4 var(--font-b);
}
.help-category { margin-top: 18px; }
.help-category h2 { margin: 0 0 8px; font: 800 17px/1.4 var(--font-b); }
.help-results { margin: 0; padding: 0; list-style: none; }
.help-results li { border-top: 1px solid var(--line); }
.help-results a { display: grid; gap: 4px; padding: 12px 0; color: var(--ink); text-decoration: none; }
.help-results a:hover strong { text-decoration: underline; text-underline-offset: 3px; }
.help-results span { color: var(--ink-60); font-size: 13px; }
</style>

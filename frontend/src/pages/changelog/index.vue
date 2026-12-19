<template>
  <div class="page-changelog">
    <IslandSidebar />
    <main id="main-content">
      <header class="page-header page-header--mobile-context"><div class="wrap">
        <h1 class="page-header-title">更新日志</h1>
        <p class="page-header-description">查看 YuanHub 已发布的功能与改进。</p>
        <p class="page-header-context">当前站点版本 {{ productVersionLabel }}</p>
      </div></header>
      <section class="wrap changelog-feed" aria-live="polite">
        <template v-if="loading && !entries.length && !error">
          <p class="sr-only skeleton-status" role="status">正在加载更新日志…</p>
          <ChangelogSkeleton />
        </template>
        <p v-else-if="error && !entries.length" class="state error" role="alert">{{ error }} <button type="button" @click="load(1)">重试</button></p>
        <p v-else-if="!entries.length" class="state">还没有已发布的更新日志。</p>
        <article v-for="(entry, index) in entries" :id="'version-' + entry.id" :key="entryKey(entry)" class="changelog-card">
          <header><span class="version">{{ index === 0 ? '最新公开日志 · ' : '' }}{{ entry.versionLabel }}</span><time :datetime="entry.releaseDate">{{ formatDate(entry.releaseDate) }}</time><h2>{{ entry.title }}</h2></header>
          <ul v-if="changelogHighlights(entry.body, entry.title).length" class="changelog-highlights" aria-label="更新摘要"><li v-for="(text, line) in changelogHighlights(entry.body, entry.title)" :key="line"><span>{{ text }}</span></li></ul>
          <details class="changelog-full" :open="index === 0" @toggle="$event.target.open && opened.add(entryKey(entry))">
            <summary>阅读完整更新</summary>
            <ChangelogContent v-if="index === 0 || opened.has(entryKey(entry))" :body="entry.body" />
          </details>
        </article>
        <p v-if="error && entries.length" class="inline-error" role="alert">{{ error }}</p>
        <p v-if="anchorMissing" class="anchor-status" role="status">未找到此链接对应的公开日志。</p>
        <p v-else-if="anchorPending" class="anchor-status" role="status">此日志尚未加载，可继续加载更多查找。</p>
        <button v-if="hasNext" class="load-more" type="button" :disabled="loading" @click="load(page + 1)">{{ loading ? '正在加载…' : '加载更多' }}</button>
      </section>
      <SiteFooter><template #big>持续更新<br><span>让每次改变都有迹可循</span></template><template #fine><b>YuanHub</b> · 更新日志</template></SiteFooter>
    </main>
  </div>
</template>

<script setup>
import ChangelogSkeleton from '@/components/skeleton/ChangelogSkeleton.vue'
import '@/styles/page-header.css'
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { listChangelog } from '../../api/changelog.js'
import { productVersionLabel } from '../../config/buildInfo.js'
import { changelogHighlights } from '../../utils/changelogHighlights.js'
import { markChangelogSeen } from '../../utils/changelogSeen.js'
import IslandSidebar from '../../components/IslandSidebar.vue'
import SiteFooter from '../../components/SiteFooter.vue'
import ChangelogContent from '../../components/changelog/ChangelogContent.vue'

const entries = ref([])
const entryKey = entry => entry.id + '-' + entry.revision
const opened = ref(new Set())
const page = ref(1)
const hasNext = ref(false)
const loading = ref(false)
const error = ref('')
const anchorMissing = ref(false)
const anchorPending = ref(false)
// ponytail: 深链每次最多自动读取五页，更久的历史可继续加载；有公开单条接口后改为直接定位。
const ANCHOR_PAGE_LIMIT = 5
let mounted = false
let requestId = 0

async function load(nextPage) {
  if (loading.value) return
  const current = ++requestId
  const hash = window.location.hash.startsWith('#version-') ? window.location.hash : ''
  loading.value = true
  error.value = ''
  anchorMissing.value = false
  anchorPending.value = false
  try {
    let remaining = ANCHOR_PAGE_LIMIT
    while (mounted && current === requestId) {
      const result = await listChangelog({ page: nextPage })
      if (!mounted || current !== requestId) return
      if (result.page !== nextPage || (!result.data.length && result.hasNext)) throw new Error('日志分页响应异常，请重试。')
      entries.value = nextPage === 1 ? result.data : entries.value.concat(result.data)
      if (nextPage === 1) {
        const latestNotifying = result.data.find(entry => entry.notify !== false)
        if (latestNotifying?.id) markChangelogSeen(latestNotifying.id)
      }
      page.value = result.page
      hasNext.value = result.hasNext
      if (!hash || window.location.hash !== hash) break
      await nextTick()
      if (!mounted || current !== requestId || window.location.hash !== hash) return
      const target = document.getElementById(hash.slice(1))
      if (target) {
        const details = target.querySelector('details')
        if (details) {
          const entry = entries.value.find(item => 'version-' + item.id === target.id)
          if (entry) opened.value.add(entryKey(entry))
          details.open = true
          await nextTick()
          if (!mounted || current !== requestId || window.location.hash !== hash) return
        }
        target.scrollIntoView({ block: 'start' })
        break
      }
      if (!hasNext.value) { anchorMissing.value = true; break }
      if (--remaining === 0) { anchorPending.value = true; break }
      nextPage = page.value + 1
    }
  } catch (err) {
    if (!mounted || current !== requestId) return
    error.value = err && err.message ? err.message : '更新日志加载失败'
  } finally { if (mounted && current === requestId) loading.value = false }
}

function formatDate(value) {
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString('zh-CN', { timeZone: 'UTC', year: 'numeric', month: 'long', day: 'numeric' })
}

onMounted(function () { mounted = true; load(1) })
onBeforeUnmount(function () { mounted = false; requestId += 1 })
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.changelog-highlights { color: var(--ink-60); }
.changelog-full summary { color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.changelog-card { background: var(--surface); border: 1px solid var(--line); border-radius: 20px; box-shadow: 0 18px 38px -30px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.45); }
.changelog-card header { border-bottom: 1px solid var(--line); }
.version { background: var(--yellow); border-radius: 999px; }
.changelog-card time { color: var(--ink-60); }
.state { color: var(--ink-60); background: var(--theme-surface, rgba(255,253,246,.7)); border: 1px dashed var(--line); border-radius: 18px; }
.state button, .load-more { border: 0; border-radius: 999px; color: var(--on-strong); background: var(--tea); cursor: pointer; }
.inline-error { color: var(--theme-danger-text, var(--rouge)); }
.anchor-status { color: var(--ink-60); }
.load-more:disabled { opacity: .55; cursor: wait; }
@media (max-width: 640px) { .changelog-card { border-radius: 14px; } }
</style>
<style scoped src="./changelogPageDesktop.css"></style>
<style scoped src="./changelogPageMobile.css"></style>

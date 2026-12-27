<template>
  <div class="page-changelog">
    <main id="main-content">
      <div class="wrap changelog-wrap">
        <section class="changelog-feed" aria-live="polite">
          <header class="changelog-head">
            <div class="changelog-head-top">
              <h1>更新日志</h1>
              <span class="site-version">当前站点版本 {{ productVersionLabel }}</span>
            </div>
            <p>查看 YuanHub 已发布的功能与改进，最新一期置顶展开，历史版本顺次归档。</p>
          </header>
          <template v-if="loading && !entries.length && !error">
            <p class="sr-only skeleton-status" role="status">正在加载更新日志…</p>
            <ChangelogSkeleton />
          </template>
          <p v-else-if="error && !entries.length" class="state error" role="alert">{{ error }} <button type="button" @click="load(1)">重试</button></p>
          <p v-else-if="!entries.length" class="state">还没有已发布的更新日志。</p>
          <article v-for="(entry, index) in entries" :id="'version-' + entry.id" :key="entryKey(entry)" class="changelog-card" :class="{ 'is-latest': index === 0 }">
            <header class="changelog-meta">
              <span class="version">{{ entry.versionLabel }}</span>
              <span v-if="index === 0" class="latest-tag">最新公开日志</span>
              <time :datetime="entry.releaseDate">{{ formatDate(entry.releaseDate) }}</time>
            </header>
            <h2>{{ entry.title }}</h2>
            <ul v-if="entry.highlights.length" v-show="!entry.expanded" class="changelog-highlights" aria-label="更新摘要">
              <li v-for="text in entry.highlights" :key="text"><span>{{ text }}</span></li>
            </ul>
            <details class="changelog-full" :open="entry.expanded" @toggle="setExpanded(entry, $event.target.open)">
              <summary>
                <span class="read">阅读完整更新</span><span class="collapse">收起完整更新</span>
                <ChevronDown :size="15" aria-hidden="true" />
              </summary>
              <ChangelogContent v-if="entry.wasOpened" :body="entry.body" />
            </details>
          </article>
          <p v-if="error && entries.length" class="inline-error" role="alert">{{ error }}</p>
          <p v-if="anchorMissing" class="anchor-status" role="status">未找到此链接对应的公开日志。</p>
          <p v-else-if="anchorPending" class="anchor-status" role="status">此日志尚未加载，可继续加载更多查找。</p>
          <button v-if="hasNext" class="load-more" type="button" :disabled="loading" @click="load(page + 1)">{{ loading ? '正在加载…' : '加载更多' }}</button>
        </section>
      </div>
      <SiteFooter><template #big>持续更新<br><span>让每次改变都有迹可循</span></template><template #fine><b>YuanHub</b> · 更新日志</template></SiteFooter>
    </main>
  </div>
</template>

<script setup>
import ChangelogSkeleton from '@/components/skeleton/ChangelogSkeleton.vue'
import { ChevronDown } from '@lucide/vue'
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { listChangelog } from '../../api/changelog.js'
import { productVersionLabel } from '../../config/buildInfo.js'
import { changelogHighlights } from '../../utils/changelogHighlights.js'
import { markChangelogSeen } from '../../utils/changelogSeen.js'
import SiteFooter from '../../components/SiteFooter.vue'
import ChangelogContent from '../../components/changelog/ChangelogContent.vue'

const entries = ref([])
const entryKey = entry => entry.id + '-' + entry.revision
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

function setExpanded(entry, expanded) {
  entry.expanded = expanded
  if (expanded) entry.wasOpened = true
}

function readingEntry(entry) {
  const { body, title } = entry
  const first = body?.content?.[0]
  const text = first?.content?.[0]
  const repeatsTitle = body?.content?.length > 1 && first?.type === 'paragraph' &&
    first.content?.length === 1 && text?.type === 'text' && !text.marks?.length && text.text?.trim() === title
  return {
    ...entry,
    expanded: false,
    wasOpened: false,
    highlights: changelogHighlights(body, title),
    body: repeatsTitle ? { ...body, content: body.content.slice(1) } : body
  }
}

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
      const batch = result.data.map(readingEntry)
      if (nextPage === 1 && batch.length) setExpanded(batch[0], true)
      entries.value = nextPage === 1 ? batch : entries.value.concat(batch)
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
        const entry = entries.value.find(item => 'version-' + item.id === target.id)
        if (entry) {
          setExpanded(entry, true)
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
.changelog-feed {
  border-radius: 16px;
  background: var(--surface);
  border: 1px solid var(--line);
  box-shadow: 0 18px 44px -34px color-mix(in srgb, var(--ink) 32%, transparent);
}
.changelog-head { border-bottom: 2px solid var(--tea); }
.changelog-head h1 { color: var(--theme-strong-text, var(--tea)); }
.site-version {
  border-radius: 999px;
  background: var(--cream);
  border: 1px solid var(--line);
  color: var(--ink-60);
}
.changelog-head p { color: var(--ink-60); }
.changelog-card + .changelog-card { border-top: 1px solid var(--line); }
.changelog-card.is-latest { border-left: 3px solid var(--tea); }
.version { border-radius: 6px; border: 1px solid var(--line); background: var(--cream); color: var(--ink); }
.is-latest .version { background: var(--tea); border-color: var(--tea); color: var(--on-strong); }
.latest-tag { color: var(--theme-accent-text, var(--accent-strong)); }
.changelog-meta time { color: var(--ink-35); }
.changelog-card h2 { color: var(--ink); }
.changelog-highlights { color: var(--ink); }
.changelog-highlights li::marker { color: var(--theme-accent-text, var(--accent-strong)); }
.changelog-full summary { border-bottom: 1px solid var(--line); color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.changelog-full[open] svg { transform: rotate(180deg); }
.state { color: var(--ink-60); }
.state button, .load-more { border: 0; border-radius: 999px; color: var(--on-strong); background: var(--tea); cursor: pointer; }
.inline-error { color: var(--theme-danger-text, var(--rouge)); }
.anchor-status { color: var(--ink-60); }
.load-more:disabled { opacity: .55; cursor: wait; }
</style>
<style scoped src="./changelogPageDesktop.css"></style>
<style scoped src="./changelogPageMobile.css"></style>

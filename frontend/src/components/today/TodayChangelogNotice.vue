<template>
  <section v-if="notice && !pending" class="changelog-notice" :class="{ 'is-expanded': expanded }" aria-label="最近更新">
    <div class="notice-meta">
      <span class="notice-tag">站点更新</span>
      <time :datetime="notice.releaseDate">
        <span class="notice-date">{{ notice.date }}</span>
        <span class="notice-short-date">{{ notice.shortDate }}</span>
      </time>
      <span v-if="notice.versionLabel" class="notice-version">{{ notice.versionLabel }}</span>
    </div>
    <h2 class="notice-title">{{ notice.title }}</h2>
    <button type="button" class="notice-toggle" :aria-expanded="expanded"
      aria-controls="today-changelog-notice-details" @click="expanded = !expanded">
      {{ expanded ? '收起' : notice.highlights.length ? '要点' : '详情' }}
      <ChevronDown :size="14" aria-hidden="true" />
    </button>
    <button type="button" class="notice-close" aria-label="关闭更新提示" @click="dismiss">
      <X :size="16" aria-hidden="true" />
    </button>
    <div id="today-changelog-notice-details" class="notice-details">
      <ul v-if="notice.highlights.length" class="notice-points" aria-label="更新要点">
        <li v-for="point in notice.highlights" :key="point">{{ point }}</li>
      </ul>
      <div class="notice-actions">
        <RouterLink :to="{ name: 'changelog', hash: '#version-' + notice.id }" class="notice-link" @click="dismiss">
          查看完整更新日志 <ArrowRight :size="14" aria-hidden="true" />
        </RouterLink>
        <button type="button" class="notice-ack" @click="dismiss">知道了</button>
      </div>
    </div>
  </section>
</template>

<script setup>
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { ArrowRight, ChevronDown, X } from '@lucide/vue'
import { auth } from '../../store/auth.js'
import { cachedDisplay } from '../../api/readCache.js'
import { listChangelog } from '../../api/changelog.js'
import { addCalendarDays, BUSINESS_TIMEZONE, dateInZone } from '../../utils/businessDay.js'
import { changelogHighlights } from '../../utils/changelogHighlights.js'
import { hasUnseenChangelog, markChangelogSeen } from '../../utils/changelogSeen.js'

defineProps({ pending: Boolean })
const emit = defineEmits(['settled'])
const notice = ref(null)
const expanded = ref(false)
let disposed = false

async function readNotice() {
  const { data: [entry] } = await listChangelog({ page: 1, size: 1, notify: true })
  if (!entry?.id) return {}

  const revision = entry.publishedRevision
  const title = revision?.title ?? entry.title
  const releaseDate = revision?.releaseDate ?? entry.releaseDate
  if (!title || !releaseDate) return {}
  const date = new Date(releaseDate)

  return {
    id: entry.id,
    title,
    versionLabel: revision?.versionLabel || entry.versionLabel,
    releaseDate,
    date: date.toLocaleDateString('zh-CN', { timeZone: 'UTC', month: 'long', day: 'numeric' }),
    shortDate: (date.getUTCMonth() + 1) + '/' + date.getUTCDate(),
    highlights: changelogHighlights(revision?.body ?? entry.body, title)
  }
}

async function load() {
  try {
    const item = await cachedDisplay('/v1/changelog/notice', auth.userInfo?.id, readNotice, () => {
      if (!disposed) void load()
    })
    const today = dateInZone(BUSINESS_TIMEZONE)
    if (!disposed) notice.value = item.id && hasUnseenChangelog(item.id) &&
      item.releaseDate >= addCalendarDays(today, -7) && item.releaseDate <= today ? item : null
  } catch {
    // An unavailable changelog must not interrupt the Today page.
  } finally {
    if (!disposed) emit('settled')
  }
}

onMounted(load)
onBeforeUnmount(() => { disposed = true })

function dismiss() {
  markChangelogSeen(notice.value.id)
  notice.value = null
}
</script>

<style scoped>
.changelog-notice {
  margin-bottom: 16px;
  border: 1px solid var(--line);
  border-left: 3px solid var(--slate);
  background: var(--surface);
  color: var(--ink);
}
.notice-tag, .notice-short-date {
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--theme-info-bg, var(--mist));
  border: 1px solid var(--theme-info-line, var(--line));
  color: var(--theme-info-text, var(--slate-deep));
  font-size: 11px;
  font-weight: 700;
  white-space: nowrap;
}
.notice-title { margin: 0; color: var(--theme-strong-text, var(--ink)); }
.notice-close, .notice-toggle {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 36px;
  min-height: 36px;
  padding: 0;
  border: 0;
  border-radius: 8px;
  background: transparent;
  cursor: pointer;
}
.notice-close { width: 36px; color: var(--ink-60); }
.notice-close:hover, .notice-toggle:hover { background: var(--theme-wash, var(--cream)); color: var(--ink); }
.notice-points { display: grid; gap: 4px; margin: 0; padding: 0 0 0 14px; list-style: disc; }
.notice-points li { font-size: 13px; line-height: 1.55; color: var(--ink-60); overflow-wrap: anywhere; }
.notice-points li::marker { color: var(--theme-info-text, var(--slate)); }
.notice-link {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 36px;
  color: var(--theme-info-text, var(--slate-deep));
  font-size: 13px;
  font-weight: 700;
  text-decoration: none;
}
.notice-link:hover { text-decoration: underline; }
@media (pointer: coarse) {
  :is(.notice-close, .notice-toggle, .notice-link, .notice-ack)::after {
    content: '';
    position: absolute;
    inset: -4px;
  }
}
</style>
<style scoped src="./todayChangelogNoticeDesktop.css"></style>
<style scoped src="./todayChangelogNoticeMobile.css"></style>

<template>
  <details v-if="items.length || errors.length" ref="root" class="todo-reminders" :aria-busy="loading" :open="open" @toggle="open = $event.target.open">
    <summary><BellRing :size="18" aria-hidden="true" /> 今日重点<span class="highlight-count" aria-live="polite">{{ items.length }} 项提醒</span><ChevronDown class="highlight-chevron" :size="14" aria-hidden="true" /><TodayCardLoading :loading="loading" :has-snapshot="!!items.length" :rows="0" label="正在刷新今日重点…" /></summary>
    <p class="reminder-scope"><template v-if="sources.some(source => source.id === 'public')">临期活动与待办 · 已开启的私人提醒 · </template><template v-if="sources.some(source => source.id === 'redeem')">临期兑换码 · </template>北京时间</p>
    <ul v-if="items.length" id="today-highlight-list" class="reminder-list">
      <li v-for="entry in visibleItems" :key="entry.id">
        <a v-if="entry.kind === 'redeem'" :href="entry.to.hash" class="highlight-link" :data-highlight-id="entry.id">
          <span class="highlight-body">
            <strong class="highlight-title">{{ entry.title }} 将于 <time :datetime="entry.at" :title="highlightDateLabel(entry) + '（北京时间）'">{{ entry.label }}</time> 截止</strong>
          </span>
          <ChevronRight :size="16" aria-hidden="true" />
        </a>
        <router-link v-else :to="entry.to" class="highlight-link" :data-highlight-id="entry.id" :aria-label="`${entry.title}，${entry.typeLabel || kindLabels[entry.kind]}，${entry.label}${entry.pending ? `，还有 ${entry.pending} 条活动待办未完成` : ''}，${entry.kind === 'public' ? '查看公开日历详情' : '查看日历详情'}`">
          <span class="highlight-body">
            <span class="highlight-meta" :class="{ 'is-urgent': entry.today }">
              <span v-if="entry.typeStyle" class="highlight-type-dot" :style="entry.typeStyle" aria-hidden="true"></span>{{ entry.typeLabel || kindLabels[entry.kind] }} · {{ entry.label }}
            </span>
            <strong class="highlight-title">{{ entry.title }}</strong>
            <span v-if="entry.pending" class="highlight-pending">还有 {{ entry.pending }} 条活动待办未完成</span>
          </span>
          <time :datetime="entry.at" :title="entry.kind === 'private' ? '事项的开始日或截止日（北京时间）' : entry.at === entry.date ? '仅提供日期，当天结束后截止（北京时间）' : '已换算为北京时间'">{{ highlightDateLabel(entry) }}{{ entry.kind === 'private' ? '' : '截止' }}</time>
          <ChevronRight :size="16" aria-hidden="true" />
        </router-link>
      </li>
    </ul>
    <button v-if="items.length > 3" ref="more" class="highlight-more" type="button" :aria-expanded="expanded" aria-controls="today-highlight-list" @click="toggleExpanded">{{ expanded ? '收起重点' : `展开全部 ${items.length} 项重点` }}</button>
    <div v-if="errors.length" :class="{ 'today-card-feedback': items.length }" role="alert">
      <div v-for="source in errors" :key="source.id" class="highlight-error">
        <span>{{ source.label }}读取失败，{{ items.length ? '已读取的重点仍可查看；原有内容可能尚未更新。' : '暂时无法确认是否有重点。' }}</span>
        <button type="button" :disabled="source.loading || source.denied" @click="$emit('retry', source.id)">{{ source.denied ? '请重新登录或选择账号' : '重试读取' }}</button>
      </div>
    </div>
  </details>
  <div v-else-if="reserve" class="skeleton-panel today-highlight-placeholder">
    <span class="sr-only skeleton-status" role="status">正在读取今日重点…</span>
    <div class="skeleton-article" aria-hidden="true"><div class="skeleton-fill skeleton-title"></div><div class="skeleton-fill skeleton-short"></div></div>
  </div>
</template>

<script setup>
import { computed, nextTick, ref, watch } from 'vue'
import { BellRing, ChevronDown, ChevronRight } from '@lucide/vue'
import { highlightDateLabel } from '../../data/todayHighlights.js'
import TodayCardLoading from './TodayCardLoading.vue'

const props = defineProps({ items: { type: Array, default: () => [] }, sources: { type: Array, default: () => [] }, reserve: Boolean })
const emit = defineEmits(['retry', 'empty-focus'])
const kindLabels = { activity: '订阅活动', public: '游戏活动', private: '私人事项' }
const root = ref(null), more = ref(null), open = ref(true), expanded = ref(false)
const loading = computed(() => props.sources.some(source => source.loading))
const errors = computed(() => props.sources.filter(source => source.error))
const visibleItems = computed(() => expanded.value ? props.items : props.items.slice(0, 3))
function toggleExpanded() {
  // A programmatic collapse must not leave focus inside removed rows.
  if (expanded.value && root.value?.contains(document.activeElement)) more.value?.focus({ preventScroll: true })
  expanded.value = !expanded.value
}
watch(() => [props.items.map(entry => entry.id), loading.value, errors.value.length], async () => {
  const focused = document.activeElement, inside = root.value?.contains(focused)
  if (props.items.length <= 3) expanded.value = false
  if (!inside) return
  await nextTick()
  if (document.activeElement !== document.body || focused?.isConnected) return
  const target = root.value?.querySelector('.highlight-link') || root.value?.querySelector('summary')
  if (target) target.focus({ preventScroll: true })
  else emit('empty-focus')
}, { flush: 'pre' })
</script>

<style scoped>
.todo-reminders { position: relative; border: 1px solid color-mix(in srgb, var(--rouge) 45%, var(--line)); background: color-mix(in srgb, var(--rouge) 5%, var(--surface)); color: var(--theme-strong-text, var(--tea)); }
summary { color: var(--theme-danger-text, var(--rouge)); font: 800 16px/1.5 var(--font-s); cursor: pointer; list-style: none; }
summary::-webkit-details-marker { display: none; }
.todo-reminders[open] .highlight-chevron { transform: rotate(180deg); }
.highlight-count { font-weight: 400; }
.reminder-scope, .highlight-pending, time { color: var(--theme-strong-text, var(--tea)); font-size: 12px; line-height: 1.6; }
.reminder-list { list-style: none; }
.reminder-list li + li { border-top: 1px solid var(--line); }
.highlight-link { color: var(--theme-strong-text, var(--tea)); text-decoration: none; }
.highlight-title { font-size: 15px; line-height: 1.5; overflow-wrap: anywhere; }
.highlight-title time { font: inherit; }
.highlight-meta { color: var(--theme-strong-text, var(--tea)); font-size: 12px; line-height: 1.6; }
.highlight-type-dot { display: inline-block; width: 6px; height: 6px; margin-inline-end: 4px; vertical-align: 1px; border-radius: 50%; background: var(--event-mark); }
.is-urgent, .highlight-error { color: var(--theme-danger-text, var(--rouge)); }
button { font: inherit; color: var(--theme-strong-text, var(--tea)); background: var(--cream); border: 1px solid var(--line); border-radius: 6px; cursor: pointer; }
button:disabled { opacity: .6; cursor: default; }
a:focus-visible, button:focus-visible, summary:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
@media (hover: hover) { .highlight-link:hover .highlight-title { text-decoration: underline; } }
</style>
<style scoped src="./todayHighlightsDesktop.css"></style>
<style scoped src="./todayHighlightsMobile.css"></style>

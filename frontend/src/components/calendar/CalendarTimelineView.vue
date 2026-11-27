<template>
  <section class="calendar-timeline" aria-label="活动时间轴">
    <div class="calendar-window-heading">
      <div><p v-if="!compactPublic" class="calendar-eyebrow">五周范围 · 左右滑动查看日期</p><h2>{{ rangeLabel }}</h2></div>
      <div class="calendar-window-nav" role="group" aria-label="时间轴导航">
        <button type="button" :aria-label="compactPublic ? '前一周' : '前五周'" @click="$emit('select-date', addCalendarDays(anchorDate, compactPublic ? -7 : -35))"><ChevronLeft :size="20" aria-hidden="true" /></button>
        <button type="button" :aria-label="compactPublic ? '后一周' : '后五周'" @click="$emit('select-date', addCalendarDays(anchorDate, compactPublic ? 7 : 35))"><ChevronRight :size="20" aria-hidden="true" /></button>
      </div>
    </div>
    <div v-if="!compactPublic && showHelp" class="calendar-timeline-help">
      <p id="calendar-timeline-help" class="calendar-hint">条的起止与长度表示活动时间 · 竖线标记今天 · 点击查看详情</p>
      <button type="button" @click="dismissHelp">知道了</button>
    </div>
    <CalendarSkeleton v-if="showSkeleton" view="timeline" />
    <div v-show="!showSkeleton" ref="viewport" class="calendar-timeline-scroll" role="region" :aria-label="compactPublic ? '一周活动时间轴' : '可横向滚动的五周活动时间轴'" :aria-describedby="!compactPublic && showHelp ? 'calendar-timeline-help' : undefined" :tabindex="compactPublic ? undefined : 0" @scroll.passive="syncViewport">
      <div class="calendar-timeline-canvas" :style="{ '--calendar-days': days.length }">
        <div class="calendar-timeline-axis">
          <div v-for="day in days" :key="day.date" class="calendar-axis-day" :class="{ 'is-today': day.date === today, 'is-weekend': day.weekend, 'is-anchor': day.date === anchorDate }" :aria-current="day.date === today ? 'date' : undefined">
            <span>{{ day.month }}</span><time :datetime="day.date">{{ day.number }}</time><small>{{ day.date === today ? '今天' : day.weekday }}</small>
          </div>
        </div>
        <div v-if="todayColumn >= 0" class="calendar-today-line" :style="{ left: `calc((${todayColumn} + .5) * var(--calendar-day-width))` }" aria-hidden="true" />
        <section v-for="group in groups" :key="group.category" class="calendar-timeline-group" :aria-label="group.label">
          <h3>
            <button v-if="compactPublic" type="button" class="calendar-public-group-toggle" :aria-expanded="!collapsedGroups.includes(group.category)" :aria-controls="`calendar-timeline-group-${group.category}`" @click="toggleGroup(group.category)"><ChevronRight v-if="collapsedGroups.includes(group.category)" :size="16" aria-hidden="true" /><ChevronDown v-else :size="16" aria-hidden="true" />{{ group.label }}<span>{{ group.items.length }}</span></button>
            <template v-else>{{ group.label }}<span>{{ group.items.length }}</span></template>
          </h3>
          <div v-show="!compactPublic || !collapsedGroups.includes(group.category)" :id="`calendar-timeline-group-${group.category}`">
            <div v-for="(lane, index) in group.lanes" :key="index" class="calendar-timeline-track">
              <button v-for="entry in lane" :key="entry.item.id" type="button" class="calendar-timeline-bar" :class="{ 'is-ending': entry.ending, 'is-narrow': entry.position.span === 1, 'has-up-agents': !!entry.upAgents, 'is-single-day': entry.item.start_date === entry.item.end_date, 'is-clipped-start': entry.position.clippedStart, 'is-clipped-end': entry.position.clippedEnd, 'is-subscription-completed': entry.item.completedForAccount }" :style="{ ...entry.display.style, gridColumn: `${entry.position.column} / span ${entry.position.span}` }" :data-type-color="entry.display.color" :title="entry.label" :aria-label="entry.label" :aria-pressed="selectedId === entry.item.id" aria-haspopup="dialog" @click="selectEvent(entry.item.id, $event)">
                <span class="calendar-timeline-bar-content" :class="{ 'has-pending-todos': entry.pendingTodos }" :style="entry.item.start_date !== entry.item.end_date && !(entry.pendingTodos && entry.position.span === 1) ? barContentStyle(entry.position) : undefined">
                  <span v-if="entry.item.start_date === entry.item.end_date && !entry.upAgents" class="calendar-timeline-point" aria-hidden="true" />
                  <span class="calendar-timeline-bar-title"><Check v-if="entry.item.completedForAccount" :size="12" class="calendar-completed-check" aria-hidden="true" /> {{ entry.item.title }}{{ entry.poolRemaining }} <Repeat2 v-if="entry.item.recurrence === 'MONTHLY'" :size="13" aria-label="每月固定" style="vertical-align: -2px" /></span>
                  <span v-if="!compactPublic && (entry.upAgents || entry.item.start_date !== entry.item.end_date)" class="calendar-timeline-bar-meta" :class="{ 'has-pending-todos': entry.pendingTodos && entry.position.span > 1 }">
                    <span v-if="entry.upAgents" class="calendar-timeline-bar-up"><span class="calendar-bar-up-prefix">UP · </span>{{ entry.position.span === 1 ? entry.upAgents.narrow : entry.upAgents.summary }}</span>
                    <span v-if="entry.item.start_date !== entry.item.end_date" class="calendar-timeline-bar-context">{{ entry.upAgents ? ' · ' : '' }}{{ entry.item.game }} · {{ entry.display.label }}</span>
                    <strong v-if="entry.ending && !entry.poolRemaining"> · 结束提醒：{{ entry.deadline }}</strong>
                    <span v-if="entry.pendingTodos && entry.position.span > 1" class="calendar-timeline-pending-text"> · 待办 {{ entry.pendingTodos }} 项未完成</span>
                  </span>
                  <span v-if="entry.remaining || (entry.pendingTodos && (compactPublic || entry.position.span === 1))" class="calendar-timeline-bar-meta" :class="{ 'has-pending-todos': entry.pendingTodos }">
                    <span v-if="entry.remaining" class="calendar-timeline-bar-remaining" aria-hidden="true">{{ entry.remaining }}</span>
                    <span v-if="entry.pendingTodos" class="calendar-bar-pending" aria-hidden="true"><ListChecks :size="12" />{{ entry.pendingTodos }}</span>
                  </span>
                </span>
              </button>
            </div>
          </div>
        </section>
        <div v-if="compactPublic && !items.length && !loading && !error && $slots.empty" class="calendar-timeline-empty" role="status"><slot name="empty" /></div>
        <p v-if="compactPublic && items.length && !groups.length && !loading && !error" class="calendar-timeline-empty">这一周没有活动，可以翻到其他周或回到今天。</p>
      </div>
    </div>
    <CalendarDetailDialog :selection="selection" :items="selection?.id && detailItems ? detailItems : items" :today="today" :loading="loading" :error="detailError" :can-create="canCreate" @close="closeDetail" @retry="$emit('retry')" @create-private="$emit('create-private', $event)" />
  </section>
</template>

<script setup>
import CalendarSkeleton from '@/components/skeleton/CalendarSkeleton.vue'
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, Repeat2, ChevronDown, ChevronLeft, ChevronRight, ListChecks } from '@lucide/vue'
import CalendarDetailDialog from './CalendarDetailDialog.vue'
import { CALENDAR_SUBSCRIPTIONS, subscriptionPendingTodoCount } from '@/data/activityCalendarSubscriptions.js'
import { addCalendarDays, calendarDateLabel, calendarDates, calendarDayDistance, calendarDeadline, calendarEnded, calendarPoolRemaining, calendarRangeLabel, calendarStatuses, timelineLanes, timelineRange, timelineWeekRange } from '@/data/activityCalendar.js'
import { CALENDAR_DISPLAY_GROUPS, calendarDisplay, calendarUpAgentDisplay } from '@/data/activityCalendarTypes.js'
const subscriptions = inject(CALENDAR_SUBSCRIPTIONS, null)
const props = defineProps({ showSkeleton: Boolean, items: { type: Array, required: true }, detailItems: Array, today: { type: String, required: true }, anchorDate: { type: String, required: true }, locateRequest: Number, loading: Boolean, error: Boolean, detailError: { type: String, default: '' }, canCreate: Boolean, compactPublic: Boolean })
const emit = defineEmits(['select-date', 'close-detail', 'retry', 'create-private'])
const viewport = ref(null), selection = ref(null)
const collapsedGroups = ref([])
function toggleGroup(category) {
  collapsedGroups.value = collapsedGroups.value.includes(category) ? collapsedGroups.value.filter(value => value !== category) : [...collapsedGroups.value, category]
}
const selectedId = computed(() => selection.value?.id || '')
const viewportSize = ref({ left: 0, width: 0, dayWidth: 0 })
let viewportObserver
function syncViewport() {
  if (!viewport.value) return
  viewportSize.value = { left: viewport.value.scrollLeft, width: viewport.value.clientWidth, dayWidth: viewport.value.querySelector('.calendar-axis-day')?.getBoundingClientRect().width || 0 }
}
function barContentStyle(position) {
  if (props.compactPublic) return undefined
  const { left, width, dayWidth } = viewportSize.value
  if (!width || !dayWidth) return undefined
  // 留出边框与内边距，文字宽度只使用活动条和视口的交集。
  const start = Math.max(left + 12, (position.column - 1) * dayWidth + 16)
  const end = Math.min(left + width - 12, (position.column - 1 + position.span) * dayWidth - 16)
  return { maxWidth: `${Math.max(0, Math.min(360, end - start))}px` }
}
let selectionRevision = 0
const helpStorageKey = 'yuanhub.activity-calendar.timeline-help-dismissed.v1'
const showHelp = ref(true)
try { showHelp.value = localStorage.getItem(helpStorageKey) !== '1' } catch { /* Storage may be unavailable; keep the hint dismissible. */ }
function dismissHelp() {
  showHelp.value = false
  try { localStorage.setItem(helpStorageKey, '1') } catch { /* Dismissal still applies to this mounted view. */ }
  viewport.value?.focus({ preventScroll: true })
}
const range = computed(() => props.compactPublic ? timelineWeekRange(props.anchorDate) : timelineRange(props.anchorDate))
const rangeLabel = computed(() => {
  const options = { month: 'long', day: 'numeric' }
  if (range.value.from.slice(0, 4) !== range.value.to.slice(0, 4)) options.year = 'numeric'
  return `${calendarDateLabel(range.value.from, options)} — ${calendarDateLabel(range.value.to, options)}`
})
const days = computed(() => calendarDates(range.value).map(date => {
  const weekday = new Date(date + 'T00:00:00Z').getUTCDay()
  return { date, number: Number(date.slice(8)), month: date === range.value.from || date.endsWith('-01') ? `${Number(date.slice(5, 7))}月` : '', weekday: ['日', '一', '二', '三', '四', '五', '六'][weekday], weekend: weekday === 0 || weekday === 6 }
}))
const todayColumn = computed(() => props.today >= range.value.from && props.today <= range.value.to ? calendarDayDistance(range.value.from, props.today) : -1)
const groups = computed(() => [...Object.entries(CALENDAR_DISPLAY_GROUPS), ['UNCLASSIFIED', '待归类'], ['PRIVATE_ITEM', '私人事项']].map(([category, label]) => {
  const lanes = timelineLanes(props.items.filter(item => calendarDisplay(item).group === category), range.value).map(lane => lane.map(({ item, position }) => {
    const display = calendarDisplay(item)
    const upAgents = calendarUpAgentDisplay(item)
    const now = subscriptions?.now?.value
    const statuses = calendarStatuses(item, props.today, now)
    const deadline = calendarDeadline(item, props.today, now)
    const poolRemaining = props.compactPublic ? '' : calendarPoolRemaining(item, props.today, now)
    const ongoing = item.source_type !== 'PRIVATE_ITEM' && item.end_date != null && !statuses.includes('已结束') && !statuses.includes('即将开始')
    const ending = ongoing && item.end_date <= addCalendarDays(props.today, 2)
    let remaining = props.compactPublic && ongoing && (position.span >= 3 || (position.span === 2 && ending)) ? deadline.replace(/^还有 /, '剩 ') : ''
    if (remaining && /^还有 \d+ 天$/.test(deadline)) {
      const days = calendarDayDistance(props.today, item.end_date)
      remaining = days === 0 ? '今天结束' : days === 1 ? '明天结束' : `剩 ${days} 天`
    }
    if (remaining && position.span >= 5) {
      const month = Number(item.end_date.slice(5, 7)), day = Number(item.end_date.slice(8))
      remaining = `至 ${month}/${day} · ${remaining}`
    }
    const pendingTodos = item.source_type === 'PRIVATE_ITEM' || calendarEnded(item, props.today, now) ? 0 : subscriptionPendingTodoCount(subscriptions?.byId?.value[item.id])
    return {
      item, position, deadline, display, upAgents, poolRemaining, pendingTodos, ending, remaining,
      label: `${item.title}，${item.game}，${display.path}${upAgents ? '，' + upAgents.full : ''}，${calendarRangeLabel(item)}${item.start_time ? '，' + item.time_zone : ''}，${statuses.join(' · ')}${deadline ? '，' + deadline : ''}${item.completedForAccount ? '，本期已完成' : ''}，查看详情${pendingTodos ? `，还有 ${pendingTodos} 项待办未完成` : ''}`,
    }
  }))
  return { category, label, lanes, items: lanes.flat() }
}).filter(group => group.lanes.length))
async function selectEvent(id, event) {
  if (selectedId.value === id) return
  const trigger = event.currentTarget
  const revision = selectionRevision, previous = selection.value
  if (subscriptions && !await subscriptions.confirmDiscard()) return
  if (revision !== selectionRevision || previous !== selection.value) return
  if (subscriptions?.dirty.value) subscriptions.discardDrafts()
  trigger.focus({ preventScroll: true })
  selection.value = eventSelection(id)
}
async function closeDetail() {
  const revision = selectionRevision, previous = selection.value
  if (!previous || subscriptions && !await subscriptions.confirmDiscard()) return
  if (revision !== selectionRevision || previous !== selection.value) return
  if (subscriptions?.dirty.value) subscriptions.discardDrafts()
  selection.value = null
  emit('close-detail')
}
function eventSelection(id) {
  const item = (props.detailItems || props.items).find(item => item.id === id)
  let date = props.anchorDate
  if (item?.start_date > date) date = item.start_date
  if (item?.end_date && date > item.end_date) date = item.end_date
  return { id, date }
}
function resetDetail() { selectionRevision++; selection.value = null }
function openEvent(id) {
  viewport.value?.focus({ preventScroll: true })
  selection.value = eventSelection(id)
}
function locate() {
  const dayWidth = viewport.value?.querySelector('.calendar-axis-day')?.getBoundingClientRect().width || 0
  if (viewport.value) viewport.value.scrollLeft = Math.max(0, (calendarDayDistance(range.value.from, props.anchorDate) + .5) * dayWidth - viewport.value.clientWidth / 3)
  syncViewport()
}
onMounted(() => {
  locate()
  if (typeof ResizeObserver !== 'undefined') {
    viewportObserver = new ResizeObserver(syncViewport)
    viewportObserver.observe(viewport.value)
  }
})
onBeforeUnmount(() => viewportObserver?.disconnect())
watch(() => [props.anchorDate, props.locateRequest], locate, { flush: 'post' })
watch(() => subscriptions?.key.value, resetDetail, { flush: 'sync' })
watch(() => props.anchorDate, resetDetail, { flush: 'sync' })
defineExpose({ openEvent, resetDetail })
</script>

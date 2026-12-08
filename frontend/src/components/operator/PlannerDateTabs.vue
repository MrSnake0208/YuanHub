<template>
  <nav class="planner-dates" :class="{ 'is-compact': compact }" :aria-label="label" @keydown.esc="closeDateMenu(true)">
    <div class="date-navigation">
      <span class="date-context"><span class="date-month"><CalendarDays :size="15" aria-hidden="true" />{{ monthLabel }}</span><small v-if="dates.length"><span class="date-current-status">{{ selectedStatus }} · </span>第 {{ activeIndex + 1 }} / {{ dates.length }} 条记录</small></span>
      <div class="date-actions">
        <button v-if="fixed && !compact" type="button" class="date-step date-management" aria-label="重设日程起始日期" title="重设日程起始日期" :disabled="resetDisabled" @click="emit('reset')"><RotateCcw :size="17" aria-hidden="true" /></button>
        <button v-if="pastCount && !compact" type="button" class="date-step date-management" :aria-label="hidePast ? '展开已过日程' : '收起已过日程'" :title="hidePast ? '展开已过日程' : '收起已过日程'" @click="emit('toggle-history')"><component :is="hidePast ? Eye : EyeOff" :size="17" aria-hidden="true" /></button>
        <button v-if="!compact && dates.includes(today) && selected !== today" type="button" class="date-today" @click="emit('select', today)">返回今日</button>
        <button type="button" class="date-step date-adjacent" aria-label="前一天" title="前一天" :disabled="activeIndex <= 0" @click="step(-1)"><ChevronLeft :size="18" aria-hidden="true" /></button>
        <button type="button" class="date-step date-adjacent" aria-label="后一天" title="后一天" :disabled="activeIndex >= dates.length - 1" @click="step(1)"><ChevronRight :size="18" aria-hidden="true" /></button>
        <details v-if="fixed || pastCount || (compact && dates.includes(today) && selected !== today)" ref="dateMenu" class="date-menu">
          <summary aria-label="更多日程操作"><Ellipsis :size="19" aria-hidden="true" /></summary>
          <div class="date-menu-options">
            <button v-if="compact && dates.includes(today) && selected !== today" type="button" @click="closeDateMenu(true); emit('select', today)">返回今日</button>
            <button v-if="pastCount" type="button" @click="closeDateMenu(true); emit('toggle-history')"><component :is="hidePast ? Eye : EyeOff" :size="16" aria-hidden="true" />{{ hidePast ? '展开已过日程' : '收起已过日程' }}</button>
            <button v-if="fixed" type="button" :disabled="resetDisabled" @click="closeDateMenu(true); emit('reset')"><RotateCcw :size="16" aria-hidden="true" />重设起始日期</button>
          </div>
        </details>
      </div>
    </div>
    <div ref="strip" class="date-strip">
    <div ref="scroller" class="date-tabs" :class="{ dragging }" @pointerdown="onPointerDown" @pointermove="drag.move"
      @pointerup="drag.finish" @pointercancel="drag.finish" @lostpointercapture="drag.finish" @pointerleave="drag.leave"
      @click.capture="drag.click" @dragstart.prevent @keydown="onKeydown">
      <template v-for="(date, index) in dates" :key="date">
      <span v-for="gap in gapsByDate[date]" :key="gap.fromDate" class="date-pause-gap">已暂停 {{ gap.days }} 天</span>
      <button type="button" class="date-tab"
        :class="{ selected: date === selected, past: isPast(date), today: date === today }"
        :data-date="date" :aria-pressed="date === selected" :tabindex="date === selected ? 0 : -1"
        :aria-label="date + '，第' + (index + 1) + '条日程，' + dateStatus(date)" :title="date + ' · ' + dateStatus(date)"
        @click="emit('select', date)">
        <span class="day-number">{{ compact ? dateLabel(date) : date === today ? '今天' : '第 ' + (index + 1) + ' 天' }}</span>
        <time :datetime="date">{{ shortDate(date) }}</time>
        <i v-if="compact && manualPlans[date]" class="manual-date-dot" aria-hidden="true"></i>
        <span v-if="!compact" class="date-status" :class="{ manual: manualPlans[date] }">
          <History v-if="isPast(date)" :size="11" aria-hidden="true" />
          <PenLine v-else-if="manualPlans[date]" :size="11" aria-hidden="true" />
          {{ statusLabel(date) }}
        </span>
      </button>
      </template>
    </div>
    </div>
  </nav>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { CalendarDays, ChevronLeft, ChevronRight, Ellipsis, History, PenLine, Eye, EyeOff, RotateCcw } from '@lucide/vue'
import { createPlannerDateDrag, plannerDateRevealOffset } from '../../data/plannerDateDrag.js'
const props = defineProps({ dates: { type: Array, required: true }, selected: { type: String, required: true },
  manualPlans: { type: Object, default: () => ({}) }, today: { type: String, default: '' }, fixed: Boolean, pastCount: { type: Number, default: 0 }, hidePast: Boolean, resetDisabled: Boolean,
  compact: Boolean, startDate: { type: String, default: '' }, previewDates: { type: Array, default: () => [] }, pauseGaps: { type: Array, default: () => [] }, label: { type: String, default: '选择日程日期' } })
const emit = defineEmits(['select', 'reset', 'toggle-history'])
const scroller = ref(null)
const strip = ref(null)
const dateMenu = ref(null)
function closeDateMenu(restoreFocus = false) {
  if (!dateMenu.value?.open) return
  dateMenu.value.open = false
  if (restoreFocus) dateMenu.value.querySelector('summary')?.focus()
}
function dismissDateMenu(event) { if (!dateMenu.value?.contains(event.target)) closeDateMenu() }
const dragging = ref(false)
const drag = createPlannerDateDrag(value => { dragging.value = value })
const activeIndex = computed(() => props.dates.indexOf(props.selected))
const gapsByDate = computed(() => props.pauseGaps.reduce((rows, gap) => {
  (rows[gap.before] ??= []).push(gap)
  return rows
}, {}))
const monthLabel = computed(() => { const [year, month] = props.selected.split('-'); return `${year} 年 ${Number(month)} 月` })
function statusLabel(date) { return props.previewDates.includes(date) ? '规则预览' : isPast(date) ? '已过' : props.manualPlans[date] ? '自定义' : props.fixed ? '已保存' : '推荐方案' }
const selectedStatus = computed(() => statusLabel(props.selected))
const weekDay = new Intl.DateTimeFormat('zh-CN', { weekday: 'short', timeZone: 'UTC' })
function dateLabel(date) {
  return date === props.today ? '今天' : date === props.startDate ? '开始' : weekDay.format(new Date(date + 'T00:00:00Z'))
}
function shortDate(date) { const [, month, day] = date.split('-'); return Number(month) + '/' + Number(day) }
function isPast(date) { return props.fixed && props.today && date < props.today }
function dateStatus(date) { if (props.previewDates.includes(date)) return '每日规则预览，未保存日程'; return (isPast(date) ? '已过日期，可回顾，' : '') + (props.manualPlans[date] ? '已自定义' : props.fixed ? '已保存日程' : '推荐方案') }
function step(delta) { const date = props.dates[activeIndex.value + delta]; if (date) emit('select', date) }
function onPointerDown(event) {
  drag.down(event)
  // Prevent native mouse focus from scrolling a clipped tab before selection.
  if (event.pointerType === 'mouse' && event.button === 0) {
    event.preventDefault()
    event.target.closest('.date-tab')?.focus({ preventScroll: true })
  }
}
function onKeydown(event) {
  const buttons = [...scroller.value.querySelectorAll('.date-tab')]
  const current = buttons.indexOf(event.target)
  if (current < 0 || !['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return
  event.preventDefault()
  const index = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : Math.max(0, Math.min(buttons.length - 1, current + (event.key === 'ArrowLeft' ? -1 : 1)))
  buttons[index]?.focus({ preventScroll: true })
  emit('select', props.dates[index])
}
async function revealSelected() {
  await nextTick()
  const element = scroller.value
  const target = element?.querySelector('.selected')
  if (!target) return
  const left = plannerDateRevealOffset(element.getBoundingClientRect(), target.getBoundingClientRect(), element.scrollLeft, element.scrollWidth - element.clientWidth)
  if (Math.abs(left - element.scrollLeft) > 1) element.scrollLeft = left
}
let observer
function fitDates() {
  if (props.compact && strip.value.clientWidth) {
    const count = Math.max(1, Math.floor((strip.value.clientWidth - 8 + 3) / 57))
    scroller.value.style.inlineSize = (count * 57 - 3 + 8) + 'px'
  }
  revealSelected()
}
watch(() => [props.selected, props.dates.join(',')], revealSelected, { immediate: true })
onMounted(() => { observer = new ResizeObserver(fitDates); observer.observe(strip.value); document.addEventListener('pointerdown', dismissDateMenu); document.addEventListener('focusin', dismissDateMenu) })
onBeforeUnmount(() => { observer?.disconnect(); drag.dispose(); document.removeEventListener('pointerdown', dismissDateMenu); document.removeEventListener('focusin', dismissDateMenu) })
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.date-caption { color: var(--ink-60); }
.planner-dates { border-bottom: 1px solid var(--line); }
.date-context { color: var(--theme-strong-text, var(--tea)); }
.date-month > svg { color: var(--theme-accent-text, var(--accent-strong)); }
.date-context small { color: var(--ink-60); }
.date-step, .date-today { border: 0; border-radius: 9px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.date-step:disabled { opacity: .3; cursor: default; }
.date-tabs { cursor: grab; user-select: none; }
.date-pause-gap { display: grid; align-content: center; flex: none; padding-inline: 8px; border-inline: 1px dashed var(--line); color: var(--ink-60); font-size: 12px; white-space: nowrap; }
.date-tabs.dragging, .date-tabs.dragging * { cursor: grabbing; }
.date-tab { border: 0; border-radius: 10px; background: transparent; color: var(--ink); cursor: pointer; transition: background-color 140ms ease, color 140ms ease; }
.day-number { color: var(--ink-60); }
.date-status { color: var(--ink-60); }
.date-tab.selected { background: var(--paper); color: var(--theme-strong-text, var(--tea)); box-shadow: inset 0 -2px var(--accent); }
.date-tab.today .day-number, .date-status.manual { color: var(--theme-accent-text, var(--accent-strong)); }
.date-tab.past:not(.selected) time { color: var(--ink-60); }
@media (hover: hover) { button:hover:not(:disabled) { background: var(--cream); }.date-tab.selected:hover { background: var(--paper); } }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 1px; }
button:active:not(:disabled) { background: var(--paper); }
.is-compact {
  .date-menu { display: block; position: relative; }
  .date-menu > summary { display: grid; place-items: center; list-style: none; }
  .date-menu > summary::-webkit-details-marker { display: none; }
  .date-menu-options { position: absolute; z-index: var(--z-popover); top: calc(100% + 4px); right: 0; display: grid; width: 192px; max-width: calc(100vw - 32px); gap: 4px; padding: 6px; }
  .date-menu-options button { display: flex; align-items: center; gap: 8px; min-height: var(--control-h); padding: 7px 8px; text-align: left; font: 13px/1.5 var(--font-b); }
  .date-menu-options button > svg { flex: none; }
}
@media (max-width: 640px) {
  .date-menu > summary { border-radius: 8px; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
  .date-menu > summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
  .date-menu[open] > summary { background: var(--paper); }
  .date-menu-options { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.12); }
  .date-menu-options button { border: 0; border-radius: 6px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
  .date-menu-options button:hover:not(:disabled) { background: var(--cream); }
  .date-menu-options button:disabled { opacity: .4; cursor: default; }
}
@media (prefers-reduced-motion: reduce) { .date-tab { transition: none; } }
</style>
<style scoped src="./plannerDateTabsDesktop.css"></style>
<style scoped src="./plannerDateTabsMobile.css"></style>

<style scoped>
.planner-dates.is-compact { display: flex; flex-direction: row-reverse; align-items: center; gap: 3px; margin: 0 -5px 10px; padding: 0 0 10px; border-bottom: 1px dashed var(--line); }
.is-compact .date-navigation { flex: none; padding: 0; margin: 0; }
.is-compact .date-context { display: none; }
.is-compact .date-actions { display: flex; flex-wrap: nowrap; gap: 0; }
.is-compact .date-step { display: grid; place-items: center; }
.is-compact .date-step, .is-compact .date-menu > summary { width: 28px; min-width: 28px; height: 34px; min-height: 34px; }
.is-compact .date-today { font-size: 12px; white-space: nowrap; }
.is-compact .date-strip { flex: 1; min-width: 0; }
.is-compact .date-tabs { min-width: 0; max-width: 100%; padding: 2px 4px; margin: 0; gap: 3px; scroll-padding-inline: 4px; scroll-snap-type: x mandatory; box-sizing: border-box; }
.is-compact .date-tabs.dragging { scroll-snap-type: none; }
.is-compact .date-tab { position: relative; display: grid; flex: 0 0 54px; place-items: center; min-width: 0; min-height: 48px; gap: 1px; padding: 4px; border: 0; scroll-snap-align: start; }
.is-compact .date-pause-gap { flex: 0 0 111px; box-sizing: border-box; justify-content: center; scroll-snap-align: start; }
.is-compact .date-tab.selected { box-shadow: none; background: var(--yellow); }
.is-compact .date-tab time { font: 800 16px var(--font-d); white-space: nowrap; }
.is-compact .day-number { font-size: 12px; white-space: nowrap; }
.is-compact .date-menu > summary { border-radius: 8px; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.is-compact .date-menu > summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.is-compact .date-menu[open] > summary { background: var(--paper); }
.is-compact .date-menu-options { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); box-shadow: 0 8px 24px rgba(var(--theme-shadow-rgb, 73, 59, 44), 0.12); }
.is-compact .date-menu-options button { border: 0; border-radius: 6px; background: transparent; color: var(--theme-strong-text, var(--tea)); cursor: pointer; }
.is-compact .date-menu-options button:hover:not(:disabled) { background: var(--cream); }
.is-compact .date-menu-options button:disabled { opacity: .4; cursor: default; }
.manual-date-dot { position: absolute; top: 5px; right: 5px; width: 6px; height: 6px; border-radius: 50%; background: #8E72A4; }
</style>

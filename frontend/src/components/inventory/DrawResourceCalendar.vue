<template>
  <div class="dc-weekdays" aria-hidden="true"><span v-for="day in '日一二三四五六'" :key="day">{{ day }}</span></div>
  <div ref="box" class="dc-scroll sh-report-scroll" role="group" aria-label="抽卡资源月历">
    <div class="dc-days">
      <span v-for="n in offset" :key="'b' + n" class="dc-cell is-blank" aria-hidden="true" />
      <button v-for="(day, idx) in days" :key="day.date" type="button" class="dc-cell" :class="{ 'is-selected': selected === idx, 'is-stale': !day.changes.length && !day.state }"
        :aria-pressed="selected === idx" :aria-label="label(day)" @click="emit('select', idx)">
        <time :datetime="day.date" class="dc-date sh-num"><b v-if="idx === 0 || day.date.endsWith('-01')">{{ Number(day.date.slice(5, 7)) }}月</b>{{ Number(day.date.slice(8)) }}<small v-if="!isPhone && day.coins != null && (day.changes.length || day.state)">{{ fmt(day.coins) }}</small></time>
        <span v-for="item in day.changes" :key="item.id" class="dc-row sh-num" :class="'is-' + item.id">
          <img v-if="item.icon" :src="item.icon" alt="" @load="showItemIcon" @error="hideFailedItemIcon" />
          <Star v-else :size="14" class="sh-fav-star" />
          <b :class="item.count > 0 ? 'sh-pos' : 'sh-neg'">{{ isPhone ? short(item.count) : signed(item.count) }}</b>
        </span>
        <span v-if="day.state" class="dc-state">{{ day.state }}</span>
      </button>
      <span v-for="n in (7 - (offset + days.length) % 7) % 7" :key="'e' + n" class="dc-cell is-blank" aria-hidden="true" />
    </div>
  </div>
</template>

<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { Star } from '@lucide/vue'
import { fmt, signed } from './inventoryLedger.js'
import { hideFailedItemIcon, showItemIcon } from '../../store/itemCatalog.js'
import { useViewportTier } from '../../composables/useViewportTier.js'

const props = defineProps({ days: { type: Array, required: true }, selected: Number })
const emit = defineEmits(['select'])
const { isPhone } = useViewportTier()
const box = ref(null)
const offset = computed(() => props.days.length ? new Date(props.days[0].date + 'T00:00:00Z').getUTCDay() : 0)

// 手机格子约 50px 宽：去掉千分位，过万写成 1.3万
function short(count) {
  const n = Math.abs(count)
  return (count > 0 ? '+' : '−') + (n >= 10000 ? Number((n / 10000).toFixed(1)) + '万' : n)
}
function label(day) {
  return `${day.label} ${day.dow}，${day.changes.map(item => item.name + signed(item.count)).join('，') || day.state || '没有记录'}`
}
function showSelected() {
  const cell = box.value?.querySelector('.is-selected')
  if (cell && box.value.scrollHeight > box.value.clientHeight) box.value.scrollTop = cell.offsetTop - box.value.offsetTop - box.value.clientHeight / 2
}
onMounted(showSelected)
watch([() => props.days[0]?.date, () => props.days.length], showSelected, { flush: 'post' })
</script>

<style scoped>
.dc-scroll { container-type: inline-size; border-radius: 0 0 13px 13px; }
.dc-weekdays, .dc-days { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.dc-weekdays { flex: none; padding-block: 5px; border-bottom: 1px solid var(--line); background: var(--cream); color: var(--ink-60); font-size: 12px; font-weight: 700; text-align: center; }
.dc-days { min-height: 100%; grid-auto-rows: minmax(70px, auto); gap: 1px; background: var(--line); }
.dc-cell { display: flex; flex-direction: column; align-items: flex-start; min-width: 0; padding: 5px 7px; border: 0; background: var(--surface); color: var(--ink); text-align: left; cursor: pointer; }
.dc-cell.is-blank, .dc-cell.is-stale { background: color-mix(in srgb, var(--cream) 55%, var(--surface)); }
.dc-cell.is-blank { cursor: default; }
.dc-cell.is-stale .dc-date { color: var(--ink-35); }
.dc-cell.is-selected { background: color-mix(in srgb, var(--yellow) 45%, var(--surface)); box-shadow: inset 0 0 0 2px var(--accent); }
.dc-cell:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: -3px; }
@media (hover: hover) { button.dc-cell:not(.is-selected):hover { background: color-mix(in srgb, var(--yellow) 20%, var(--surface)); } }
.dc-date { display: flex; white-space: nowrap; align-self: stretch; align-items: baseline; margin-bottom: 2px; color: var(--ink-60); font-size: 12px; line-height: 1.3; }
.dc-date b { margin-right: 3px; color: var(--theme-accent-text, var(--accent-strong)); }
.dc-row { display: flex; align-items: center; gap: 4px; height: 19px; font-size: 13px; white-space: nowrap; }
.dc-row img, .dc-row svg { flex: none; width: 17px; height: 17px; object-fit: contain; }
.dc-row svg { padding: 1px; }
.dc-row b { font-weight: 800; }
.dc-date small { margin-left: auto; font-size: 11px; }
.dc-state { color: var(--ink-60); font-size: 12px; }
@container (max-width: 630px) {
  .dc-date:has(b + small) { margin-inline: -3px; }
  .dc-date b + small { font-size: 10px; }
}
@media (min-width: 1200px) {
  .dc-weekdays { column-gap: 1px; overflow: hidden; scrollbar-gutter: stable; scrollbar-width: thin; }
}
@media (max-width: 1199px) { .dc-scroll { overflow: hidden; } }
@media (max-width: 767px) {
  .dc-days { grid-auto-rows: minmax(56px, auto); }
  .dc-cell { align-items: center; padding: 4px 0; }
  .dc-date { justify-content: center; margin-bottom: 1px; font-size: 11px; }
  .dc-row { gap: 1px; height: 16px; font-size: 11px; letter-spacing: -.2px; }
  .dc-row img, .dc-row svg { width: 13px; height: 13px; }
  .dc-state { font-size: 10.5px; }
}
@media (max-width: 379px) {
  .dc-row { font-size: 10px; letter-spacing: -.3px; }
  .dc-row img, .dc-row svg { width: 11px; height: 11px; }
}
</style>

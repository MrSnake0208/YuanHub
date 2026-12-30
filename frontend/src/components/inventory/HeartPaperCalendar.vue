<template>
  <section class="sh-card sh-report-panel hc-calendar">
    <div class="sh-card-head">
      <h3 class="sh-card-title">心纸月历</h3>
      <slot name="switch" />
      <div class="sh-tip-wrap sh-heart-tip hc-tip" @keydown.esc="showTip = false">
        <button type="button" class="sh-tip-btn" aria-label="月历说明" :aria-expanded="showTip" @click="showTip = !showTip"><CircleHelp :size="15" /></button>
        <div v-if="showTip" class="sh-tip-box">每天的数字和上一次盘点相比。盘点后记的获得算在记录当天。没有盘点也没有记录的日子留空。</div>
      </div>
    </div>
    <div class="hc-weekdays" aria-hidden="true"><span v-for="day in '日一二三四五六'" :key="day">{{ day }}</span></div>
    <div ref="grid" class="hc-grid-scroll sh-report-scroll" role="group" aria-label="心纸月历">
      <div class="hc-days">
        <span v-for="n in offset" :key="'b' + n" class="hc-cell is-blank" aria-hidden="true" />
        <button v-for="(row, idx) in days" :key="row.day" type="button" class="hc-cell" :class="['is-' + row.kind, { 'is-selected': row === selected }]"
          :aria-pressed="row === selected" :aria-label="label(row)" @click="emit('select', row.day)">
          <span class="hc-date sh-num"><b v-if="idx === 0 || row.day.endsWith('-01')">{{ Number(row.day.slice(5, 7)) }}月</b>{{ Number(row.day.slice(8)) }}<small v-if="row.kind === 'change'">{{ row.top.length }} 位</small></span>
          <template v-if="row.kind === 'change'">
            <span class="hc-nums sh-num">
              <span v-if="row.saved" class="sh-pos">+{{ fmt(row.saved) }}</span>
              <span v-if="row.used" class="sh-neg">−{{ fmt(row.used) }}</span>
            </span>
            <span class="hc-who" aria-hidden="true">
              <span v-for="item in row.top.slice(0, 3)" :key="item.id" class="sh-num">
                <HeartIcon :id="item.id" /><em>{{ AGENT_MAP[item.id]?.name || item.name }}</em><b :class="item.used ? 'sh-neg' : 'sh-muted'">{{ item.used ? '−' : '+' }}{{ item.amount }}</b>
              </span>
            </span>
          </template>
          <span v-else-if="row.kind !== 'stale'" class="hc-state">{{ row.kind === 'zero' ? '没变化' : '首次盘点' }}</span>
        </button>
        <span v-for="n in (7 - (offset + days.length) % 7) % 7" :key="'e' + n" class="hc-cell is-blank" aria-hidden="true" />
      </div>
    </div>
  </section>
</template>

<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { CircleHelp } from '@lucide/vue'
import { AGENT_MAP, dayInfo, fmt } from './inventoryLedger.js'
import HeartIcon from './HeartIcon.vue'

const props = defineProps({ days: { type: Array, required: true }, selected: Object })
const emit = defineEmits(['select'])
const showTip = ref(false)
const grid = ref(null)
const offset = computed(() => new Date(props.days[0].day + 'T00:00:00Z').getUTCDay())

function label(row) {
  const { label, dow } = dayInfo(row.day)
  const text = { stale: '没有盘点', base: '首次盘点', zero: '没有变化' }[row.kind]
    || [row.saved && '攒下 ' + row.saved, row.used && '养成 ' + row.used].filter(Boolean).join('，')
  return `${label} ${dow}，${text}`
}
// 时段较长时月历在框内滚动，打开先看到选中的那天。
function showSelected() {
  const box = grid.value, cell = box?.querySelector('.is-selected')
  if (!cell) return
  if (box.scrollHeight > box.clientHeight) {
    box.scrollTop += cell.getBoundingClientRect().top - box.getBoundingClientRect().top - (box.clientHeight - cell.offsetHeight) / 2
  } else if (box.clientHeight > window.innerHeight && cell.getBoundingClientRect().bottom > window.innerHeight) {
    cell.scrollIntoView({ block: 'center', behavior: 'instant' })
  }
}
onMounted(showSelected)
watch([() => props.days[0]?.day, () => props.days.length], showSelected, { flush: 'post' })
</script>

<style>
.hc-layout .hc-calendar .sh-card-head { justify-content: flex-start; gap: 4px 12px; padding: 5px 12px; }
.hc-calendar .sh-card-title { font-size: var(--fs-secondary); }
.hc-calendar .hc-tip { margin-left: auto; }
.hc-weekdays, .hc-days { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.hc-weekdays { flex: none; padding-block: 5px; border-bottom: 1px solid var(--line); background: var(--cream); color: var(--ink-60); font-size: 12px; font-weight: 700; text-align: center; }
.hc-days { min-height: 100%; grid-auto-rows: minmax(99px, 1fr); gap: 1px; background: var(--line); }
.hc-cell { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; min-width: 0; padding: 7px 9px; border: 0; background: var(--surface); color: var(--ink); text-align: left; cursor: pointer; }
.hc-cell.is-blank, .hc-cell.is-stale { background: color-mix(in srgb, var(--cream) 55%, var(--surface)); }
.hc-cell.is-blank { cursor: default; }
.hc-cell.is-stale .hc-date { color: var(--ink-35); }
.hc-cell.is-selected { background: color-mix(in srgb, var(--yellow) 45%, var(--surface)); box-shadow: inset 0 0 0 2px var(--accent); }
.hc-cell:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: -3px; }
@media (hover: hover) { button.hc-cell:not(.is-selected):hover { background: color-mix(in srgb, var(--yellow) 20%, var(--surface)); } }
.hc-date { display: flex; align-self: stretch; align-items: baseline; color: var(--ink-60); font-size: 12px; line-height: 1.3; }
.hc-date b { margin-right: 3px; color: var(--theme-accent-text, var(--accent-strong)); }
.hc-nums { display: flex; flex-wrap: wrap; gap: 0 8px; font-size: 17px; font-weight: 800; line-height: 1.25; }
.hc-state { color: var(--ink-60); font-size: 12px; }
/* 按格子剩余高度放 1–3 位；格子窄时去掉图标，保证名字完整 */
.hc-who { flex: 1; align-self: stretch; min-height: 0; container-type: size; overflow: hidden; }
.hc-who > span { display: flex; align-items: center; gap: 4px; height: 21px; font-size: 12px; white-space: nowrap; }
.hc-who .sh-ava { flex: none; width: 19px; height: 19px; }
.hc-who em { min-width: 0; overflow: hidden; color: var(--ink); font-style: normal; text-overflow: ellipsis; }
.hc-who b { margin-left: auto; }
@container (max-height: 62px) { .hc-who > span:nth-child(3) { display: none; } }
@container (max-height: 40px) { .hc-who > span:nth-child(2) { display: none; } }
@container (max-width: 84px) { .hc-who .sh-ava { display: none; } }
.hc-date small { margin-left: auto; font-size: 11px; }
@media (min-width: 1200px) {
  .hc-weekdays { column-gap: 1px; overflow: hidden; scrollbar-gutter: stable; scrollbar-width: thin; }
}
@media (max-width: 1199px) { .hc-grid-scroll { overflow: hidden; border-radius: 0 0 13px 13px; } }
@media (max-width: 767px) {
  .hc-days { grid-auto-rows: 58px; }
  .hc-cell { align-items: center; gap: 1px; padding: 4px 1px; text-align: center; }
  .hc-date { justify-content: center; font-size: 11px; }
  .hc-date small { display: none; }
  .hc-nums { flex-direction: column; align-items: center; font-size: 13px; line-height: 1.2; }
  .hc-state { font-size: 10.5px; }
  .hc-who { display: none; }
}
</style>

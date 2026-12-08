<template>
  <section class="overall-summary" aria-label="总体规划">
    <div class="overall-stats">
      <div><span class="overall-period-label">周期 <small v-if="preview && period !== '—'" class="overall-preview">预览</small></span><b class="overall-period">{{ period }}</b></div>
      <div><span>体力共需</span><b>{{ loading || unavailable || !timeline.length ? '—' : formatCount(stamina) }}</b></div>
      <div><span>五铢钱共需</span><b>{{ moneyLabel }}</b></div>
      <div><span>历练共</span><b>{{ loading || unavailable || !timeline.length ? '—' : formatCount(totalRuns) }}<small> 次</small></b></div>
    </div>
    <header class="overall-heading">
      <h3>每种历练要刷多少</h3>
      <div class="overall-range" role="group" aria-label="总体规划统计范围">
        <button type="button" :aria-pressed="range === 'all'" @click="range = 'all'">全部计划</button>
        <button type="button" :aria-pressed="range === 'remaining'" @click="range = 'remaining'">今天起剩余</button>
      </div>
      <div class="overall-info">
        <button ref="infoTrigger" type="button" aria-label="统计口径" :popovertarget="infoId"><Info :size="17" aria-hidden="true" /></button>
        <div :id="infoId" ref="infoPanel" popover="auto" class="overall-note" @beforetoggle="infoOpen = $event.newState === 'open'">
          <p v-if="estimated || preview">按当前库存估算。</p>
          <p v-if="range === 'remaining'">以北京时间 05:00 为日界线；从今天起统计原计划，包含今天全部次数，未扣已执行次数，也不重算。</p>
          <p v-else>统计整个周期，包含已过日期。计划次数不代表已执行。</p>
          <p>历练次数只统计历练；体力统计同期所有支出，明细见每日安排。五铢钱为整个清单目标需求。</p>
          <p v-if="moneyNote">{{ moneyNote }}。</p>
          <p v-if="cycleNote">{{ cycleNote }}</p>
        </div>
      </div>
    </header>
    <p v-if="loading" role="status">正在读取规划，请稍候。</p>
    <p v-else-if="unavailable" role="status">规划数据尚未准备好，请先处理上方的读取提示。</p>
    <template v-else>
      <p v-if="incomplete && timeline.length" class="overall-warning" role="status">{{ incomplete }}</p>
      <div v-if="scheduledGroups.length" class="overall-groups" :style="{ '--group-count': scheduledGroups.length }">
        <section v-for="group in scheduledGroups" :key="group.id" class="overall-group" :class="group.id">
          <h4><span>{{ group.name }}历练</span><small>共 <b>{{ formatCount(group.total) }}</b> 次</small></h4>
          <ul>
            <li v-for="stage in group.stages" :key="stage.level"><span>{{ stage.label }}</span><b>{{ formatCount(stage.count) }} <small>次</small></b></li>
          </ul>
        </section>
      </div>
      <ul v-if="idleGroups.length" class="overall-idle">
        <li v-for="group in idleGroups" :key="group.id">{{ group.name }}历练 <span>· 暂无安排</span></li>
      </ul>
    </template>
    <section class="overall-strategy">
      <div><h3>排期策略</h3><p>{{ conditionSummary }}</p></div>
      <button type="button" :disabled="strategyDisabled" @click="emit('strategy')"><SlidersHorizontal :size="15" aria-hidden="true" />调整与对比方案</button>
    </section>
  </section>
</template>

<script setup>
import { computed, ref, useId } from 'vue'
import { Info, SlidersHorizontal } from '@lucide/vue'
import { TRAINING_GROUPS } from '../../data/operatorTraining.js'
import { usePlannerPopoverPosition } from './usePlannerPopoverPosition.js'

const props = defineProps({ today: { type: String, required: true }, timeline: { type: Array, default: () => [] }, status: String,
  estimated: Boolean, preview: Boolean, awaitingRecalculation: Boolean, loading: Boolean, unavailable: Boolean,
  money: Number, moneyNote: String, cycleNote: String, conditionSummary: String, strategyDisabled: Boolean })
const emit = defineEmits(['strategy'])
const range = ref('all')
const infoId = 'planner-summary-' + useId()
const infoTrigger = ref(null), infoPanel = ref(null), infoOpen = ref(false)
usePlannerPopoverPosition(() => infoOpen.value ? infoTrigger.value : null, infoPanel)
const displayTimeline = computed(() => range.value === 'all' ? props.timeline : props.timeline.filter(day => day.date >= props.today))
const trainingSpends = computed(() => displayTimeline.value.flatMap(day => (day.planned?.spends || [])
  .filter(spend => !spend.custom && spend.kind === 'training' && spend.value > 0)))
const groups = computed(() => TRAINING_GROUPS.map(group => {
  const counts = new Map()
  for (const spend of trainingSpends.value) {
    if (spend.groupId !== group.id) continue
    counts.set(spend.stageLevel, (counts.get(spend.stageLevel) || 0) + spend.value)
  }
  const stages = [...counts].sort(([a], [b]) => a - b).map(([level, count]) => ({ level, count,
    label: group.id === 'experience' ? group.stages.find(stage => stage.level === level)?.name || `${level} 层` : `${level} 层` }))
  return { id: group.id, name: group.name, stages, total: stages.reduce((sum, stage) => sum + stage.count, 0) }
}))
const scheduledGroups = computed(() => groups.value.filter(group => group.total > 0))
const idleGroups = computed(() => groups.value.filter(group => group.total === 0))
const stamina = computed(() => displayTimeline.value.reduce((sum, day) => sum + (day.planned?.spends || []).reduce((total, spend) => total + spend.value * spend.costPer, 0), 0))
const totalRuns = computed(() => groups.value.reduce((sum, group) => sum + group.total, 0))
const moneyLabel = computed(() => props.loading || props.unavailable || props.money == null ? '—' : formatCount(props.money))
const shortDate = date => date?.slice(5).split('-').map(Number).join('/')
const period = computed(() => {
  if (props.loading || props.unavailable || !displayTimeline.value.length) return '—'
  const start = displayTimeline.value[0].date
  const end = displayTimeline.value.at(-1).date
  const year = end.slice(0, 4)
  return shortDate(start) + ' – ' + (start.slice(0, 4) === year ? '' : year + '/') + shortDate(end)
})
const incomplete = computed(() => {
  if (props.status === 'paused') return ''
  if (props.status === 'invalid') return '日程有问题，这里只统计已排出的部分。'
  if (props.timeline.some(day => day.date >= props.today && (day.errors?.length || day.paused))) return '日程存在错误或暂停，以下仅汇总已列出的安排。'
  if (props.awaitingRecalculation) return '日程有待重算的修改，以下为当前已列出安排的合计。'
  if (props.status !== 'complete') return '当前规划尚未覆盖全部培养缺口，以下仅汇总已生成的安排。'
  return ''
})
function formatCount(value) { return value.toLocaleString('zh-CN') }
</script>

<style scoped>
.overall-summary { min-width: 0; color: var(--ink); }
.overall-stats { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); border: 1px solid var(--line); border-radius: 16px; background: var(--cream); }
.overall-stats div { display: grid; gap: 2px; padding: 10px 14px; }
.overall-stats div + div { border-inline-start: 1px solid var(--line); }
.overall-stats span, small { color: var(--ink-60); font-size: 13px; }
.overall-stats b { font: 900 clamp(18px, 2.1vw, 28px)/1.2 var(--font-d); overflow-wrap: anywhere; }
.overall-period-label { display: flex; align-items: center; gap: 6px; }
.overall-preview { padding: 1px 6px; border-radius: 8px; background: var(--surface); font-size: 12px; }
.overall-stats .overall-period { font-size: clamp(16px, 1.55vw, 24px); align-self: center; white-space: nowrap; }
.overall-heading, .overall-strategy { display: flex; align-items: center; gap: 10px; margin-block: 16px 10px; }
h3 { margin: 0; font: 900 20px/1.3 var(--font-s); }
.overall-range { display: flex; padding: 2px; border: 1px solid var(--line); border-radius: 9px; background: var(--cream); }
button { display: inline-flex; align-items: center; gap: 6px; min-height: var(--control-h-sm); padding: 0 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: 700 13px var(--font-b); cursor: pointer; }
button:disabled { opacity: .5; cursor: not-allowed; }
.overall-range button { border: 0; background: transparent; color: var(--ink-60); white-space: nowrap; }
.overall-range button[aria-pressed="true"] { background: var(--surface); color: var(--ink); }
.overall-info button { display: inline-grid; place-items: center; width: var(--control-h-sm); height: var(--control-h-sm); padding: 0; border-radius: 50%; }
.overall-note { position: fixed; inset: auto; visibility: hidden; box-sizing: border-box; margin: 0; width: max-content; max-width: min(440px, calc(100vw - 16px)); overflow-y: auto; padding: 10px 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); color: var(--ink); font-size: 14px; }
.overall-note p { margin: 6px 0; }
.overall-warning { color: var(--theme-danger-text, var(--rouge)); font-size: 14px; }
.overall-groups { display: grid; grid-template-columns: repeat(var(--group-count), minmax(0, 1fr)); gap: 12px; }
.overall-group { --channel: #C58B43; min-width: 0; padding: 12px; border: 1px solid var(--line); border-top: 4px solid var(--channel); border-radius: 14px; background: var(--theme-surface, var(--surface)); }
.overall-group.yy { --channel: #8E72A4; }
.overall-group.ds { --channel: #668FA7; }
.overall-group.fh { --channel: #B76D58; }
.overall-group h4 { display: flex; align-items: center; justify-content: space-between; gap: 6px; margin: 0; padding-bottom: 8px; border-bottom: 1px solid var(--line); font: 800 15px var(--font-b); }
.overall-group h4 small { text-align: right; white-space: nowrap; }
.overall-group ul { margin: 10px 0 0; padding: 0; list-style: none; }
.overall-group li { display: flex; justify-content: space-between; gap: 8px; padding: 8px 0; border-bottom: 1px dashed var(--line); font-size: 14px; }
.overall-group li:last-child { border-bottom: 0; }
.overall-group li span { color: color-mix(in srgb, var(--channel) 72%, var(--ink)); font-weight: 700; }
.overall-group li b { font-family: var(--font-d); }
.overall-idle { display: flex; flex-wrap: wrap; gap: 8px; margin: 8px 0 0; padding: 0; list-style: none; }
.overall-idle li { padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; font-size: 13px; }
.overall-idle span { color: var(--ink-60); }
.overall-strategy { justify-content: space-between; padding: 14px; border: 1px solid var(--line); border-radius: 14px; background: var(--theme-surface, var(--surface)); }
.overall-strategy p { margin: 4px 0 0; color: var(--ink-60); font-size: 14px; }
@media (max-width: 1199px) { .overall-groups { grid-template-columns: repeat(min(2, var(--group-count)), minmax(0, 1fr)); } }
@media (max-width: 767px) {
  .overall-stats { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .overall-stats div { padding-inline: 10px; }
  .overall-stats .overall-period { font-size: clamp(14px, 4vw, 18px); }
  .overall-stats div:nth-child(3) { border-inline-start: 0; }
  .overall-stats div:nth-child(n+3) { border-top: 1px solid var(--line); }
  .overall-heading { flex-wrap: wrap; }
  .overall-heading h3 { flex-basis: 100%; }
  .overall-groups { grid-template-columns: minmax(0, 1fr); }
  .overall-strategy { align-items: stretch; flex-direction: column; }
}
</style>

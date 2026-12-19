<template>
  <section class="exact-planner" :class="{ embedded }" aria-labelledby="exact-planner-title">
    <div class="exact-heading">
      <div class="exact-heading-copy"><h3 id="exact-planner-title">{{ input?.objective === 'coins' ? '目标期限内的方案' : '方案对比' }}</h3><p class="exact-description">{{ description }}</p></div>
      <div class="exact-controls exact-toolbar" :class="{ 'has-alternatives': canExploreAlternatives }">
        <label class="exact-time-limit">每个方案计算时限<PlannerSelect v-model="seconds" class="exact-seconds-select" label="每个方案计算时限" numeric :menu-width="104" :options="timeLimitOptions" :disabled="busy || disabled" /></label>
        <button v-if="busy" type="button" class="exact-calculate" @click="cancel"><X :size="15" aria-hidden="true" />取消剩余计算</button>
        <button v-else type="button" class="exact-calculate" :class="{ primary: !canExploreAlternatives }" :disabled="disabled || !input" @click="calculate('comparison')"><Calculator :size="15" aria-hidden="true" />{{ Object.keys(results).length ? '重新计算方案' : '计算更优方案' }}</button>
        <button v-if="canExploreAlternatives" type="button" class="primary exact-explore" :disabled="disabled || busy" @click="calculate('alternatives')"><Calculator :size="15" aria-hidden="true" />计算期限与补足方案</button>
      </div>
    </div>
    <p v-if="$slots['calculation-note']" class="exact-help exact-calculation-note"><slot name="calculation-note" /></p>
    <p class="exact-help exact-date-help">{{ input?.objective === 'coins' ? `对比起点：${dateLabel}；按当前库存独立试算，不改写日程。` : `对比起点：${dateLabel}；${dateSelectionHint}` }}</p>
    <p v-if="busy || message" class="exact-status" :class="{ 'is-computing': busy }" role="status" aria-atomic="true">{{ busy ? progress : message }}</p>
    <PlannerDeadlineTrack v-if="visitedDays.length" :groups="dayGroups" :results="results" :selected="selectedAlternative"
      :target-days="input.dates.length" :extra-limit="PLANNER_RULES.maxDailyExtraStamina" @select="selectedAlternative = selectedId = $event" />
    <dialog ref="applyDialog" class="alternative-dialog" aria-labelledby="alternative-apply-title"><h3 id="alternative-apply-title">采用补足日程</h3><p>将从规划起始日替换今天及后续日程，包括原手工安排。请确认能在每日安排中取得所需额外体力，并接受购买和派遣调整。</p><p v-if="applyingScenario">需额外体力 {{ results[applyingScenario.id]?.solution?.requiredExtra || 0 }} · 累计白金币 {{ results[applyingScenario.id]?.solution?.totalCoins || 0 }}</p><div class="exact-controls"><button autofocus @click="applyDialog.close()">取消</button><button class="primary" :disabled="disabled || busy" @click="confirmAlternative">确认采用</button></div></dialog>
    <div class="exact-comparisons" role="radiogroup" aria-label="方案">
      <article v-for="scenario in scenarioCards" :key="scenario.id" class="exact-result" :class="{ selected: chosen?.id === scenario.id, featured: scenario.id === 'minimum-coins' || scenario.id.startsWith('deadline-'), computing: activeId === scenario.id }" :aria-label="scenario.title">
        <header class="exact-result-heading">
          <h4><label class="plan-choice">
            <input :checked="chosen?.id === scenario.id" type="radio" @change="selectedId = scenario.id" name="planner-comparison" :value="scenario.id" :disabled="busy || !selectable(scenario)" />
            {{ compactTitle(scenario) }}
          </label></h4>
          <span v-if="scenario.id === 'minimum-coins'" class="exact-result-tag">目标方案</span>
          <span v-else-if="scenario.id === currentId" class="exact-result-tag">当前设置</span>
        </header>
        <p v-if="scenario.id === 'minimum-coins'" class="exact-help exact-policy">每日购买次数可不同</p>
        <p v-if="scenario.input.objective === 'extra'" class="exact-help exact-policy">{{ scenario.input.reduceDispatch ? '可减少派遣，' : '' }}保留当前每日购买 {{ scenario.input.preferences?.purchaseCount || 0 }} 次，优先利用可用储备。额外补充每日最多 {{ PLANNER_RULES.maxDailyExtraStamina }} 体力（估算），需在建议日期到账。</p>
        <p v-if="scenario.result" class="exact-proof" :class="scenario.result.status" role="status">{{ scenario.input.feasibilityOnly && scenario.result.solution ? '可完成，尚未确认最优' : resultLabel(scenario.result) }}</p>
        <p v-else-if="errors[scenario.id]" class="exact-error" role="alert">{{ errors[scenario.id] }}</p>
        <p v-else class="exact-proof" :class="{ pending: activeId === scenario.id }">{{ activeId === scenario.id ? '正在计算…' : busy ? '等待计算' : scenario.summary ? '快速估算 · 未确认最优' : '尚未计算' }}</p>
        <p v-if="scenario.result?.status === 'infeasible'" class="exact-help">{{ scenario.result.horizon }} 天内{{ scenario.input.objective === 'extra' ? '在每日补充上限内仍无法完成，可延长期限或调整培养与派遣。' : '无法满足全部约束（每日最多购买 8 次）。' }}</p>
        <dl v-if="scenario.summary" class="exact-metrics" :aria-label="scenario.result?.solution ? '计算结果' : '快速估算，未确认最优'">
          <div><dt>预计备齐</dt><dd>{{ scenario.summary.etaDays }}<small>天</small></dd></div>
          <div><dt>累计白金币</dt><dd>{{ scenario.summary.totalCoins.toLocaleString() }}</dd></div>
          <div v-if="scenario.input.objective === 'extra'" class="exact-extra"><dt>还需额外体力</dt><dd>{{ scenario.summary.requiredExtra.toLocaleString() }}</dd></div>
        </dl>
        <p v-if="scenario.summary" class="plan-date">
          <template v-if="scenario.purchaseCount != null">{{ scenario.purchaseCount ? '每日购买 ' + scenario.purchaseCount + ' 次' : '不购买体力' }} · </template>
          {{ scenario.summary.etaDays ? '预计 ' + scenario.input.dates[scenario.summary.etaDays - 1] + ' 备齐' : '材料已备齐' }}
        </p>
        <label v-if="scenario.id === currentId && scenario.result?.solution" class="apply-optimized">
          <input v-model="useOptimized" type="checkbox" :disabled="busy || disabled" @change="selectedId = scenario.id" />使用按当前设置重新计算的日程
        </label>
        <p v-if="!scenario.result && scenario.summary && busy" class="exact-help">以上为快速估算，未确认最优。</p>
        <p v-if="scenario.estimateSlower" class="exact-help">快速估算没有找到比零额外投入更快的安排，可进一步计算确认。</p>
        <p v-else-if="!scenario.result && !scenario.summary && !errors[scenario.id] && !scenario.id.startsWith('deadline-') && scenario.input.objective !== 'coins'" class="exact-help">快速估算未找到可行方案，可进一步计算确认。</p>
        <template v-if="scenario.result?.solution">
          <p v-if="scenario.result.objective === 'overall' && scenario.result.status !== 'optimal'" class="exact-help">最短至少 {{ scenario.result.lowerBound }} 天。</p>
          <p v-if="scenario.result.objective === 'priority'" class="exact-help">{{ agentCompletionLabel(scenario.result) }}</p>
          <details v-if="scenario.result.solution.reserveUsage?.length" class="reserve-summary"><summary>储备：已领取 {{ scenario.result.solution.totalReserveUsed }} · 未领取 {{ scenario.result.solution.totalReserveUnused }}</summary><ul><li v-for="source in scenario.result.solution.reserveUsage" :key="source.id">{{ source.name }} · {{ source.amount }} 体力 · {{ source.usedDate ? source.usedDate + ' 整笔领取' : '未领取' }}</li></ul><p class="exact-help">每条仅领取一次。未领取项未计入日程；已确认费用最低时，剩余储备无法再降低白金币。</p></details>
          <p v-if="scenario.id.startsWith('deadline-') && scenario.input.objective === 'coins'" class="exact-help">{{ purchaseDifference(scenario.result) }}</p>
          <div class="exact-result-actions">
            <details class="exact-schedule">
              <summary>查看每日安排（{{ scenario.result.solution.timeline.length }} 天）</summary>
              <ol class="exact-days"><li v-for="group in scenario.scheduleGroups" :key="group.date">
                <strong>{{ group.date }}<template v-if="group.days > 1"> 至 {{ group.date.slice(0, 4) === group.endDate.slice(0, 4) ? group.endDate.slice(5) : group.endDate }} · {{ group.days }} 天</template><small v-if="group.manual"> · 固定来源或手工日</small></strong>
                <p>{{ group.spends }}</p>
                <p v-if="group.extra" class="exact-help">{{ group.extra }}</p>
                <p v-if="group.reserve" class="exact-help">领取储备：{{ group.reserve }}</p>
                <p v-if="group.dispatch" class="exact-help">{{ group.dispatch }}</p>
                <small>{{ group.totals }}</small>
              </li></ol>
            </details>
          </div>
        </template>
      </article>
    </div>
  </section>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { Calculator, X } from '@lucide/vue'
import { createExactComparisonRunner } from '../../data/exactPlannerRunner.js'
import { exactComparisonScenarios, exactDeadlineAlternatives } from '../../data/exactPlannerComparison.js'
import PlannerDeadlineTrack from './PlannerDeadlineTrack.vue'
import PlannerSelect from './PlannerSelect.vue'
import { PLANNER_RULES, PURCHASE_CUMULATIVE } from '../../data/cultivationPlanner.js'
import { estimateExactPlanner } from '../../data/exactPlanner.js'
import { addCalendarDays } from '../../utils/businessDay.js'
const props = defineProps({ input: Object, embedded: Boolean, disabled: Boolean, dateLabel: String, dateSelectionHint: { type: String, default: '可在下方日期栏切换起点。' }, agentNames: { type: Object, default: () => ({}) } })
const emit = defineEmits(['apply', 'apply-alternative', 'keep'])
const timeLimitOptions = [30, 60, 120].map(value => ({ value, label: value + ' 秒' }))
const seconds = ref(30), busy = ref(false), results = ref({}), errors = ref({}), activeId = ref(''), message = ref(''), progress = ref('')
let resultInput = '', runningScenarios = []
const comparisonScenarios = computed(() => { const items = exactComparisonScenarios(props.input); return props.input?.objective === 'coins' ? [...items.filter(item => item.id === 'minimum-coins'), ...items.filter(item => item.id !== 'minimum-coins')] : items })
const canExploreAlternatives = computed(() => props.input?.objective === 'coins' && Object.values(results.value).some(result => result.status === 'infeasible'))
const alternativeScenarios = computed(() => exactDeadlineAlternatives(props.input))
const selectedAlternative = ref(''), visitedDays = ref([]), applyingScenario = ref(null), applyDialog = ref(null)
const dayGroups = computed(() => visitedDays.value.map(days => {
  const items = alternativeScenarios.value.filter(item => item.input.dates.length === days)
  const solutions = items.filter(item => results.value[item.id]?.solution)
  const computing = items.some(item => item.id === activeId.value)
  const done = items.every(item => results.value[item.id] || errors.value[item.id])
  return { days, solutions, state: computing ? 'computing' : solutions.length ? 'ready' : done && items.every(item => results.value[item.id]?.status === 'infeasible') ? 'infeasible' : 'unknown' }
}))
const scenarios = computed(() => [...comparisonScenarios.value.filter(item => !(visitedDays.value.length && results.value[item.id]?.status === 'infeasible')), ...alternativeScenarios.value.filter(item => item.id === selectedAlternative.value && results.value[item.id]?.solution)])
function requestAlternative(scenario) { applyingScenario.value = scenario; applyDialog.value?.showModal() }
function confirmAlternative() {
  if (!props.disabled && !busy.value && resultInput === JSON.stringify(props.input)) emit('apply-alternative', results.value[applyingScenario.value.id])
  applyDialog.value?.close()
}

const estimates = computed(() => Object.fromEntries(comparisonScenarios.value.filter(scenario => scenario.input.objective !== 'coins').map(scenario => [scenario.id, estimateExactPlanner(scenario.input)])))
function groupSchedule(solution, showExtra) {
  const groups = []
  for (const day of solution.timeline) {
    const { date, manual, planned: { spends, gains }, totals } = day
    const lines = {
      spends: spends.filter(spend => spend.value > 0).map(spend => `${spend.label} ×${spend.value}`).join('；') || '无需刷取',
      extra: showExtra ? `购买 ${gains.find(g => g.id === 'buy')?.value || 0} 次 · 需补充体力 ${gains.find(g => g.id === 'required-extra')?.value || 0}` : '',
      reserve: gains.filter(g => g.id.startsWith('planner-reserve-')).map(g => `${g.label} ${g.value} 体力`).join(' · '),
      dispatch: (solution.dispatchReductions || []).filter(change => change.date === date).map(change => `${change.label}减少 ${change.count} 次`).join(' · '),
      totals: `体力 ${totals.spends} / ${totals.gains} · 当日结余 ${totals.balance} · 白金币 ${totals.coinsSpent}`
    }
    const signature = JSON.stringify(lines), previous = groups.at(-1)
    if (previous && previous.manual === manual && previous.signature === signature && addCalendarDays(previous.endDate, 1) === date) {
      previous.endDate = date; previous.days++
    } else groups.push({ date, endDate: date, days: 1, manual, signature, ...lines })
  }
  return groups
}
const scenarioCards = computed(() => scenarios.value.map(scenario => {
  const result = results.value[scenario.id]
  const estimate = !result && !errors.value[scenario.id] ? estimates.value[scenario.id] : null
  const baseline = results.value['purchase-0']?.solution || estimates.value['purchase-0']
  const estimateSlower = scenario.purchaseCount > 0 && estimate && baseline && estimate.etaDays > baseline.etaDays
  return { ...scenario, result, estimateSlower, summary: result?.solution || (estimateSlower ? null : estimate),
    scheduleGroups: result?.solution ? groupSchedule(result.solution, scenario.id.startsWith('deadline-')) : [] }
}))
const selectedId = ref(''), useOptimized = ref(false)
const currentId = computed(() => props.input?.objective === 'coins' ? '' : props.input?.preferences?.routinePeriods?.length
  ? 'current-routine' : 'purchase-' + (props.input?.preferences?.purchaseCount || 0))
function selectable(scenario) {
  if (scenario.id === currentId.value) return true
  if (props.input?.objective === 'coins') return scenario.id.startsWith('deadline-') && !!scenario.result?.solution
  return !!scenario.summary?.timeline?.length
}
const chosen = computed(() => scenarioCards.value.find(item => item.id === (selectedId.value || currentId.value) && selectable(item)))
const keepCurrent = computed(() => chosen.value?.id === currentId.value && !(useOptimized.value && chosen.value?.result?.solution))
const canAdopt = computed(() => !busy.value && (!chosen.value || keepCurrent.value || !props.disabled))
const adoptLabel = computed(() => !chosen.value || keepCurrent.value ? '保持当前方案并关闭' : '采用「' + compactTitle(chosen.value) + '」')
function adopt() {
  if (!canAdopt.value) return
  const scenario = chosen.value
  if (!scenario || keepCurrent.value) { emit('keep'); return }
  if (scenario.id.startsWith('deadline-')) { requestAlternative(scenario); return }
  if (scenario.result) { applyResult(scenario); return }
  // 快速估算也提供逐日日程，交由原采用流程复核日期、手工日和材料。
  emit('apply', { status: 'feasible', objective: scenario.input.objective, solution: scenario.summary,
    comparisonInputKey: JSON.stringify(props.input), comparisonId: scenario.id, inputKey: JSON.stringify(scenario.input),
    horizon: scenario.input.dates.length, solver: 'greedy' })
}
defineExpose({ canAdopt, adoptLabel, adopt })
function compactTitle(scenario) { return scenario.title.startsWith('当前设置 · ') ? scenario.title.slice('当前设置 · '.length) : scenario.title }
const description = computed(() => props.input?.objective === 'coins' ? '先寻找最低白金币方案，再与固定购买档位对照；储备按各自的领取规则参与计算。'
  : props.input?.objective === 'priority' ? '按养成清单顺序优先完成，比较不同购买档位。' : '以整张清单最早备齐为目标，比较不同购买档位。')
function resultLabel(result) { return result.status === 'optimal'
  ? result.objective === 'extra' ? '当前条件下补充体力最少' : result.objective === 'coins' ? '当前条件下白金币支出最低' : result.objective === 'priority' ? '按清单顺序优先完成的最优方案' : '当前条件下完成时间最短'
  : ({ feasible: '可完成，尚未确认最优', infeasible: '按当前条件，期限内无法完成', unknown: '暂未找到可行方案，无法判断是否可完成' }[result.status] || '计算结束') }
function agentCompletionLabel(result) { return Object.entries(result.solution?.agentDays || {}).map(([id, days]) => `${props.agentNames[id] || id}：${days} 天`).join('；') }
const runner = createExactComparisonRunner(() => new Worker(new URL('../../workers/exactPlanner.worker.js', import.meta.url), { type: 'module' }), data => {
  if (resultInput !== JSON.stringify(props.input)) return
  const scenario = runningScenarios.find(item => item.id === data.id)
  if (data.type === 'complete') { busy.value = false; activeId.value = ''; message.value = '本次计算结束，请查看各方案结果。'; return }
  if (data.type === 'start') { if (data.id.startsWith('deadline-') && !visitedDays.value.includes(scenario.input.dates.length)) visitedDays.value.push(scenario.input.dates.length); activeId.value = data.id; progress.value = `正在计算${scenario.title}…`; return }
  if (data.type === 'progress') { progress.value = `${scenario.title}：${data.message}`; return }
  if (data.type === 'result') results.value[data.id] = { ...data.result, inputKey: JSON.stringify(scenario.input), comparisonInputKey: resultInput, comparisonId: data.id }
  else if (data.type === 'error') errors.value[data.id] = data.message
})
function purchaseDifference(result) {
  const days = result.solution.etaDays
  const daily = PURCHASE_CUMULATIVE[props.input?.preferences?.purchaseCount || 0]
  const delta = result.solution.totalCoins - daily * days
  return `相对相同 ${days} 天每天购买 ${props.input?.preferences?.purchaseCount || 0} 次的预算，${delta >= 0 ? '增加' : '减少'} ${Math.abs(delta)} 白金币；原预算不代表可完成。`
}
function calculate(kind = 'comparison') {
  if (props.disabled || busy.value || !props.input) return
  const selected = kind === 'alternatives' ? alternativeScenarios.value : comparisonScenarios.value
  if (!selected.length) return
  for (const scenario of selected) { delete results.value[scenario.id]; delete errors.value[scenario.id] }
  if (kind === 'alternatives') { visitedDays.value = []; selectedAlternative.value = '' }
  useOptimized.value = false
  message.value = ''; busy.value = true
  resultInput = JSON.stringify(props.input); runningScenarios = JSON.parse(JSON.stringify(selected))
  const solverUrl = new URL((import.meta.env.BASE_URL || '/') + 'solver/highs-1.15.3/highs.mjs', window.location.origin).href
  runner.run(runningScenarios, solverUrl, seconds.value * 1000)
}
function cancel() { runner.cancel(); busy.value = false; activeId.value = ''; message.value = '已取消剩余计算，已完成的结果仍可查看；原日程保留。' }
function applyResult(scenario) { if (!busy.value && !props.disabled && resultInput === JSON.stringify(props.input)) emit('apply', results.value[scenario.id]) }
watch(() => JSON.stringify(props.input), () => { selectedId.value = ''; useOptimized.value = false; runner.cancel(); busy.value = false; results.value = {}; errors.value = {}; activeId.value = ''; message.value = ''; visitedDays.value = []; selectedAlternative.value = ''; applyDialog.value?.close() })
onBeforeUnmount(() => runner.cancel())
</script>

<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.alternative-dialog { border: 1px solid var(--planner-line); border-radius: 18px; background: var(--surface); color: var(--ink); }.alternative-dialog::backdrop { background: var(--theme-wash-strong, rgba(73,59,44,.5)); }

.exact-planner { border: 1px solid var(--planner-line); border-radius: 12px; background: var(--surface); color: var(--ink); }
.exact-planner.embedded { margin-top: 16px; border-radius: 18px; background: var(--theme-surface, var(--surface)); }
.exact-planner .exact-result { position: relative; border: 1px solid var(--line); border-left: 4px solid var(--accent); border-radius: 12px; background: var(--cream); }
.exact-planner .exact-result.selected { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
.exact-result:focus-within { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
.exact-result .plan-choice, .exact-result .apply-optimized { display: flex; align-items: center; gap: 10px; cursor: pointer; }
.exact-result .plan-choice { font: 900 17px/1.4 var(--font-s); }
.plan-choice::after { content: ''; position: absolute; inset: 0; }
.plan-choice:has(:disabled)::after { cursor: default; }
.plan-choice input { margin: 0; width: 18px; height: 18px; accent-color: var(--tea); }
.exact-result details, .apply-optimized { position: relative; }
.apply-optimized { margin-top: 8px; }
.plan-date { padding-top: 8px; border-top: 1px dashed var(--line); color: var(--ink-60); font-size: var(--fs-secondary); }
.exact-result .exact-metrics { background: transparent; padding: 0; margin: 8px 0; }
.exact-result .exact-metrics dd { font: 800 24px var(--font-d); color: var(--ink); }
.exact-calculation-note { color: var(--ink-60); overflow-wrap: anywhere; }
.exact-result-tag { border: 1px solid var(--planner-line); border-radius: 5px; color: var(--theme-accent-text, var(--accent-strong)); background: var(--surface); }
.exact-proof { color: var(--ink-60); }
.exact-proof.optimal { color: var(--theme-strong-text, var(--tea)); }
.exact-proof.infeasible, .exact-error { color: var(--theme-danger-text, var(--rouge)); }
.exact-proof.feasible, .exact-proof.pending { color: var(--theme-accent-text, var(--accent-strong)); }
.exact-proof::before { content: ''; border-radius: 50%; background: currentColor; }
.exact-result.featured { border: 1px solid var(--accent); border-left: 3px solid var(--accent); }
h4 { color: var(--theme-strong-text, var(--tea)); }
h3 { color: var(--theme-strong-text, var(--tea)); }
button { border: 1px solid var(--planner-line); border-radius: 8px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); }
button { cursor: pointer; }
button.primary { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
@media (hover: hover) and (pointer: fine) { button:hover:not(:disabled) { filter: brightness(1.1); } }
button:disabled { opacity: .55; cursor: default; }
button:focus-visible, summary:focus-visible { outline: 2px solid var(--theme-focus, var(--brand-blue)); outline-offset: 3px; }
.exact-status, .exact-result { background: var(--cream); border-left: 3px solid var(--accent); }
.exact-metrics dt { color: var(--ink-60); }
.exact-metrics dd { color: var(--theme-strong-text, var(--tea)); }
.exact-metrics .exact-extra { border-top: 1px dashed var(--planner-line); }
.exact-extra dd { color: var(--theme-accent-text, var(--accent-strong)); }
summary { cursor: pointer; }
.exact-days li { border-bottom: 1px solid var(--planner-line); }
@media (max-width: 767px) {
  .exact-time-limit { color: var(--ink-60); }
  button:active:not(:disabled) { filter: brightness(.95); }
  .exact-status { border-left-width: 2px; border-radius: 0 6px 6px 0; color: var(--ink-60); }
  .exact-status.is-computing { color: var(--theme-accent-text, var(--accent-strong)); }
  .exact-result { border: 1px solid var(--planner-line); border-radius: 10px; background: var(--surface); }
  .exact-result.featured { border: 1px solid var(--accent); box-shadow: inset 3px 0 0 var(--accent); }
  .exact-result.computing { border-color: var(--accent); }
  .exact-result-tag { background: var(--cream); }
  .exact-policy { color: var(--ink-60); }
  .exact-metrics { border-radius: 6px; background: color-mix(in srgb, var(--paper) 48%, var(--surface)); }
  .exact-metrics > div + div:not(.exact-extra) { border-left: 1px solid var(--planner-line); }
  .exact-result-actions { border-top: 1px solid var(--planner-line); }
  .exact-schedule > summary { color: var(--theme-strong-text, var(--tea)); }
  .exact-schedule summary small { color: var(--ink-60); }
  .reserve-summary { border-top: 1px dashed var(--planner-line); }
  .exact-days li > small { color: var(--ink-60); }
  .alternative-dialog { border-radius: 12px; }
}
</style>
<style scoped src="./plannerExactOptimizerDesktop.css"></style>
<style scoped src="./plannerExactOptimizerMobile.css"></style>

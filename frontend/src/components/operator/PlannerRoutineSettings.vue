<template>
  <section v-if="!editorOnly" class="condition-module" aria-labelledby="routine-settings-title">
    <header class="condition-module-heading"><h3 id="routine-settings-title">我的日常安排</h3></header>
    <div class="condition-summary-grid">
      <button type="button" class="condition-summary-card" aria-haspopup="dialog" :disabled="disabled" @click="open('preferences')">
        <span class="condition-summary-icon"><CalendarClock :size="22" aria-hidden="true" /></span>
        <span class="condition-summary-copy"><b>派遣与购买体力</b><span>{{ dispatchSummary(effectivePreferences) }} · 购买体力 {{ effectivePreferences.purchaseCount }} 次</span></span>
        <ChevronRight :size="18" aria-hidden="true" />
      </button>
      <button type="button" class="condition-summary-card" aria-haspopup="dialog" :disabled="disabled" @click="open('levels')">
        <span class="condition-summary-icon"><Layers :size="22" aria-hidden="true" /></span>
        <span class="condition-summary-copy"><b>目前能刷的关卡</b><span>{{ levelSummary }}</span></span>
        <ChevronRight :size="18" aria-hidden="true" />
      </button>
      <slot name="cards" />
    </div>
    <slot />
  </section>
  <slot v-else name="trigger" :open="() => open('preferences')" />
    <PlannerSettingsPanel :open="Boolean(editor)" :title="editor === 'preferences' ? '派遣与购买体力' : '目前能刷的关卡'" :description="editor === 'preferences' ? '按所选日期调整，手工安排的次数不变。' : '保存为这个账号能稳定刷取的最高关卡。'" :save-label="editor === 'preferences' && today ? prepared ? '确认保存' : '预览影响' : '保存'" :today-gain="editor === 'preferences' && fromDate === today ? (draftPreferences.purchaseCount || 0) * PLANNER_RULES.purchaseStamina : 0" :dirty="dirty" :busy="busy" :error="localError || (stale ? '当前设置已更新，请关闭后重新打开，再进行修改。' : '')" :save-disabled="disabled || stale || !dirty" @close="close" @save="save">
      <fieldset v-if="editor === 'preferences'" class="routine-fields" :disabled="disabled || busy || stale">
        <legend class="sr-only">派遣与购买体力</legend>
        <details v-if="preferences.routinePeriods?.length"><summary>已设置的日期安排</summary><button v-for="(period, index) in preferences.routinePeriods" :key="period.fromDate" type="button" class="routine-period" :disabled="period.fromDate > lastDate || (preferences.routinePeriods[index + 1]?.fromDate || '9999-12-31') <= today" @click="selectPeriod(index)">{{ period.fromDate }} 起 · {{ dispatchSummary(routineForDate(period)) }} · 购买 {{ period.purchaseCount }} 次</button></details>
        <div v-for="field in preferenceFields" :key="field.key" class="routine-field">
          <div>
            <label :for="'pref-' + field.id">{{ field.label }}</label>
            <p v-if="field.location && draftDispatchCosts[field.location.id]" :id="'pref-cost-' + field.id" class="routine-help">{{ field.location.label }}每次 {{ draftDispatchCosts[field.location.id] }} 体力</p>
          </div>
          <div class="routine-counter">
            <button type="button" :aria-label="'减少' + field.label" :disabled="draftPreferences[field.key] <= field.min" @click="adjust(field, -1)"><Minus :size="16" aria-hidden="true" /></button>
            <input :id="'pref-' + field.id" v-model.number="draftPreferences[field.key]" type="number" inputmode="numeric" :min="field.min" :max="field.max" step="1" :aria-describedby="field.location && draftDispatchCosts[field.location.id] ? 'pref-cost-' + field.id : undefined" required />
            <button type="button" :aria-label="'增加' + field.label" :disabled="draftPreferences[field.key] >= field.max" @click="adjust(field, 1)"><Plus :size="16" aria-hidden="true" /></button>
          </div>
        </div>
        <fieldset class="routine-feiyun">
          <legend>飞云派驻</legend>
          <label v-for="option in feiyunOptions" :key="option.id">
            <input v-model="draftPreferences.feiyunLocation" type="radio" name="feiyun-location" :value="option.id" />{{ option.label }}
          </label>
        </fieldset>
        <div v-if="today" class="routine-dates"><PlannerDateField label="开始日期" v-model="fromDate" :min="today" :max="lastDate" required /><PlannerDateField label="结束日期（含当天）" v-model="endDate" :min="fromDate" :max="lastDate" /></div>
        <p v-if="today" class="routine-help">重叠区间会替换，到期恢复原安排；结束日期留空则持续生效。</p>
        <p v-if="prepared" class="routine-help" role="status">{{ fromDate }} 起{{ endDate ? '至 ' + endDate + '（含当天）' : '持续生效' }}：{{ dispatchSummary(draftPreferences) }} · 飞云 {{ feiyunOptions.find(option => option.id === draftPreferences.feiyunLocation)?.label }} · 购买 {{ draftPreferences.purchaseCount }} 次。</p>
        <p class="routine-help">购买花费 {{ purchaseCost }} 白金币/日。</p>
      </fieldset>
      <fieldset v-else-if="editor === 'levels'" class="routine-fields" :disabled="disabled || busy || stale">
        <legend class="sr-only">可刷关卡</legend>
        <label v-for="group in TRAINING_GROUPS" :key="group.id" class="training-level-field">{{ group.name }}最高关卡
          <PlannerSelect class="training-level-select" v-model="draftLevels[group.id]" :options="group.stages.map(stage => ({ value: stage.level, label: stage.name }))" :label="group.name + '最高层'" :disabled="disabled || busy || stale" />
        </label>
        <p class="routine-help">规划只会从这些关卡及以下选择，不会安排尚未通关的层数。</p>
      </fieldset>
    </PlannerSettingsPanel>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { CalendarClock, ChevronRight, Layers, Minus, Plus } from '@lucide/vue'
import { normalizePlannerPreferences, PLANNER_RULES, PURCHASE_CUMULATIVE } from '../../data/cultivationPlanner.js'
import { normalizeTrainingLevels, TRAINING_GROUPS } from '../../data/operatorTraining.js'
import { addCalendarClock } from '../../utils/businessDay.js'
import { DISPATCH_HOURS_MAX, DISPATCH_HOURS_MIN, dispatchCostPer, routineForDate, withRoutineRange } from '../../data/plannerRoutinePeriods.js'
import PlannerSelect from './PlannerSelect.vue'
import PlannerDateField from './PlannerDateField.vue'
import PlannerSettingsPanel from './PlannerSettingsPanel.vue'

const props = defineProps({ preferences: { type: Object, required: true }, levels: { type: Object, required: true }, accountId: String, planId: String, revision: Number, disabled: Boolean, today: String, lastDate: String, editorOnly: Boolean })
const fromDate = ref(''), endDate = ref(''), prepared = ref(false)
const emit = defineEmits(['save-preferences', 'save-levels'])
const editor = ref(''), draftPreferences = ref({}), draftLevels = ref({}), base = ref(''), draftBase = ref(''), loadedRevision = ref(0), busy = ref(false), localError = ref('')
let generation = 0
onBeforeUnmount(() => { generation++ })
const locations = [{ id: 'luoyang', label: '洛阳' }, { id: 'shouchun', label: '寿春' }]
const feiyunOptions = [{ id: 'none', label: '无' }, ...locations]
const preferenceFields = [
  ...locations.flatMap(location => [
    { key: location.id, id: location.id, label: location.label + '派遣次数', min: 0, max: PLANNER_RULES.maxDispatchCount },
    { key: location.id + 'Hours', id: location.id + '-hours', label: location.label + '时长（小时）', min: DISPATCH_HOURS_MIN, max: DISPATCH_HOURS_MAX, location }
  ]),
  { key: 'purchaseCount', id: 'purchase', label: '购买体力次数', min: 0, max: PLANNER_RULES.maxPurchaseCount }
]
const dispatchSummary = settings => locations.map(({ id, label }) => `${label} ${settings[id]} 次×${settings[id + 'Hours']}h`).join(' · ')
const savedKey = () => JSON.stringify(editor.value === 'preferences' ? props.preferences : props.levels)
const dirty = computed(() => Boolean(editor.value) && (JSON.stringify(editor.value === 'preferences' ? draftPreferences.value : draftLevels.value) !== draftBase.value || editor.value === 'preferences' && (fromDate.value !== (props.today || '') || Boolean(endDate.value))))
const stale = computed(() => Boolean(editor.value) && (base.value !== savedKey() || editor.value === 'levels' && loadedRevision.value !== props.revision))
const purchaseCost = computed(() => PURCHASE_CUMULATIVE[draftPreferences.value.purchaseCount] ?? 0)
const draftDispatchCosts = computed(() => Object.fromEntries(locations.map(({ id }) => {
  const hours = draftPreferences.value[id + 'Hours']
  return [id, Number.isInteger(hours) && hours >= DISPATCH_HOURS_MIN && hours <= DISPATCH_HOURS_MAX
    ? dispatchCostPer(id, draftPreferences.value) : null]
})))
const levelSummary = computed(() => TRAINING_GROUPS.map(group => group.name + ' ' + (group.id === 'experience' ? group.stages.find(stage => stage.level === props.levels[group.id])?.name || '未设置' : props.levels[group.id] + ' 层')).join(' · '))

const effectivePreferences = computed(() => routineForDate(props.preferences, props.today || ''))
watch([draftPreferences, fromDate, endDate], () => { prepared.value = false }, { deep: true })
function open(type) {
  if (props.disabled) return
  generation++; editor.value = type; localError.value = ''; busy.value = false
  fromDate.value = props.today || ''; endDate.value = ''; prepared.value = false
  draftPreferences.value = normalizePlannerPreferences(routineForDate(props.preferences, fromDate.value))
  draftLevels.value = normalizeTrainingLevels(props.levels)
  base.value = savedKey(); loadedRevision.value = props.revision
  draftBase.value = JSON.stringify(type === 'preferences' ? draftPreferences.value : draftLevels.value)
}
function selectPeriod(index) {
  const period = props.preferences.routinePeriods[index], next = props.preferences.routinePeriods[index + 1]
  fromDate.value = period.fromDate < props.today ? props.today : period.fromDate
  endDate.value = next ? addCalendarClock(next.fromDate, -1) : ''
  if (endDate.value > props.lastDate) endDate.value = props.lastDate
  draftPreferences.value = normalizePlannerPreferences(routineForDate(props.preferences, fromDate.value))
}
function close() { generation++; editor.value = ''; busy.value = false; localError.value = '' }
watch(() => [props.accountId, props.planId], () => { close() })
function adjust(field, delta) { draftPreferences.value[field.key] = Math.min(field.max, Math.max(field.min, Math.trunc(Number(draftPreferences.value[field.key]) || 0) + delta)) }
function save() {
  if (props.disabled || busy.value || stale.value || !dirty.value) return
  localError.value = ''
  const type = editor.value, token = generation
  let value
  try {
    if (type === 'preferences' && props.today && (fromDate.value < props.today || fromDate.value > props.lastDate || endDate.value > props.lastDate)) throw new Error('请选择当前90天内的日期')
    value = type === 'preferences' ? props.today ? withRoutineRange(props.preferences, normalizePlannerPreferences(draftPreferences.value), fromDate.value, endDate.value) : normalizePlannerPreferences(draftPreferences.value) : { ...draftLevels.value }
  } catch (err) { localError.value = err.message; return }
  const context = { accountId: props.accountId, planId: props.planId, revision: loadedRevision.value, base: base.value, fromDate: fromDate.value, endDate: endDate.value }
  if (type === 'preferences' && props.today && !prepared.value) { prepared.value = true; return }
  busy.value = true
  emit(type === 'preferences' ? 'save-preferences' : 'save-levels', value, context, saved => {
    if (token !== generation) return
    busy.value = false
    if (saved) close()
    else localError.value = '保存未成功，修改仍保留在这里。请处理页面的同步提示后重试。'
  })
}
defineExpose({ open })
</script>

<style scoped src="./plannerConditionCards.css"></style>
<style scoped>
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.routine-fields { display: grid; gap: 18px; min-width: 0; padding: 0; margin: 0; border: 0; }
.routine-period { display: block; width: 100%; text-align: left; margin-top: 8px; }
.routine-dates { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 12px; }
.routine-dates label { display: grid; gap: 6px; min-width: 0; }
.routine-dates input { width: 100%; min-width: 0; }
.routine-field { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
.routine-feiyun { display: flex; flex-wrap: wrap; gap: 4px 20px; min-width: 0; border: 0; padding: 0; margin: 0; }
.routine-feiyun legend { padding: 0; font-size: 14px; }
.routine-feiyun label { display: inline-flex; align-items: center; gap: 6px; min-height: 36px; cursor: pointer; }
.routine-feiyun input[type="radio"] { min-height: 0; margin: 0; padding: 0; }
label { font-size: 14px; line-height: 1.5; }
.routine-counter { display: flex; align-items: center; gap: 6px; }
.routine-counter input { width: 64px; min-width: 0; text-align: center; }
.routine-counter button { display: grid; place-items: center; width: 36px; padding-inline: 0; }
input:not([type="radio"]), button { box-sizing: border-box; min-height: 38px; border: 1px solid var(--line); border-radius: 7px; padding: 7px; background: var(--cream); color: var(--ink); font: inherit; }
button { cursor: pointer; }
.training-level-field { display: grid; gap: 8px; }
.training-level-select { width: 100%; }
.routine-help { color: var(--ink-60); font-size: 12px; line-height: 1.6; margin: 0; }

button:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 2px; }
:disabled { opacity: .55; cursor: default; }
fieldset:disabled { opacity: 1; }
@media (max-width: 767px) {
  input:not([type="radio"]), button { min-height: var(--control-h); }
  input:not([type="radio"]) { font-size: 16px; font-weight: 400; }
  .routine-counter button { width: var(--control-h); }
}
.routine-fields { gap: 10px; }
.routine-field { min-height: 60px; border-bottom: 1px solid var(--line); }
.routine-field label { font-size: 15px; font-weight: 700; }
.routine-counter { gap: 0; border: 1px solid var(--line); border-radius: 10px; }
.routine-counter input[type="number"] { appearance: textfield; width: 48px; min-height: 34px; padding: 0; border: 0; background: transparent; font: 800 15px var(--font-d); }
.routine-counter input::-webkit-inner-spin-button { appearance: none; }
.routine-counter button { position: relative; width: 34px; min-height: 34px; border: 0; }
.routine-counter button::after { content: ''; position: absolute; inset: -5px 0; }
@media (max-width: 767px) {
  .routine-dates { grid-template-columns: minmax(0, 1fr); }
}
</style>

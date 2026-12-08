<template>
  <div class="reserve-tab">
    <div class="trial-bar">
      <div class="xw-range">
        <span>修为</span>
        <PlannerSelect v-model="from" label="起始修为" :options="fromOptions" numeric />
        <ArrowRight :size="16" aria-hidden="true" />
        <PlannerSelect v-model="to" label="目标修为" :options="toOptions" numeric />
      </div>
      <label v-if="!noPlans" class="switch-line">
        <input v-model="deductEnabled" type="checkbox" role="switch" aria-describedby="reserve-occupancy">
        <span><b>先扣除清单占用</b><small id="reserve-occupancy">{{ occupancyNote }}</small></span>
      </label>
      <button type="button" class="trial-refresh" :disabled="loading" @click="emit('refresh')">
        <RefreshCw :size="16" aria-hidden="true" />刷新库存
      </button>
    </div>

    <div class="trial-grid">
      <OperatorXiuweiCapacityPanel :from="from" :to="to" :stock="effectiveStock" :original-stock="stock"
        :deduct="deduct" :training-levels="trainingLevels" :daily-limit="dailyLimit"
        :loading="loading && stock == null" :error="error" @refresh="emit('refresh')" />
      <OperatorReserveWorkspace ref="workspace" :account-id="accountId" :game="game" :stock="effectiveStock"
        :deduct="deduct" :no-plans="noPlans" :training-levels="trainingLevels" :daily-limit="dailyLimit" :can-pick-members="canPickMembers"
        :active="active" :stock-ready="effectiveStock !== null && !error" :levels-ready="levelsReady"
        @pick-members="emit('pick-members', $event)" @saved="emit('saved', $event)" />
    </div>
  </div>
</template>

<script setup>
import { computed, ref } from 'vue'
import { ArrowRight, RefreshCw } from '@lucide/vue'
import OperatorReserveWorkspace from './OperatorReserveWorkspace.vue'
import OperatorXiuweiCapacityPanel from './OperatorXiuweiCapacityPanel.vue'
import PlannerSelect from './PlannerSelect.vue'
import { OPERATOR_ELITE_MAX } from '../../utils/operatorGrowthRules.js'

const props = defineProps({
  accountId: { type: String, required: true },
  game: { type: String, required: true },
  active: Boolean,
  stock: { type: Object, default: null },
  reservedBalance: { type: Object, default: null },
  plans: { type: Array, required: true },
  noPlans: Boolean,
  trainingLevels: { type: Object, required: true },
  dailyLimit: { type: Number, required: true },
  levelsReady: Boolean,
  canPickMembers: Boolean,
  loading: Boolean,
  error: String,
})
const emit = defineEmits(['pick-members', 'refresh', 'saved'])
const workspace = ref(null)
const deductEnabled = ref(true)
const deduct = computed(() => !props.noPlans && deductEnabled.value)
const from = ref(1)
const to = ref(OPERATOR_ELITE_MAX)
const options = Array.from({ length: OPERATOR_ELITE_MAX }, (_, index) => ({ value: index + 1, label: String(index + 1) }))
const fromOptions = computed(() => options.map(option => ({ ...option, disabled: option.value >= to.value })))
const toOptions = computed(() => options.map(option => ({ ...option, disabled: option.value <= from.value })))
const effectiveStock = computed(() => deduct.value ? props.reservedBalance : props.stock)
const occupancyNote = computed(() => {
  if (!deduct.value) return '按全部库存计算，未留出清单所需材料。'
  if (props.stock == null) return '库存未确认，暂不能试算占用。'
  const names = props.plans.map(plan => '「' + plan.name + '」').join('、')
  if (!props.levelsReady) return '养成清单暂不可用，无法试算占用。'
  if (props.reservedBalance == null) return `无法确认${names || '养成清单'}的完整需求。`
  const partial = Object.values(props.reservedBalance).some(value => value == null)
  return names ? (partial ? `已计入${names}，但有些材料要留多少还算不出来。` : `已为${names}留出所需材料。`) : '没有进行中或指定日期的清单。'
})
defineExpose({ beforeAccountSwitch: () => workspace.value?.beforeAccountSwitch() ?? true })
</script>

<style scoped>
.reserve-tab { --planner-line: var(--theme-line, var(--line)); min-width: 0; }
.trial-bar { display: flex; align-items: center; gap: 16px; padding: 12px 16px; margin-bottom: 16px; border: 1px solid var(--planner-line); border-radius: 16px; background: var(--theme-surface, var(--surface)); }
.xw-range, .switch-line { display: flex; align-items: center; gap: 8px; min-width: 0; }
.xw-range { flex: none; font-weight: 700; white-space: nowrap; }
.xw-range :deep(.planner-select-trigger) { min-width: 66px; }
.switch-line { flex: 1; font-size: 14px; cursor: pointer; }
.switch-line input { display: block; position: relative; flex: none; width: 32px; height: 18px; appearance: none; border: 1px solid var(--line); border-radius: 20px; background: var(--cream); cursor: pointer; }
.switch-line input::after { content: ''; position: absolute; left: 2px; top: 2px; width: 12px; height: 12px; border-radius: 50%; background: var(--ink-60); }
.switch-line input:checked { background: var(--yellow); }
.switch-line input:checked::after { transform: translateX(14px); background: var(--theme-accent-text, var(--accent-strong)); }
.switch-line small { display: block; color: var(--ink-60); overflow-wrap: anywhere; }
.trial-refresh { display: inline-flex; align-items: center; gap: 6px; margin-inline-start: auto; min-height: var(--control-h-sm); padding-inline: 8px; border: 1px solid var(--line); border-radius: 9px; background: var(--surface); color: var(--ink); font-size: 13px; white-space: nowrap; cursor: pointer; }
.trial-grid { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
@media (min-width: 1200px) { .trial-grid > :first-child { position: sticky; top: 16px; } }
@media (max-width: 1199px) { .trial-grid { grid-template-columns: minmax(0, 1fr); gap: 20px; } }
@media (max-width: 767px) {
  .trial-bar { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 8px; }
  .switch-line { grid-row: 2; grid-column: 1 / -1; }
}
</style>

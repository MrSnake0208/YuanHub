<template>
  <div class="planner-date">
    <label :for="id">{{ label }}</label>
    <div class="date-control">
      <button type="button" class="touch-target" :aria-label="'选择' + label" :popovertarget="id + '-calendar'" aria-haspopup="dialog">
        <CalendarDays :size="16" aria-hidden="true" />
      </button>
      <input :id="id" ref="input" v-model="date" type="text" :aria-label="ariaLabel || label" :required="required"
        :placeholder="required ? 'YYYY-MM-DD' : '不限'" maxlength="10" autocomplete="off" />
    </div>
    <div :id="id + '-calendar'" ref="calendar" class="date-calendar" popover="auto" @toggle="invalidSelection = false; opened = $event.newState === 'open'">
      <InventoryMiniCalendar v-if="opened" :selected-date="validPlannerDate(date) ? date : min" @select-date="select" />
      <p v-if="invalidSelection" role="alert">请选择范围内的日期。</p>
      <p v-if="min || max">{{ min || '不限' }} 至 {{ max || '不限' }}</p>
      <button v-if="!required" type="button" @click="select('')">清除日期</button>
      <button type="button" @click="calendar.hidePopover()">取消</button>
    </div>
  </div>
</template>

<script setup>
import { ref, useId, watchEffect } from 'vue'
import { CalendarDays } from '@lucide/vue'
import { useModalFocus } from '../../composables/useModalFocus.js'
import InventoryMiniCalendar from '../inventory/InventoryMiniCalendar.vue'
import { validPlannerDate } from '../../data/plannerRoutinePeriods.js'

const props = defineProps({ label: String, ariaLabel: String, required: Boolean, min: String, max: String })
const date = defineModel({ type: String })
const id = useId(), input = ref(null), calendar = ref(null), opened = ref(false)
const invalidSelection = ref(false)
useModalFocus(opened, calendar, {
  initialFocus: () => calendar.value?.querySelector('.is-selected'),
  onEscape: () => calendar.value?.hidePopover(),
  preventScroll: true, preventRestoreScroll: true,
})
function invalid(value) {
  return value && (!validPlannerDate(value) || (props.min && value < props.min) || (props.max && value > props.max))
}
watchEffect(() => input.value?.setCustomValidity(invalid(date.value) ? '请按 YYYY-MM-DD 填写范围内的有效日期' : ''))
function select(value) {
  if (invalid(value)) { invalidSelection.value = true; return }
  date.value = value
  calendar.value.hidePopover()
}
</script>

<style scoped>
.planner-date { display: grid; align-content: start; gap: 6px; min-width: 0; font-size: 14px; }
.date-control { display: flex; align-items: center; min-width: 0; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.date-control input { width: 0; flex: 1; min-width: 0; padding: 0 4px; border: none; background: transparent; color: var(--ink); font: 700 14px var(--font-d); }
button { min-height: var(--control-h); padding: 0 8px; border: 0; background: transparent; color: var(--ink); cursor: pointer; }
.date-control button { display: grid; place-items: center; min-height: var(--control-h-lg); }
.date-calendar { position: fixed; margin: auto; width: min(320px, calc(100vw - 24px)); max-height: calc(100dvh - 24px); padding: 12px; border: 1px solid var(--line); border-radius: 16px; background: var(--surface); color: var(--ink); text-align: center; overscroll-behavior: contain; }
.date-calendar::backdrop { background: var(--theme-overlay, color-mix(in srgb, var(--ink) 38%, transparent)); }
.date-calendar :deep(.sh-cal-nav) { display: flex; justify-content: space-between; align-items: center; }
.date-calendar :deep(.sh-cal-grid) { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); }
.date-calendar :deep(button) { min-height: var(--control-h); padding: 0 6px; border: 0; border-radius: 8px; background: transparent; color: var(--ink); cursor: pointer; }
.date-calendar :deep(.is-selected) { background: var(--tea); color: var(--on-strong); }
.date-calendar p { color: var(--ink-60); font-size: var(--fs-secondary); }
</style>

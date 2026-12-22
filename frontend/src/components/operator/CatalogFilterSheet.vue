<template>
  <div ref="triggerGroup" class="catalog-mobile-filter">
    <button class="catalog-filter-trigger touch-target" type="button" aria-haspopup="dialog" :aria-expanded="open"
      :aria-label="chips.length ? `筛选，已选 ${chips.length} 项` : '筛选'" @click="begin">
      <SlidersHorizontal :size="15" aria-hidden="true" /><span v-if="chips.length" class="catalog-filter-count" aria-hidden="true">{{ chips.length }}</span>
    </button>
    <div v-if="chips.length" class="catalog-filter-chips" aria-label="已选筛选条件">
      <button v-for="chip in chips" :key="chip.key" type="button" :aria-label="`取消${chip.label}筛选`" @click="remove(chip)">
        {{ chip.label }}<X :size="12" aria-hidden="true" />
      </button>
    </div>
    <Teleport to="body">
      <div v-if="open" class="catalog-filter-mask" :style="viewportStyle" v-on="backdropClose">
        <section ref="panel" class="catalog-filter-sheet" :class="{ 'is-short': shortViewport, 'is-dragging': dragging }"
          :style="{ '--filter-drag-offset': dragOffset + 'px' }" role="dialog" aria-modal="true" :aria-labelledby="titleId" tabindex="-1" @focusin="revealFocusedControl">
          <header @pointerdown="startDrag" @pointermove="moveDrag" @pointerup="endDrag"
            @pointercancel="resetDrag" @lostpointercapture="resetDrag">
            <h2 :id="titleId">筛选密探</h2>
            <button type="button" aria-label="关闭筛选，不应用修改" @click="close"><X :size="20" aria-hidden="true" /></button>
          </header>
          <div ref="scrollBody" class="catalog-filter-body">
            <OperatorFilterDossier compact force-expanded show-growth-filters :context-label="contextLabel" :show-growth-presets="showGrowthPresets"
              :show-disc-filter="showDiscFilter" :tag-options="tagOptions" :total-count="totalCount"
              v-model:disc-status-filter="draft.discStatusFilter" v-model:tag-filter="draft.tagFilter"
              :prof-options="profOptions" :sub-prof-options="subProfOptions" :rarity-options="rarityOptions"
              v-model:prof-filter="draft.profFilter" v-model:sub-prof-filter="draft.subProfFilter"
              v-model:rarity-filter="draft.rarityFilter" v-model:growth-filters="draft.growthFilters" />
          </div>
          <footer>
            <button type="button" @click="resetDraft">{{ isPhone ? '重置' : '重置筛选' }}</button>
            <button class="apply" type="button" :disabled="invalidRange" @click="apply">查看 {{ countResults(draft) }} 位密探</button>
          </footer>
        </section>
      </div>
    </Teleport>
  </div>
</template>

<script setup>
import { useBackdropClose } from '@/composables/useBackdropClose.js'
import { computed, nextTick, ref, useId, watch } from 'vue'
import { SlidersHorizontal, X } from '@lucide/vue'
import OperatorFilterDossier from './OperatorFilterDossier.vue'
import { DISC_FILTER_OPTIONS } from '../../utils/operatorDiscLoadouts.js'
import { useModalFocus } from '@/composables/useModalFocus.js'
import { useModalViewport } from '@/composables/useModalViewport.js'
import { useViewportTier } from '@/composables/useViewportTier.js'

const { isPhone } = useViewportTier()
const triggerGroup = ref(null)

const props = defineProps({
  modelValue: { type: Object, required: true },
  profOptions: { type: Array, required: true },
  subProfOptions: { type: Array, required: true },
  rarityOptions: { type: Array, required: true },
  countResults: { type: Function, required: true },
  contextKey: { type: String, default: '' },
  contextLabel: { type: String, default: '密探图鉴' },
  showDiscFilter: Boolean,
  hideUpgradeChip: Boolean,
  showGrowthPresets: { type: Boolean, default: true },
  tagOptions: { type: Array, default: () => [] },
  totalCount: { type: Number, default: 0 },
  resetFilters: { type: Function, default: null },
})
const emit = defineEmits(['update:modelValue'])
const open = ref(false), draft = ref(null), panel = ref(null), scrollBody = ref(null)
const dragOffset = ref(0)
const dragging = ref(false)
let drag = null
const titleId = useId()
const copy = value => ({ ...value, growthFilters: { ...value.growthFilters } })
const choiceFilters = [['profFilter', '属性'], ['subProfFilter', '职业'], ['rarityFilter', '品质']]
const ranges = [['level', '等级'], ['elite', '修为'], ['star', '星数']]
const chips = computed(() => {
  const value = props.modelValue, result = []
  for (const [field, label] of choiceFilters) {
    for (const choice of [].concat(value[field] ?? 'all')) {
      if (choice === 'all') continue
      const text = field === 'rarityFilter' ? props.rarityOptions.find(option => option.value === choice)?.label || choice : choice
      result.push({ key: `${field}:${choice}`, field, choice, label: `${label} ${text}` })
    }
  }
  for (const [key, label] of ranges) {
    const f = value.growthFilters, min = f[key + 'Min'], max = f[key + 'Max']
    if (!f[key + 'Enabled'] || ((min === '' || min == null) && (max === '' || max == null))) continue
    const display = bound => bound === '' || bound == null ? '不限' : key === 'star' && bound === '6' ? '觉醒' : bound
    result.push({ key, growth: true, label: `${label} ${min === max ? display(min) : `${display(min)}–${display(max)}`}` })
  }
  if (props.showDiscFilter && value.discStatusFilter !== 'all') result.push({ key: 'discStatusFilter', label: DISC_FILTER_OPTIONS.find(o => o.value === value.discStatusFilter)?.label || '命盘' })
  if (value.tagFilter) result.push({ key: 'tagFilter', label: props.tagOptions.find(o => o.value === value.tagFilter)?.label || '标签' })
  if (value.upgradeReadyFilter && !props.hideUpgradeChip) result.push({ key: 'upgradeReadyFilter', label: value.upgradeReadyFilter === 'huaji' ? '可提升化极' : '等级/修为可提升' })
  const awakened = value.growthFilters.awakened
  if (awakened) result.push({ key: 'awakened', growth: true, label: { true: '已觉醒', false: '未觉醒', unknown: '觉醒待确认' }[awakened] })
  return result
})
const invalidRange = computed(() => ranges.some(([key]) => {
  const f = draft.value?.growthFilters || {}, min = f[key + 'Min'], max = f[key + 'Max']
  return f[key + 'Enabled'] && min !== '' && min != null && max !== '' && max != null && Number(min) > Number(max)
}))
function begin() { draft.value = copy(props.modelValue); open.value = true }
function close() { open.value = false }
function startDrag(event) {
  if (!isPhone.value || drag || !event.isPrimary || event.button !== 0 || event.target.closest('button')) return
  event.currentTarget.setPointerCapture(event.pointerId)
  drag = { id: event.pointerId, startY: event.clientY, startTime: event.timeStamp }
  dragging.value = true
}
function moveDrag(event) {
  if (drag?.id !== event.pointerId) return
  dragOffset.value = Math.max(0, event.clientY - drag.startY)
}
function endDrag(event) {
  if (drag?.id !== event.pointerId) return
  const distance = event.clientY - drag.startY
  const elapsed = Math.max(1, event.timeStamp - drag.startTime)
  if (distance > 80 || (distance >= 24 && distance / elapsed >= 0.6)) return close()
  resetDrag(event)
}
function resetDrag(event) {
  if (event && drag?.id !== event.pointerId) return
  drag = null
  dragOffset.value = 0
  dragging.value = false
}
function apply() { if (invalidRange.value) return; emit('update:modelValue', copy(draft.value)); open.value = false }
function resetDraft() {
  if (props.resetFilters) { draft.value = copy(props.resetFilters()); return }
  draft.value = { search: '', manifestFilter: 'all', growthFilters: {} }
  for (const [field] of choiceFilters) {
    draft.value[field] = Array.isArray(props.modelValue[field]) ? [] : 'all'
  }
}
function remove(chip) {
  const value = copy(props.modelValue)
  if (chip.growth) {
    value.growthFilters[chip.key === 'awakened' ? chip.key : chip.key + 'Enabled'] = chip.key === 'awakened' ? '' : false
  } else if (chip.field) {
    const selected = value[chip.field]
    value[chip.field] = Array.isArray(selected) ? selected.filter(choice => choice !== chip.choice) : 'all'
  } else {
    value[chip.key] = ['tagFilter', 'upgradeReadyFilter'].includes(chip.key) ? '' : 'all'
  }
  emit('update:modelValue', value)
}
watch(() => props.contextKey, close)
watch(isPhone, () => resetDrag())
useModalFocus(open, panel, { preventScroll: true, initialFocus: () => panel.value, onEscape: close, blocking: true, preventRestoreScroll: true })
const { viewportStyle, shortViewport, revealFocusedControl } = useModalViewport(open, scrollBody, panel)
watch(open, (visible, _, onCleanup) => {
  if (!visible) {
    resetDrag()
    if (!isPhone.value) nextTick(() => {
      if (open.value || isPhone.value) return
      const focused = document.activeElement
      if (focused === document.body || focused?.matches('main')) {
        const toolbar = triggerGroup.value?.closest('.operator-mobile-toolbar')
        const target = toolbar?.querySelector('.dossier-more') || toolbar?.querySelector('.current-filter-search input')
        target?.focus({ preventScroll: true })
      }
    })
    return
  }
  const body = document.body, root = document.documentElement
  const bodyOverflow = body.style.overflow, rootOverflow = root.style.overflow
  body.style.overflow = root.style.overflow = 'hidden'
  onCleanup(() => {
    body.style.overflow = bodyOverflow; root.style.overflow = rootOverflow
  })
}, { flush: 'sync' })
const backdropClose = useBackdropClose(close)
</script>

<style scoped src="./catalogFilterSheetMobile.css"></style>

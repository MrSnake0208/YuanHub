<template>
  <div v-if="presets.length" class="disc-presets">
    <details ref="menu" class="disc-preset-menu" data-editor-popover
      @focusout="!$event.currentTarget.contains($event.relatedTarget) && ($event.currentTarget.open = false)">
      <summary>预设<ChevronDown :size="14" aria-hidden="true" /></summary>
      <div class="disc-preset-list" aria-label="常用命盘">
        <button v-for="names in presets" :key="discSelectionSignature(names)" type="button"
          class="disc-preset" :class="{ 'is-matched': matches(names) }"
          :aria-pressed="matches(names)" :disabled="disabled"
          :aria-label="(matches(names) ? '已匹配：' : '填入' + destination + '：') + names.join('、')" @click="apply(names)">
          <span>{{ names.join(' · ') }}</span><Check v-if="matches(names)" :size="15" aria-hidden="true" />
        </button>
      </div>
    </details>
    <button v-if="undoNames !== null" type="button" class="discard-preset" :disabled="disabled" @click="undo">撤销预设</button>
  </div>
</template>

<script setup>
import { computed, ref, watch } from 'vue'
import { Check, ChevronDown } from '@lucide/vue'
import presetData from '../../data/operatorDiscPresets.json'
import { discNameOf, discSelectionSignature } from '../../utils/operatorDiscLoadouts.js'

const props = defineProps({
  operatorId: { type: String, required: true },
  catalog: { type: Array, default: () => [] },
  modelValue: { type: Array, default: () => [] },
  destination: { type: String, required: true },
  disabled: Boolean,
})
const emit = defineEmits(['update:modelValue'])
const menu = ref(null)
const undoNames = ref(null)
const appliedSignature = ref('')
const presets = computed(() => {
  if (!Object.hasOwn(presetData, props.operatorId)) return []
  const known = new Set(props.catalog.map(discNameOf))
  return presetData[props.operatorId].filter(names =>
    names.length === 3 && new Set(names).size === 3 && names.every(name => known.has(name)),
  ).slice(0, 3)
})
function matches(names) { return discSelectionSignature(names) === discSelectionSignature(props.modelValue) }
function apply(names) {
  if (props.disabled || matches(names)) return
  undoNames.value = props.modelValue.slice()
  appliedSignature.value = discSelectionSignature(names)
  emit('update:modelValue', names.slice(), 'apply')
  menu.value.open = false
  menu.value.querySelector('summary').focus()
}
function undo() {
  if (props.disabled || undoNames.value === null) return
  const previous = undoNames.value
  undoNames.value = null
  emit('update:modelValue', previous.slice(), 'undo')
}
// Manual edits invalidate undo so it cannot overwrite later work.
watch(() => discSelectionSignature(props.modelValue), signature => {
  if (signature !== appliedSignature.value) undoNames.value = null
})
watch(() => [props.operatorId, props.destination], () => { undoNames.value = null })
</script>

<style scoped>
.disc-presets { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.disc-preset-menu { position: relative; }
.disc-preset-menu summary, .discard-preset {
  position: relative; display: inline-flex; align-items: center; gap: 3px; padding: 0;
  border: 0; background: none; color: var(--ink-60); font: 700 var(--fs-secondary) var(--font-b);
  white-space: nowrap; list-style: none; cursor: pointer;
}
.disc-preset-menu summary::-webkit-details-marker { display: none; }
.disc-preset-menu summary::after, .discard-preset::after { position: absolute; inset: -8px -4px; content: ""; }
.discard-preset { color: var(--theme-accent-text, var(--accent-strong)); }
.disc-preset-list {
  position: absolute; inset: calc(100% + 6px) 0 auto auto; z-index: 5; display: grid;
  width: min(230px, 65vw); padding: 6px; border: 1px solid var(--line); border-radius: 14px;
  background: var(--surface); box-shadow: 0 10px 28px rgba(var(--theme-shadow-rgb, 73, 59, 44), .16);
}
.disc-preset {
  display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: var(--control-h);
  padding: 6px 10px; border: 0; border-radius: 9px; background: none; color: var(--ink);
  font: 700 var(--fs-secondary) var(--font-b); text-align: left; cursor: pointer;
}
.disc-preset:hover { background: var(--paper); }
.disc-preset.is-matched { color: var(--theme-accent-text, var(--accent-strong)); }
</style>

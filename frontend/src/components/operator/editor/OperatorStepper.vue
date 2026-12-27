<template>
  <div class="num-stepper" :class="{ 'is-max': modelValue >= max }">
    <button type="button" class="step-btn" :disabled="modelValue <= min" :aria-label="label + '减一'" @click="set(Number(modelValue) - 1)"><Minus :size="16" aria-hidden="true" /></button>
    <slot>
      <input :value="modelValue" :type="allowEmpty ? 'text' : 'number'" inputmode="numeric" :min="min" :max="max" step="1" :aria-label="label"
        @focus="$event.target.select()" @change="commit($event)" />
    </slot>
    <button type="button" class="step-btn" :disabled="modelValue >= max" :aria-label="label + '加一'" @click="set(Number(modelValue) + 1)"><Plus :size="16" aria-hidden="true" /></button>
  </div>
</template>

<script setup>
import { nextTick } from 'vue'
import { Minus, Plus } from '@lucide/vue'

const props = defineProps({
  modelValue: { type: [Number, String], default: 0 },
  min: { type: Number, default: 0 },
  max: { type: Number, default: 100 },
  allowEmpty: Boolean,
  revertInvalid: Boolean,
  rejectOverflow: Boolean,
  label: { type: String, default: '' },
})
const emit = defineEmits(['update:modelValue', 'invalid-input'])

function set(value) {
  const clamped = Math.min(props.max, Math.max(props.min, Number.isFinite(value) ? value : props.min))
  emit('update:modelValue', Math.round(clamped))
  return Math.round(clamped)
}

function commit(event) {
  const input = event.target
  // 可留空时保留输入原文，避免浏览器把非法数字也转换为空串。
  const empty = props.allowEmpty && input.value === ''
  const value = Number(input.value)
  const invalid = props.revertInvalid && (!/^\d+$/.test(input.value) || !Number.isFinite(value) || value < props.min)
  if (!empty && (invalid || (props.rejectOverflow && value > props.max))) {
    input.value = props.modelValue
    emit('invalid-input')
    return
  }
  if (empty) emit('update:modelValue', '')
  else input.value = set(value)
  // 未选星石或旧记录超长时，父组件会拒绝修改。
  if (props.allowEmpty) nextTick(() => { input.value = props.modelValue })
}
</script>

<style scoped>
.num-stepper {
  display: grid;
  grid-template-columns: 32px minmax(0, 1fr) 32px;
  align-items: center;
  height: var(--control-h);
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
}
.num-stepper:focus-within { border-color: var(--accent); }
.step-btn {
  position: relative;
  display: grid;
  place-items: center;
  height: 100%;
  border: 0;
  background: none;
  color: var(--ink-60);
  cursor: pointer;
}
.step-btn::after { position: absolute; inset: -4px -2px; content: ""; }
.step-btn:hover:not(:disabled) { color: var(--theme-accent-text, var(--accent-strong)); }
.step-btn:disabled { opacity: .35; cursor: default; }
input, :slotted(input) {
  width: 100%;
  min-width: 0;
  height: 100%;
  min-height: 0;
  border: 0;
  background: none;
  color: var(--ink);
  font: 800 17px var(--font-d);
  text-align: center;
  outline: none;
}
.num-stepper.is-max input { color: var(--theme-accent-text, var(--accent-strong)); }
</style>

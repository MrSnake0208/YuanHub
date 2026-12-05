<template>
  <div class="num-stepper" :class="{ 'is-max': modelValue >= max }">
    <button type="button" class="step-btn" :disabled="modelValue <= min" :aria-label="label + '减一'" @click="set(Number(modelValue) - 1)"><Minus :size="16" aria-hidden="true" /></button>
    <input :value="modelValue" type="number" inputmode="numeric" :min="min" :max="max" step="1" :aria-label="label"
      @focus="$event.target.select()" @change="commit($event)" />
    <button type="button" class="step-btn" :disabled="modelValue >= max" :aria-label="label + '加一'" @click="set(Number(modelValue) + 1)"><Plus :size="16" aria-hidden="true" /></button>
  </div>
</template>

<script setup>
import { Minus, Plus } from '@lucide/vue'

const props = defineProps({
  modelValue: { type: [Number, String], default: 0 },
  min: { type: Number, default: 0 },
  max: { type: Number, default: 100 },
  label: { type: String, default: '' },
})
const emit = defineEmits(['update:modelValue'])

function set(value) {
  const clamped = Math.min(props.max, Math.max(props.min, Number.isFinite(value) ? value : props.min))
  emit('update:modelValue', Math.round(clamped))
  return Math.round(clamped)
}

function commit(event) {
  event.target.value = set(Number(event.target.value))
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
.step-btn:hover:not(:disabled) { color: var(--accent-strong); }
.step-btn:disabled { opacity: .35; cursor: default; }
input {
  width: 100%;
  min-width: 0;
  height: 100%;
  border: 0;
  background: none;
  color: var(--ink);
  font: 800 17px var(--font-d);
  text-align: center;
  outline: none;
  -moz-appearance: textfield;
}
input::-webkit-inner-spin-button, input::-webkit-outer-spin-button { margin: 0; -webkit-appearance: none; }
.num-stepper.is-max input { color: var(--accent-strong); }
</style>

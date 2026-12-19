<template>
  <span class="ledger-stepper">
    <button type="button" :aria-label="'减少' + label" :disabled="!value || disabled" @click="emit('change', Math.max(0, value - step))"><Minus :size="14" aria-hidden="true" /></button>
    <input :id="id" type="number" min="0" step="1" inputmode="numeric" :value="value" :aria-label="label" :disabled="disabled" @change="emit('change', Math.max(0, Number($event.target.value) || 0))" />
    <button type="button" :aria-label="'增加' + label" :disabled="disabled" @click="emit('change', value + step)"><Plus :size="14" aria-hidden="true" /></button>
  </span>
</template>

<script setup>
import { Minus, Plus } from '@lucide/vue'
defineProps({ id: String, label: String, value: Number, step: { type: Number, default: 1 }, disabled: Boolean })
const emit = defineEmits(['change'])
</script>

<style scoped>
.ledger-stepper { display: inline-flex; align-items: center; border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
button { position: relative; display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border: 0; background: var(--cream); color: var(--ink); cursor: pointer; }
button:first-child { border-radius: 9px 0 0 9px; }
button:last-child { border-radius: 0 9px 9px 0; }
button::after { content: ''; position: absolute; inset: -5px 0; }
button:disabled { opacity: .5; cursor: default; }
.ledger-stepper input { appearance: textfield; min-width: 0; width: 5ch; height: 32px; min-height: 0; padding: 0; border: 0; background: transparent; color: var(--ink); font: 800 15px var(--font-d); text-align: center; }
input::-webkit-inner-spin-button, input::-webkit-outer-spin-button { appearance: none; }
</style>

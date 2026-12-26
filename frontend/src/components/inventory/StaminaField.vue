<template>
  <div class="stamina-row" :class="{ single: compact && !name, compact }" role="group" :aria-label="title">
    <div class="stamina-head">
      <label :for="id">{{ name }}<span>体力</span></label>
      <span class="stamina-hours" role="status">{{ hint }}</span>
    </div>
    <div class="stamina-controls">
      <span class="stamina-stepper">
        <button type="button" :aria-label="`${title}减 1 小时`" :disabled="disabled || !Number(value)" @click="step(-1)"><Minus :size="15" aria-hidden="true" /></button>
        <input :id="id" :value="value" :aria-label="(name || '消耗') + '体力'" type="text" inputmode="numeric" :placeholder="!compact || name ? '选填' : '体力'" :enterkeyhint="compact ? 'done' : undefined" @focus="compact && $event.target.select()" :disabled="disabled" @input="type($event.target.value)" />
        <small v-if="compact && total" class="stamina-total" :class="{ long: value.length > 3 }" aria-hidden="true">{{ total }}小时</small>
        <button type="button" :aria-label="`${title}加 1 小时`" :disabled="disabled" @click="step(1)"><Plus :size="15" aria-hidden="true" /></button>
      </span>
      <button type="button" class="stamina-shift" :disabled="disabled" @click="step(8)">+8 小时</button>
      <button type="button" class="stamina-feiyun" :aria-pressed="feiyun" :disabled="disabled" title="带飞云每小时 9 点，不带每小时 10 点" @click="toggle">
        <span class="feiyun-avatar"><OperatorImage operator-id="char_030_feiyun" alt="" :position-y="54" /></span>
        <span v-if="compact" class="feiyun-check" aria-hidden="true"><Check v-if="feiyun" :size="9" :stroke-width="4" /></span>带飞云
      </button>
    </div>
  </div>
</template>

<script setup>
import { computed, useId } from 'vue'
import { Check, Minus, Plus } from '@lucide/vue'
import OperatorImage from '../operator/OperatorImage.vue'
import { staminaFromHours } from '../../utils/rewardScreenshot/dispatchStamina.js'

const props = defineProps({ compact: Boolean, modelValue: Object, name: { type: String, default: '' }, feiyunDefault: Boolean, disabled: Boolean })
const emit = defineEmits(['update:modelValue'])
const id = useId()
const title = computed(() => props.name + '体力')
const feiyun = computed(() => props.modelValue?.feiyun ?? props.feiyunDefault)
const value = computed(() => props.modelValue?.value ?? '')
const total = computed(() => (props.modelValue?.with ?? 0) + (props.modelValue?.without ?? 0))
const hint = computed(() => !value.value ? `每小时 ${feiyun.value ? 9 : 10} 点` : !total.value ? '凑不出整小时' : `共 ${total.value} 小时`)

function type(value) {
  const cost = /^\d+$/.test(value) ? Number(value) : NaN
  let enabled = feiyun.value
  if (cost % 9 === 0 && cost % 10) enabled = true
  else if (cost % 10 === 0 && cost % 9) enabled = false
  // 手填时优先选当前费率，否则用能凑足体力的最少飞云小时数。
  const discounted = enabled && cost % 9 === 0 ? cost / 9 : (10 - cost % 10) % 10
  const hours = Number.isSafeInteger(cost) && 9 * discounted <= cost
    ? { with: discounted, without: (cost - discounted * 9) / 10 } : { with: 0, without: 0 }
  emit('update:modelValue', { ...hours, value, feiyun: enabled })
}
function step(count) {
  const hours = { with: props.modelValue?.with || 0, without: props.modelValue?.without || 0 }
  const first = feiyun.value ? 'with' : 'without'
  const key = count < 0 && !hours[first] ? (feiyun.value ? 'without' : 'with') : first
  hours[key] = Math.max(0, hours[key] + count)
  const enabled = hours.with && !hours.without ? true : hours.without && !hours.with ? false : feiyun.value
  emit('update:modelValue', staminaFromHours(hours, enabled))
}
function toggle() {
  const enabled = !feiyun.value
  if (!total.value || props.modelValue.with && props.modelValue.without) {
    emit('update:modelValue', { with: 0, without: 0, ...props.modelValue, value: value.value, feiyun: enabled })
    return
  }
  emit('update:modelValue', staminaFromHours(enabled ? { with: total.value, without: 0 } : { with: 0, without: total.value }, enabled))
}
</script>

<style scoped>
.stamina-row { display: grid; flex: 1 1 100%; gap: 8px; min-width: 0; max-width: 360px; }
.stamina-head { display: flex; align-items: baseline; gap: 8px; line-height: 1.5; }
.stamina-head label { font-size: 13px; font-weight: 600; }
.stamina-hours { color: var(--ink-60); font-size: 12px; font-variant-numeric: tabular-nums; }
.stamina-controls { display: flex; align-items: center; gap: 8px; }
.stamina-stepper { display: flex; flex: 1 1 112px; min-width: 0; height: var(--control-h); border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
.stamina-stepper:focus-within { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
button { position: relative; display: inline-flex; align-items: center; justify-content: center; color: var(--ink); font: 600 13px/1 var(--font-b); white-space: nowrap; cursor: pointer; }
button:disabled { cursor: not-allowed; opacity: .45; }
button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 2px; }
.stamina-stepper button { flex: 0 0 34px; border: 0; background: transparent; color: var(--ink-60); }
.stamina-stepper button:focus-visible { outline-offset: -4px; }
.stamina-stepper input { flex: 1; width: 0; min-width: 0; height: 100% !important; margin: 0; padding: 0; border: 0; border-radius: 0; background: transparent; color: var(--ink); font: 400 14px/1 var(--font-b); font-variant-numeric: tabular-nums; text-align: center; }
.stamina-stepper input, .stamina-stepper input:focus { min-height: 0 !important; outline: none; box-shadow: none; }
.stamina-stepper input::placeholder { color: var(--ink-60); font-size: 12px; }
.stamina-shift, .stamina-feiyun { flex: none; height: var(--control-h); border: 1px solid var(--line); border-radius: 8px; background: var(--surface); }
.stamina-shift { padding: 0 10px; }
.stamina-feiyun { gap: 6px; padding: 0 10px 0 6px; color: var(--ink); }
.feiyun-avatar { width: 24px; height: 24px; overflow: hidden; border-radius: 50%; background: var(--line); }
.feiyun-avatar > :deep(*) { display: block; width: 100%; height: 100%; object-fit: cover; object-position: 50% 54%; transform: translateX(-1px) scale(1.2); }
.stamina-row:not(.compact) .stamina-feiyun[aria-pressed="false"] { color: var(--ink-60); }
.stamina-row:not(.compact) .stamina-feiyun[aria-pressed="false"] .feiyun-avatar { filter: grayscale(1); opacity: .5; }
.feiyun-check { position: absolute; left: 19px; bottom: 4px; display: grid; place-items: center; width: 14px; height: 14px; border: 1.5px solid var(--ink-60); border-radius: 50%; background: var(--surface); }
.stamina-feiyun[aria-pressed="true"] .feiyun-check { border-color: var(--tea); background: var(--tea); color: var(--on-strong); }
.stamina-total { display: none; }
.stamina-feiyun[aria-pressed="true"] { border-color: var(--theme-focus, var(--tea)); box-shadow: inset 0 0 0 .5px var(--theme-focus, var(--tea)); color: var(--ink); }
@media (hover: hover) { button:hover:not(:disabled) { background: var(--cream); } .stamina-stepper button:hover:not(:disabled) { background: transparent; color: var(--ink); } }
@media (max-width: 767px) {
  .single .stamina-head { display: none; }
  .compact:not(.single) { grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 6px; }
  .compact:not(.single) :is(.stamina-hours, .stamina-head label span) { display: none; }
  .compact:not(.single) .stamina-controls { gap: 6px; }
  .compact:not(.single) .stamina-stepper { container-type: inline-size; }
  .compact:not(.single) .stamina-stepper button { flex-basis: 27px; }
  .compact:not(.single) .stamina-shift { padding-inline: 7px; }
  .compact .stamina-total { display: block; align-self: center; flex: none; margin-left: -6px; color: var(--ink-60); font-size: 11px; white-space: nowrap; }
  .compact:not(.single) .stamina-total { flex: none; white-space: nowrap; margin-left: 0; }
  @container (max-width: 145px) { .compact:not(.single) .stamina-total.long { display: none; } }
  @container (max-width: 128px) { .compact:not(.single) .stamina-total { display: none; } }
  .stamina-row { max-width: none; }
  .stamina-stepper input { font-size: 16px; }
  button::after { content: ''; position: absolute; inset: -4px 0; }
}
</style>

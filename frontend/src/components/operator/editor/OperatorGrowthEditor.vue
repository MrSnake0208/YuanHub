<template>
  <section id="operator-editor-level" class="mod mod-level" aria-labelledby="editor-heading-level" tabindex="-1">
    <header class="mod-head">
      <h3 id="editor-heading-level" :title="title">等级与修为</h3>
      <slot name="actions" />
    </header>
    <div class="level-grid">
      <div class="editor-field">
        <span class="field-label">等级<slot name="levelHint" /></span>
        <OperatorStepper :model-value="level" :min="min" :max="OPERATOR_LEVEL_MAX" :revert-invalid="revertInvalid" label="等级" @update:model-value="emit('update:level', $event)" />
      </div>
      <div class="editor-field">
        <span class="field-label">修为<small :class="{ 'is-over': elite > maxElite }">{{ Number(elite) === maxElite ? '已满' : '上限' }} {{ maxElite }}</small></span>
        <OperatorStepper :model-value="elite" :min="min" :max="maxElite" :revert-invalid="revertInvalid" label="修为" @update:model-value="emit('update:elite', $event)" />
      </div>
    </div>
    <div class="quick">
      <button v-for="[lv, rank] in [[100, 17], [90, 15], ...extraPresets]" :key="lv" type="button" class="mini-chip"
        :class="{ on: Number(level) === lv && Number(elite) === rank }"
        :aria-pressed="Number(level) === lv && Number(elite) === rank"
        @click="emit('preset', lv, rank)">{{ lv }}/{{ rank }}</button>
    </div>
    <slot />
  </section>
</template>

<script setup>
import { OPERATOR_LEVEL_MAX } from '@/utils/operatorGrowthRules.js'
import OperatorStepper from './OperatorStepper.vue'

defineProps({
  title: String,
  level: [Number, String],
  elite: [Number, String],
  min: { type: Number, default: 0 },
  revertInvalid: Boolean,
  maxElite: { type: Number, required: true },
  extraPresets: { type: Array, default: () => [] },
})
const emit = defineEmits(['update:level', 'update:elite', 'preset'])
</script>

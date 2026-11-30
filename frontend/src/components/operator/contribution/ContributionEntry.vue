<template>
  <p v-if="!operator && !dismissed" class="pcx-entry-notice">
    <Sparkles :size="15" aria-hidden="true" />
    <span>面板共建进行中<template v-if="contributionLastDay">，收集到 {{ contributionLastDay }}</template>。</span>
    <router-link class="pcx-text-btn touch-target" :to="contributionRoute()">去看看</router-link>
    <button type="button" class="pcx-icon-btn touch-target" aria-label="收起面板共建提示" @click="dismissed = true"><X :size="16" aria-hidden="true" /></button>
  </p>
  <button v-else-if="operator" type="button" class="pcx-entry-row" @click="$emit('open', contributionRoute(operator, target))">
    <Camera :size="16" aria-hidden="true" />
    <span class="pcx-entry-row-main">
      <strong>面板共建 · 已确认 {{ operator.done }}/{{ operator.items.length }} 项</strong>
      <small v-if="latest">你的{{ latestLabel }}截图{{ RECEIPT_LABEL[latest.status] }}</small>
      <small v-else-if="target">你的{{ operator.name }}现在能补 {{ target.label }}</small>
    </span>
    <ChevronRight :size="16" aria-hidden="true" />
  </button>
</template>

<script setup>
import { computed, ref } from 'vue'
import { Camera, ChevronRight, Sparkles, X } from '@lucide/vue'
import { contributionLastDay } from '@/store/operatorContribution.js'
import { contributionRoute, RECEIPT_LABEL, receiptTarget, targetLabel } from './model.js'
import './contribution.css'

const props = defineProps({ operator: Object, receipts: { type: Array, default: () => [] } })
defineEmits(['open'])
const dismissed = ref(false)
const latest = computed(() => props.receipts.find(row => row.game === props.operator?.game && row.operator_id === props.operator?.id))
const latestLabel = computed(() => {
  const row = latest.value
  if (!row) return ''
  return targetLabel(receiptTarget(row))
})
const target = computed(() => {
  if (!latest.value) return props.operator?.now[0]
  return props.operator?.items.find(item => item.id === receiptTarget(latest.value)) || props.operator?.now[0]
})
</script>

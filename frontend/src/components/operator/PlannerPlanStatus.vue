<template>
  <small class="plan-status" :class="'is-' + state">{{ label }}</small>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({ plan: { type: Object, required: true }, hasMembers: Boolean })
const state = computed(() => props.plan.status === 'paused' ? 'paused'
  : props.plan.status === 'scheduled' ? 'scheduled' : props.hasMembers ? 'active' : 'empty')
const label = computed(() => {
  if (state.value === 'paused') return '已暂停'
  if (state.value === 'active') return '进行中'
  if (state.value === 'scheduled' && props.plan.startDate) {
    const [, month, day] = props.plan.startDate.split('-')
    return Number(month) + '/' + Number(day) + ' 开始'
  }
  return '未开始'
})
</script>

<style scoped>
.plan-status { display: inline-block; flex: none; padding: 3px 9px; border-radius: 99px; background: var(--cream); color: var(--ink-60); font-size: 12px; font-weight: 800; white-space: nowrap; }
.plan-status.is-active { background: var(--theme-success-wash, rgba(109, 148, 116, .12)); color: var(--theme-success-text, #6d9474); }
.plan-status.is-scheduled { background: var(--theme-info-wash, rgba(102, 143, 167, .12)); color: var(--theme-info-text, #4f7590); }
</style>

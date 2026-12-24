<template>
  <PlannerGrowthOverlay :title="title" :anchor="anchor" :busy="busy" @close="requestClose">
    <div class="se-grid" role="radiogroup" aria-label="当时的化极进度">
      <button :disabled="busy" v-for="item in stages" :key="item.stage" type="button" role="radio" class="se-item"
        :aria-checked="picked === item.stage" @click="picked = item.stage">{{ item.label }}</button>
    </div>
    <p class="se-note">只用来算这一次，不会改密探现在的星级。</p>
    <p v-if="error" class="sh-edit-error" role="alert">{{ error }}</p>
    <div class="se-foot">
      <button :disabled="busy" type="button" class="sh-btn-ghost" @click="$emit('close')">取消</button>
      <button :disabled="busy || !picked" type="button" class="sh-btn-primary" @click="$emit('save', picked)">{{ busy ? '保存中…' : '保存' }}</button>
    </div>
  </PlannerGrowthOverlay>
</template>

<script setup>
import { computed, ref } from 'vue'
import PlannerGrowthOverlay from '../operator/PlannerGrowthOverlay.vue'
import { dayParts } from '../../data/inventory/heartPickup.js'
import { dialog } from '../../utils/dialog.js'
const props = defineProps({ busy: Boolean, error: String, anchor: Object, range: Array, day: String, today: String })
const emit = defineEmits(['close', 'save'])
const parts = dayParts(props.day, props.today)
const title = parts.prefix + parts.day + '盘点时升到哪了'
const picked = ref(0)
const [from, to] = props.range
const stages = Array.from({ length: to - from + 1 }, (_, index) => {
  const stage = from + index, star = Math.floor((stage - 1) / 6) + 1, node = (stage - 1) % 6
  return { stage, label: node ? star + ' 星 · ' + node + ' 节点' : star + ' 星' }
})
const dirty = computed(() => picked.value !== 0)
async function requestClose() {
  if (!dirty.value || await dialog.confirm({ title: '放弃未保存的修改？', message: '这次填写的内容会丢失。', confirmText: '放弃修改', cancelText: '继续编辑' })) emit('close')
}
</script>

<style scoped>
.se-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
.se-item { height: 34px; border: 1px solid var(--line); border-radius: 8px; background: var(--surface); color: var(--ink); font: 700 12.5px var(--font-b); cursor: pointer; }
.se-item[aria-checked='true'] { border-color: var(--accent); background: var(--yellow); font-weight: 800; }
.se-note { margin: 10px 0 0; color: var(--ink-60); font-size: 12px; }
.se-foot { display: flex; justify-content: flex-end; gap: 6px; margin-top: 14px; }
.se-foot button { height: 32px; }
</style>

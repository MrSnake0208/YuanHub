<template>
  <details class="editor-panel-comparison" @toggle="expanded = $event.currentTarget.open">
    <summary>地宫基础面板</summary>
    <template v-if="expanded">
      <p>等级上限 40 级，保留实际修为。以下为开场效果生效前的数值。</p>
      <p role="status">
        <template v-if="result?.status === 'calculated'">
          生命 <strong>{{ result.hp.toLocaleString('zh-CN') }}</strong>
          · 攻击 <strong>{{ result.attack.toLocaleString('zh-CN') }}</strong>
          <template v-if="result.assumed_fields?.length"> · 按未突破估算</template>
        </template>
        <template v-else>{{ operatorPanelHint(result, state.status) || '正在读取养成与配装…' }}</template>
      </p>
      <OperatorLevelBreakthroughSelect
        v-if="preview && (result?.missing_fields?.includes('level_breakthrough_stage') || result?.assumed_fields?.includes('level_breakthrough_stage'))"
        :level="preview.input.level"
        :model-value="breakthroughStage"
        @update:model-value="$emit('confirm-breakthrough', $event)"
      />
      <button v-if="state.status === 'failed'" type="button" class="btn small" @click="request.retry()">重试地宫计算</button>
    </template>
  </details>
</template>

<script setup>
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { previewOperatorPanel } from '../../api/operator.js'
import { createOperatorPanelRequest, operatorPanelHint } from '../../utils/operatorPanelRequest.js'
import OperatorLevelBreakthroughSelect from './OperatorLevelBreakthroughSelect.vue'

const props = defineProps({
  preview: { type: Object, default: null },
  breakthroughStage: { type: Number, default: null },
})
defineEmits(['confirm-breakthrough'])

const expanded = ref(false)
const state = ref({ status: 'idle', result: null })
const result = computed(() => state.value.result)
const request = createOperatorPanelRequest({
  request: previewOperatorPanel,
  publish: next => { state.value = next },
})

watch([expanded, () => props.preview?.key, () => props.breakthroughStage], ([open, key, stage]) => {
  request.update(open && key ? {
    key: JSON.stringify([key, stage]),
    input: { ...props.preview.input, level_breakthrough_stage: stage, scene: 'dungeon' },
  } : null)
})
onBeforeUnmount(request.dispose)
</script>

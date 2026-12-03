<template>
  <section class="pcx-card pcx-receipt" :class="'is-' + status" aria-live="polite">
    <h3><component :is="icons[status]" :size="17" aria-hidden="true" />{{ title }}</h3>
    <p v-if="status === 'withdrawn'">站务不会核对这批截图。</p>
    <p v-else-if="status === 'reshoot'" class="pcx-reason-text">{{ receipt.reason }}</p>
    <p v-else-if="status === 'duplicate'">
      {{ receipt.staff_repeated_ids.length ? '站务刚整理好这批截图中的项目。' : '' }}同一项只计一次。
    </p>
    <p v-if="receipt.adopted_ids.length">确认了 {{ labels(receipt.adopted_ids) }}。</p>
    <p v-if="receipt.repeated_ids.length">用于复核：{{ labels(receipt.repeated_ids) }}。</p>
    <p v-if="status === 'accepted' && operator" class="pcx-muted">{{ operator.name }}整体已确认 {{ operator.done }}/{{ operator.items.length }} 项。</p>
    <ContributionImages :receipt="receipt" :mark="receipt.problem" @zoom="$emit('zoom', $event)" />
    <p class="pcx-muted pcx-receipt-meta">
      {{ contributionDateTime(receipt.created_at) }} 提交 {{ receipt.image_count }} 张
      <template v-if="receipt.reviewed_at"> · {{ contributionDateTime(receipt.reviewed_at) }}核对</template>
      <template v-if="receipt.withdrawn_at"> · {{ contributionDateTime(receipt.withdrawn_at) }} 撤回</template>
    </p>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { AlertCircle, CheckCircle2, CircleX, Clock, Info } from '@lucide/vue'
import { contributionDateTime } from '@/store/operatorContribution.js'
import ContributionImages from './ContributionImages.vue'
import { coveredTargetLabels, targetLabel } from './model.js'

const props = defineProps({
  receipt: { type: Object, required: true },
  operator: Object
})
defineEmits(['zoom'])
const icons = { pending: Clock, reshoot: AlertCircle, accepted: CheckCircle2, duplicate: Info, withdrawn: CircleX }
const status = computed(() => props.receipt.status)
const title = computed(() => {
  const name = props.receipt.operator_name
  if (status.value === 'pending') {
    const covered = coveredTargetLabels(props.receipt, props.operator)
    return `已收到${name}的${targetLabel(props.receipt.target_id)}${covered ? `（含 ${covered}）` : ''}，等待核对`
  }
  if (status.value === 'reshoot') return '这批截图需要补拍'
  if (status.value === 'accepted') return `${name}的实拍已采用`
  if (status.value === 'withdrawn') return `已撤回${name}的${targetLabel(props.receipt.target_id)}`
  return '你的图已用于复核'
})

const labels = ids => ids.map(targetLabel).join('、')
</script>

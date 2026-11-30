<template>
  <section class="pcx-card pcx-receipt" :class="'is-' + status" aria-live="polite">
    <h3><component :is="icons[status]" :size="17" aria-hidden="true" />{{ title }}</h3>
    <template v-if="status === 'pending'">
      <p v-if="item?.state === 'staff'">站务刚整理好这一项，你的图核对后会用于复核，进度只计一次。</p>
      <p v-else>
        <template v-if="group && item?.state === 'pending'">核对通过后，「{{ group.label }}」会从 {{ done }}/{{ group.items.length }} 变成 {{ done + 1 }}/{{ group.items.length }}。</template>
        <template v-else>核对后会在这里显示具体结果。</template>
        总览的「我的投稿」也可以找到这条回执。
      </p>
    </template>
    <p v-else-if="status === 'reshoot'" class="pcx-reason-text">{{ receipt.reason }}</p>
    <p v-else-if="status === 'duplicate'">
      {{ receipt.staff_repeated_ids.length ? '站务刚整理好这批截图中的项目。' : '' }}同一项只计一次。
    </p>
    <p v-if="receipt.adopted_ids.length">确认了 {{ labels(receipt.adopted_ids) }}。<strong v-if="group && done === group.items.length">「{{ group.label }}」{{ done }}/{{ group.items.length }} 已收齐。</strong></p>
    <p v-if="receipt.repeated_ids.length">用于复核：{{ labels(receipt.repeated_ids) }}。</p>
    <p v-if="status === 'accepted' && operator" class="pcx-muted">{{ operator.name }}整体已确认 {{ operator.done }}/{{ operator.items.length }} 项。这些实拍会用来核对{{ contributionEndDate ? ' ' + contributionEndDate : '' }}上线的面板自动计算。</p>
    <ContributionImages :receipt="receipt" :mark="receipt.problem" @zoom="$emit('zoom', $event)" />
    <p class="pcx-muted pcx-receipt-meta">
      {{ contributionDateTime(receipt.created_at) }} 提交 {{ receipt.image_count }} 张
      <template v-if="receipt.reviewed_at"> · {{ contributionDateTime(receipt.reviewed_at) }}核对</template>
    </p>
  </section>
</template>

<script setup>
import { computed } from 'vue'
import { AlertCircle, CheckCircle2, Clock, Info } from '@lucide/vue'
import { contributionDateTime, contributionEndDate } from '@/store/operatorContribution.js'
import ContributionImages from './ContributionImages.vue'
import { countDone, targetLabel } from './model.js'

const props = defineProps({
  receipt: { type: Object, required: true },
  status: { type: String, required: true },
  item: Object,
  group: Object,
  operator: Object
})
defineEmits(['zoom'])
const icons = { pending: Clock, reshoot: AlertCircle, accepted: CheckCircle2, duplicate: Info }
const done = computed(() => props.group ? countDone(props.group.items) : 0)
const title = computed(() => {
  const name = props.receipt.operator_name
  const target = props.item?.label || targetLabel(props.receipt.target_id)
  if (props.status === 'pending') return `已收到${name}的${target}，等待核对`
  if (props.status === 'reshoot') return '这批截图需要补拍'
  if (props.status === 'accepted') return props.item ? `你补齐了${name}的${target}` : `${name}的实拍已采用`
  return '你的图已用于复核'
})

const labels = ids => ids.map(targetLabel).join('、')
</script>

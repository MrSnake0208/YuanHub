<template>
  <button v-if="!open" ref="trigger" type="button" class="fw-fact-btn touch-target" @click="open = true">查看邮箱</button>
  <form v-else class="contact-check" aria-label="查看提交人邮箱" @submit.prevent="reveal" @keydown.esc.stop.prevent="close">
    <template v-if="!result">
      <select v-model="purpose" aria-label="查看事由" required :disabled="busy">
        <option value="" disabled>选择查看事由</option>
        <option value="FOLLOW_UP">联系提交人跟进本单</option>
        <option value="ACCOUNT_SUPPORT">核对本单账号问题</option>
      </select>
      <input ref="field" type="password" autocomplete="current-password" required maxlength="256"
        placeholder="当前账号密码" aria-label="当前账号密码" :disabled="busy" />
      <button type="submit" class="feedback-button" :disabled="busy || !purpose">验证并查看</button>
      <small>本次查看会记录事由和结果。</small>
    </template>
    <span v-else role="status" class="fw-reporter-email">{{ result }}</span>
    <button type="button" class="feedback-button" @click="close">{{ result ? '隐藏' : '取消' }}</button>
    <span v-if="error" role="alert">{{ error }}</span>
  </form>
</template>

<script setup>
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { revealReporterContact } from '@/api/feedback.js'

const props = defineProps({ ticketId: { type: String, required: true }, viewer: { type: String, required: true } })
const open = ref(false)
const trigger = ref(null)
const field = ref(null)
const purpose = ref('')
const result = ref('')
const error = ref('')
const busy = ref(false)
let pending
let timer

function reset() {
  pending?.abort()
  pending = null
  clearTimeout(timer)
  open.value = busy.value = false
  result.value = purpose.value = error.value = ''
  if (field.value) field.value.value = ''
}
function close() {
  reset()
  nextTick(() => trigger.value?.focus())
}
function hideWhenInactive() {
  if (document.hidden) reset()
}
onMounted(() => document.addEventListener('visibilitychange', hideWhenInactive))
onBeforeUnmount(() => {
  document.removeEventListener('visibilitychange', hideWhenInactive)
  reset()
})

async function reveal() {
  if (busy.value || !purpose.value || !field.value?.value) return
  const controller = new AbortController()
  pending = controller
  busy.value = true
  error.value = ''
  try {
    const request = revealReporterContact(props.ticketId, purpose.value, field.value.value, props.viewer, controller.signal)
    field.value.value = ''
    const data = await request
    if (pending !== controller) return
    result.value = data?.email || '未登记邮箱'
    timer = setTimeout(reset, 30000)
  } catch {
    if (pending === controller) error.value = '无法查看，请核对权限和当前账号密码。'
  } finally {
    if (pending === controller) busy.value = false
  }
}
</script>

<style scoped>
.contact-check { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; min-width: 0; overflow-wrap: anywhere; }
.contact-check :is(input, select) { max-width: 100%; min-width: 0; font: inherit; color: inherit; }
</style>

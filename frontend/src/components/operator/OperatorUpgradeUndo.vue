<template>
  <span class="upgrade-undo">
    <span v-if="done || alreadyUndone" role="status">本次升级已撤销</span>
    <button v-else type="button" data-record-action="undo-upgrade" :disabled="disabled || busy" @click="undo">{{ busy ? '核对中…' : '撤销本次升级' }}</button>
    <span v-if="error" role="alert">{{ error }}</span>
  </span>
</template>

<script setup>
import { onBeforeUnmount, ref, watch } from 'vue'
import { previewOperatorUpgradeUndo, undoOperatorUpgrade } from '../../api/operator.js'
import { auth } from '../../store/auth.js'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({
  accountId: { type: String, required: true }, transactionId: { type: String, required: true },
  name: { type: String, default: '' }, disabled: Boolean, alreadyUndone: Boolean
})
const emit = defineEmits(['undone'])
const busy = ref(false)
const done = ref(false)
const error = ref('')
let context = 0
watch(() => [props.accountId, props.transactionId, auth.userInfo?.id, auth.isLoggedIn], () => {
  context++
  busy.value = false
  done.value = false
  error.value = ''
}, { flush: 'sync' })
onBeforeUnmount(() => { context++ })

async function undo() {
  if (busy.value || props.disabled || !auth.isLoggedIn) return
  const { accountId, transactionId } = props
  const seq = context
  busy.value = true
  error.value = ''
  try {
    const preview = await previewOperatorUpgradeUndo(accountId, transactionId)
    if (seq !== context) return
    if (!preview.undone_at) {
      const confirmed = await dialog.confirm({
        title: '撤销本次升级？',
        message: '将恢复' + (props.name || preview.operator_name || '这位密探') + '升级前的养成和关联密探的共享进度，并退还本次消耗的全部材料。',
        confirmText: '撤销升级'
      })
      if (!confirmed || seq !== context || props.disabled) return
      await undoOperatorUpgrade(accountId, transactionId)
      if (seq !== context) return
    }
    done.value = true
    emit('undone', preview.operator_id)
  } catch (err) {
    if (seq === context) error.value = err?.message || '无法撤销升级，请重新核对'
  } finally {
    if (seq === context) busy.value = false
  }
}
</script>

<style scoped>
.upgrade-undo { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 4px; }
.upgrade-undo button { padding: 4px 8px; color: var(--ink); background: var(--surface); border: 1px solid var(--line); border-radius: 5px; font: inherit; cursor: pointer; }
.upgrade-undo [role="alert"] { color: var(--theme-danger-text, var(--rouge)); }
</style>

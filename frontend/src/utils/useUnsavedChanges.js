import { onBeforeUnmount, onMounted } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import { dialog } from './dialog.js'

export function useUnsavedChanges(isDirty, label, { allowHashChange = false, ...options } = {}) {
  let pending = null
  async function confirmDiscard() {
    if (!isDirty.value) return true
    // One confirmation authorizes one action; later clicks must not consume it.
    if (pending || dialog._state?.visible) return false
    pending = dialog.confirm({
      title: '放弃未保存修改？',
      message: label + '尚未保存，离开后本次修改将丢失。',
      type: 'danger',
      confirmText: '放弃修改',
      cancelText: '继续编辑',
      ...options,
    })
    try { return await pending } finally { pending = null }
  }

  function beforeUnload(event) {
    if (!isDirty.value) return
    event.preventDefault()
    event.returnValue = ''
  }

  onBeforeRouteLeave(confirmDiscard)
  onBeforeRouteUpdate((to, from) => {
    if (allowHashChange && to.fullPath.split('#')[0] === from.fullPath.split('#')[0]) return true
    return confirmDiscard()
  })
  onMounted(() => window.addEventListener('beforeunload', beforeUnload))
  onBeforeUnmount(() => window.removeEventListener('beforeunload', beforeUnload))
  return confirmDiscard
}

import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import {
  actionKey, beginRegistration, cancelRegistration, displayRegistration, getDocuments,
  registrationResult, verifyNotice
} from '../api/consent.js'

// Keep the one-time challenge and the read-only result reference out of history and browser storage.
export function useRegistrationNotice(email, resetDelivery) {
  const docs = shallowRef(null)
  const error = ref(''), adult = ref(false), accepted = ref(false), generation = ref(0), uncertain = ref(false)
  const ready = computed(() => docs.value?.enabled === false || (docs.value?.enabled === true && !error.value))
  let flow, receipt, lookup, seq = 0
  let deliveryId

  function clear(cancel = true) {
    seq++
    if (cancel && flow && !uncertain.value) void cancelRegistration(flow).catch(() => {})
    flow = receipt = lookup = deliveryId = undefined
    error.value = ''
    adult.value = accepted.value = uncertain.value = false
    generation.value = 0
    resetDelivery()
  }
  async function load() {
    clear()
    docs.value = null
    const request = seq
    try {
      const index = await getDocuments()
      if (seq === request) docs.value = index
    } catch {
      if (seq === request) error.value = '暂时无法确认当前版本，请重试。'
    }
  }
  async function command(create) {
    if (!ready.value) throw new Error('请先核对本站说明。')
    if (!docs.value.enabled) return undefined
    if (!adult.value) throw new Error('请先确认已满 18 周岁。')
    if (create && (!accepted.value || !generation.value)) throw new Error('请获取本次验证码并接受用户协议。')
    const request = seq
    if (!flow) {
      const start = await beginRegistration()
      if (request !== seq) throw new Error('邮箱已变更，请重新获取验证码。')
      verifyNotice(docs.value, start?.notice)
      if (!start.flow || !start.lookup || document.hidden) throw new Error('请返回页面重新获取验证码。')
      const shown = await displayRegistration(start.flow, start.notice)
      if (request !== seq || !shown?.receipt || !adult.value) throw new Error('请重新核对注册信息。')
      flow = start.flow
      receipt = shown
      lookup = start.lookup
    }
    if (!deliveryId) deliveryId = actionKey()
    return {
      flow, notice: receipt, adult: true, generation: generation.value, request_id: create ? actionKey() : deliveryId,
      ...(create ? { accept_terms: true } : {})
    }
  }
  function delivered(command) {
    if (!command) return true
    if (flow !== command.flow || deliveryId !== command.request_id || generation.value !== command.generation) return false
    generation.value++
    deliveryId = undefined
    return true
  }
  async function checkResult() {
    const request = seq
    const result = await registrationResult(lookup)
    if (request !== seq) return false
    if (result?.status === 'completed') return true
    if (result?.status === 'expired') error.value = '本次注册已过期，请重新核对。'
    return false
  }
  function failed(reason, submitting = false) {
    if (['document_changed', 'choice_changed', 'registration_precondition_missing'].includes(reason?.code)) {
      clear()
      error.value = '版本或本次申请已变化，请刷新说明后重试。'
    } else if (submitting && lookup && (!reason?.status || reason.status >= 500)) {
      uncertain.value = true
    }
  }
  watch(email, () => { if (flow || adult.value || accepted.value || generation.value) clear() }, { flush: 'sync' })
  onMounted(load)
  onBeforeUnmount(() => { seq++ })
  return { docs, error, ready, adult, accepted, generation, uncertain, load, command, delivered, checkResult, failed }
}

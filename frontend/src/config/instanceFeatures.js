import { shallowRef } from 'vue'
import { fetchPublicConfig } from '../api/publicConfig.js'

// 仅接收服务端已登记的公开能力。构建开关、管理员预览与个人权限保持原判定。
const toolActions = ['operatorMatch', 'syncDownload', 'dataSync', 'taskExecution']
const keys = ['thirdPartyConnections', ...toolActions, 'publicMediaUpload', 'externalAnalysis', 'crossUserVisibility', 'onlineShare', 'shareOperatorBox', 'shareStarBag']
const shareModes = ['disabled', 'structured', 'full']
const maxAge = 5 * 60 * 1000
const live = shallowRef(null)
const reopenFloor = new Map()
let issuedSeq = 0
let appliedSeq = 0
let failedSeq = 0
let pending
let expiry

function invalidate() {
  clearTimeout(expiry)
  live.value = null
}

function liveValue(key) {
  const snapshot = live.value
  if (keys.includes(key) && snapshot !== null && Date.now() < snapshot.expiresAt &&
      appliedSeq > failedSeq && appliedSeq >= (reopenFloor.get(key) || 0)) return snapshot.features[key]
}

export function shareMode() {
  return liveValue('onlineShare') || 'disabled'
}

export function instanceAllows(key) {
  if (toolActions.includes(key) && liveValue('thirdPartyConnections') !== true) return false
  if (key === 'onlineShare') return shareMode() !== 'disabled'
  if ((key === 'shareOperatorBox' || key === 'shareStarBag') && shareMode() === 'disabled') return false
  return liveValue(key) === true
}

export function loadInstanceFeatures() {
  const seq = ++issuedSeq
  pending = fetchPublicConfig().then(data => {
    if (seq <= appliedSeq || seq <= failedSeq) return
    const values = data?.features
    if (data?.schema_version !== 1 || typeof data.revision !== 'string' || !data.revision.trim() ||
        !values || typeof values !== 'object' || Array.isArray(values)) throw new Error('站点配置版本或格式无效')
    const features = {}
    for (const key of keys) {
      if (key === 'onlineShare' ? shareModes.includes(values[key]) : typeof values[key] === 'boolean') features[key] = values[key]
    }
    if (live.value && Date.now() >= live.value.expiresAt) invalidate()
    appliedSeq = seq
    clearTimeout(expiry)
    expiry = setTimeout(invalidate, maxAge)
    live.value = { features, expiresAt: Date.now() + maxAge }
  }).catch(() => {
    failedSeq = Math.max(failedSeq, seq)
    if (failedSeq >= appliedSeq) invalidate()
  }).finally(() => {
    if (seq === issuedSeq) pending = undefined
  })
  return pending
}

// 导航和恢复前台时按需重读。过期计时器只撤销展示，不轮询。
export function refreshInstanceFeatures() {
  if (live.value && Date.now() >= live.value.expiresAt) invalidate()
  if (!live.value || keys.some(key => !Object.hasOwn(live.value.features, key))) {
    return pending || loadInstanceFeatures()
  }
}

export function markDisabled(key) {
  if (!keys.includes(key)) return
  // 此前发出的请求不能重新开放该项，其他已确认的能力仍按原有效期使用。
  reopenFloor.set(key, issuedSeq + 1)
  if (live.value) live.value = { ...live.value, features: { ...live.value.features, [key]: false } }
  return loadInstanceFeatures()
}

import { shallowRef } from 'vue'
import { API_BASE } from '../api/base.js'
import { fetchPublicConfig } from '../api/publicConfig.js'

// 仅接收服务端已登记的公开能力。构建开关、管理员预览与个人权限保持原判定。
const toolActions = ['operatorMatch', 'syncDownload', 'dataSync', 'taskExecution']
const keys = ['thirdPartyConnections', ...toolActions, 'publicMediaUpload', 'externalAnalysis', 'crossUserVisibility', 'onlineShare', 'shareOperatorBox', 'shareStarBag']
const shareModes = ['disabled', 'structured', 'full']
const maxAge = 5 * 60 * 1000
const storageKey = `yh_instance_features_v1:${API_BASE}`
const live = shallowRef(readSnapshot())
// 持久化的快照只用于首屏，首次导航仍向当前站点确认。
let expiresAt = 0
let issuedSeq = 0
let settledSeq = 0
let pending
const lastFailure = shallowRef(0)

function publicFeatures(values) {
  if (!values || typeof values !== 'object' || Array.isArray(values)) return null
  const features = {}
  for (const key of keys) {
    if (key === 'onlineShare' ? shareModes.includes(values[key]) : typeof values[key] === 'boolean') features[key] = values[key]
  }
  return features
}

function readSnapshot() {
  try {
    return publicFeatures(JSON.parse(localStorage.getItem(storageKey)))
  } catch {
    return null
  }
}

function applySnapshot(features) {
  live.value = features
  try {
    localStorage.setItem(storageKey, JSON.stringify(features))
  } catch {
    // 浏览器禁用存储时仍使用本次会话的快照。
  }
}

export function lastInstanceRefreshFailure() {
  return lastFailure.value
}

function liveValue(key) {
  if (keys.includes(key)) return live.value?.[key]
}

export function shareMode() {
  return liveValue('onlineShare') || 'disabled'
}

export function connectionsDisabled() {
  return liveValue('thirdPartyConnections') === false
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
    if (seq <= settledSeq) return
    const features = publicFeatures(data?.features)
    if (data?.schema_version !== 1 || typeof data.revision !== 'string' || !data.revision.trim() || !features) {
      throw new Error('站点配置版本或格式无效')
    }
    settledSeq = seq
    expiresAt = Date.now() + maxAge
    applySnapshot(features)
  }).catch(() => {
    if (seq <= settledSeq) return
    settledSeq = seq
    expiresAt = 0
    lastFailure.value = seq
  }).finally(() => {
    if (seq === issuedSeq) pending = undefined
  })
  return pending
}

// 过期只影响下一次按需重读，等待和失败期间保留最近一次确认的展示。
export function refreshInstanceFeatures() {
  if (!live.value || Date.now() >= expiresAt || keys.some(key => !Object.hasOwn(live.value, key))) {
    return pending || loadInstanceFeatures()
  }
}

export function markDisabled(key) {
  if (!keys.includes(key)) return
  // 拒绝关闭前发出的响应，避免旧值重新写回内存和本地快照。
  settledSeq = issuedSeq
  expiresAt = 0
  if (live.value) applySnapshot({ ...live.value, [key]: key === 'onlineShare' ? 'disabled' : false })
  return loadInstanceFeatures()
}

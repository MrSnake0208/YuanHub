import { computed, shallowRef } from 'vue'
import { subscribeCatalog } from '../api/catalogCache.js'
import { getOperatorCatalog } from '../api/operator.js'
import { catalogAvatar, xinzhiIconUrl as resolveXinzhiIcon } from '../api/images.js'
import { AGENT_CATALOG } from '../data/inventory/catalog.js'

// 密探图鉴 store（Vue shallowRef 单例，无 pinia）
// - 本地目录只作首屏与读取失败时的兜底，后台图鉴按 id 覆盖同名条目（不是只补缺失）
// - 展示字段在此统一规范化：prof 为单个属性字符串、profs 为属性数组，
//   subProf / sub_prof 同理；rarity 统一为数字；本站头像按内容摘要区分版本
// 与 getOperatorCatalog 使用同一目录缓存键。
const OPERATOR_CATALOG_KEY = 'operator'
const fallbackOperators = new Map(AGENT_CATALOG.map(entry => [entry.id, normalizeOperator(entry, null)]))
const fallbackIdsByName = new Map(AGENT_CATALOG.map(entry => [entry.name, entry.id]))
const remoteOperators = shallowRef(new Map())
const catalogSnapshot = shallowRef(null)
let needsRefresh = true
let inFlight

function valueList(value) {
  return (Array.isArray(value) ? value : [value]).filter(Boolean).map(String)
}

function normalizeOperator(entry, base = fallbackOperators.get(entry.id)) {
  // 后台条目缺属性或从属时沿用本地目录，避免已有密探的标签变空。
  const profs = valueList(entry.prof).length ? valueList(entry.prof) : base?.profs || []
  const subProfs = valueList(entry.subProf ?? entry.sub_prof).length ? valueList(entry.subProf ?? entry.sub_prof) : base?.subProfs || []
  return {
    ...entry,
    avatar: catalogAvatar(entry),
    avatarLink: entry.avatarLink ?? entry.avatar_link,
    avatarCrop: entry.avatarCrop ?? entry.avatar_crop,
    portraitLink: entry.portraitLink ?? entry.portrait_link,
    portraitCrop: entry.portraitCrop ?? entry.portrait_crop,
    prof: profs[0] || '',
    profs,
    subProf: subProfs[0] || '',
    sub_prof: subProfs[0] || '',
    subProfs,
    rarity: Number(entry.rarity ?? base?.rarity) || 3
  }
}

const byId = computed(() => new Map([...fallbackOperators, ...remoteOperators.value]))
export const operatorAgents = computed(() => [...byId.value.values()])
const idsByName = computed(() => {
  // 同名的历史条目不再猜测归属，只有唯一匹配才反查 id。
  const index = new Map()
  for (const operator of operatorAgents.value) {
    for (const name of [operator.name, operator.alias, ...(operator.aliases || [])].filter(Boolean)) {
      if (!index.has(name)) index.set(name, operator.id)
      else if (index.get(name) !== operator.id) index.set(name, undefined)
    }
  }
  return index
})

function adoptCatalog(data) {
  if (!Array.isArray(data?.operators)) throw new Error('密探图鉴响应无效')
  if (JSON.stringify(catalogSnapshot.value) === JSON.stringify(data)) return data
  const entries = data.operators.filter(entry => entry && typeof entry.id === 'string' && entry.id &&
    typeof entry.name === 'string' && entry.name)
  remoteOperators.value = new Map(entries.map(entry => [entry.id, normalizeOperator(entry)]))
  catalogSnapshot.value = data
  return data
}

export function useOperatorCatalog() {
  requestOnFirstUse()
  return { operators: operatorAgents, catalogSnapshot }
}

// 按 id 取条目；调用方拿到的始终是合并后的展示字段。
export function getOperator(id) {
  requestOnFirstUse()
  return byId.value.get(id)
}

export function xinzhiIconUrl(operatorId) {
  const entry = operatorId && getOperator(operatorId)
  return resolveXinzhiIcon(operatorId, entry?.xinzhiLink || entry?.xinzhi_link, entry?.xinzhiSha256 || entry?.xinzhi_sha256)
}

export function operatorName(id, fallback = id) {
  return getOperator(id)?.name || fallback
}

// 按名字反查 id：本地目录先命中，新名字交给后台图鉴。
export function operatorIdByName(name) {
  requestOnFirstUse()
  const key = String(name || '')
  return fallbackIdsByName.get(key) || idsByName.value.get(key)
}

export function readOperatorCatalog() {
  needsRefresh = false
  if (inFlight) return inFlight
  // 首次使用只读取一次；失败时继续沿用本地目录，需要重试的调用方再显式调用本函数。
  inFlight = Promise.resolve().then(() => getOperatorCatalog()).then(adoptCatalog).finally(() => { inFlight = undefined })
  return inFlight
}

function requestOnFirstUse() {
  // 读取失败只影响本次同步，继续沿用本地目录。
  if (needsRefresh && typeof window !== 'undefined') void readOperatorCatalog().catch(() => {})
}

// 站务更新图鉴后会重新发布目录，已打开的页面随之同步。
subscribeCatalog(OPERATOR_CATALOG_KEY, data => {
  try { adoptCatalog(data) } catch { /* 异常响应只影响本次同步，继续用已有条目。 */ }
})

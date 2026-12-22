import { catalogAvatar } from '../api/images.js'
import { matchesDiscStatus } from './operatorDiscLoadouts.js'
import { operatorHuaji } from './operatorHuaji.js'
import { operatorAnnotationStatus, operatorAnnotationApiState } from './operatorAnnotations.js'
import { matchesProfSubFilter } from './operatorFilters.js'
import { parseShareLink } from './shareLink.js'
import { OPERATOR_LEVEL_MAX, getMaxEliteForLevel } from './operatorGrowthRules.js'

function text(value) {
  return value == null ? '' : String(value).trim()
}

export function parseOperatorShareToken(input) {
  const target = parseShareLink(input)
  return target?.view === 'operator' ? target.token : ''
}

function operatorId(operator) {
  return text(operator && (operator.operator_id || operator.operatorId || operator.id))
}

const SHARE_PROF_ORDER = { 地: 0, 水: 1, 火: 2, 风: 3, 阳: 4, 阴: 5, 混沌: 6 }

export function operatorShareGrowthState(entry) {
  const growth = entry && entry.growth && typeof entry.growth === 'object' ? entry.growth : {}
  const state = text(growth.growth_state || growth.growthState || entry && (entry.growth_state || entry.growthState))
  const status = operatorAnnotationStatus(state)
  try { return operatorAnnotationApiState(status) } catch (_) { return status }
}

function operatorReleaseOrder(id) {
  const match = text(id).match(/char_(\d+)/)
  return match ? Number(match[1]) : -1
}

function firstProf(entry) {
  const value = entry && entry.prof
  if (Array.isArray(value)) return text(value[0])
  return text(value).split('、')[0]
}

function growthNumber(entry, snakeKey, camelKey) {
  const growth = entry && entry.growth && typeof entry.growth === 'object' ? entry.growth : {}
  const value = growth[snakeKey] != null ? growth[snakeKey] : growth[camelKey]
  return Number(value) || 0
}

export function compareOperatorShareEntries(a, b) {
  let difference = (Number(b && b.rarity) || 0) - (Number(a && a.rarity) || 0)
  if (difference) return difference
  difference = growthNumber(b, 'level', 'level') - growthNumber(a, 'level', 'level')
  if (difference) return difference
  difference = (operatorHuaji({ ...b, ...b?.growth }).stage ?? -1) - (operatorHuaji({ ...a, ...a?.growth }).stage ?? -1)
  if (difference) return difference
  difference = (SHARE_PROF_ORDER[firstProf(a)] ?? 99) - (SHARE_PROF_ORDER[firstProf(b)] ?? 99)
  if (difference) return difference
  difference = operatorReleaseOrder(b && b.id) - operatorReleaseOrder(a && a.id)
  if (difference) return difference
  return text(a && (a.name || a.id)).localeCompare(text(b && (b.name || b.id)), 'zh-CN')
}

export function mergeOperatorShareEntries(share, catalog) {
  const operators = catalog && Array.isArray(catalog.operators) ? catalog.operators : []
  const byId = new Map(operators.map(function (operator, index) {
    return [operatorId(operator), { operator: operator, order: index }]
  }))
  const entries = share && share.entries && typeof share.entries === 'object' ? share.entries : {}
  const tags = Array.isArray(share?.tags) ? share.tags : []

  return Object.entries(entries).map(function ([id, growth]) {
    const hit = byId.get(id)
    const operator = hit ? hit.operator : {}
    return {
      id: id,
      name: text(operator.name) || '未知密探',
      alias: text(operator.alias),
      avatar: text(catalogAvatar(operator)),
      rarity: Number(operator.rarity) || 0,
      prof: Array.isArray(operator.prof) ? operator.prof : text(operator.prof) ? [operator.prof] : [],
      sub_prof: Array.isArray(operator.sub_prof) ? operator.sub_prof : text(operator.sub_prof) ? [operator.sub_prof] : [],
      discs: Array.isArray(operator.discs) ? operator.discs : [],
      sp_of: text(operator.sp_of || operator.spOf),
      oddity_schema: operator.oddity_schema || operator.odditySchema || {},
      growth: growth && typeof growth === 'object' ? growth : {},
      tags: tags.filter(tag => Array.isArray(tag?.operator_ids) && tag.operator_ids.includes(id))
        .map(tag => ({ id: text(tag.id), name: text(tag.name) })),
      order: hit ? hit.order : Number.MAX_SAFE_INTEGER
    }
  }).sort(compareOperatorShareEntries)
}

export function filterOperatorShareEntries(entries, search, prof, subProf, status = 'all', tagId = '', { discStatus = 'all', awakenedOnly = false } = {}) {
  const query = text(search).toLowerCase()
  return (Array.isArray(entries) ? entries : []).filter(function (entry) {
    if (!matchesProfSubFilter(entry, prof, subProf)) return false
    if (!matchesDiscStatus(entry.growth?.disc_loadouts || entry.growth?.discLoadouts, discStatus)) return false
    if (awakenedOnly && operatorHuaji({ ...entry, ...entry.growth }).awakened !== true) return false
    if (tagId && !entry.tags?.some(tag => tag.id === tagId)) return false
    const growthState = operatorShareGrowthState(entry)
    const displayStatus = operatorAnnotationStatus(growthState)
    if (status !== 'all' && displayStatus !== status) return false
    if (!query) return true
    return [entry.name, entry.alias, entry.id].some(function (value) {
      return text(value).toLowerCase().includes(query)
    })
  })
}

export function operatorShareStarLabel(value, isSp) {
  const level = Math.max(0, Math.trunc(Number(value) || 0))
  if (!level) return '未招募'
  if (isSp) return level + ' 星'
  if (level === 31) return '觉醒'
  if (level >= 25 && level <= 30) return '5 星'
  if (level <= 24) return Math.floor((level - 1) / 6) + 1 + ' 星 · ' + ((level - 1) % 6) + ' 节点'
  return String(level)
}

export function operatorShareLevelComplete(value) {
  const level = Math.max(0, Math.trunc(Number(value) || 0))
  return level >= OPERATOR_LEVEL_MAX
}

export function operatorShareEliteComplete(levelValue, eliteValue) {
  const level = Math.min(OPERATOR_LEVEL_MAX, Math.max(0, Math.trunc(Number(levelValue) || 0)))
  const elite = Math.max(0, Math.trunc(Number(eliteValue) || 0))
  const maxElite = getMaxEliteForLevel(level)
  return maxElite > 0 && elite >= maxElite
}

export function operatorShareStarCompleteLabel(value, isSp) {
  const level = Math.max(0, Math.trunc(Number(value) || 0))
  return !isSp && level === 31 ? '已觉醒' : ''
}

// 旧分享可带来源，现行分享只返回最终值，不能从数值反推来源。
export function operatorShareCombatSource(entry, key) {
  const panel = entry?.growth?.display_panel
  if (!Number.isSafeInteger(panel?.[key]) || panel[key] < 0) return '暂无可用面板数据'
  switch (panel[key + '_source']) {
    case 'manual': return '手动校正'
    case 'observed': return '观测记录'
    case 'calculated': return entry.growth.panel?.assumed_fields?.length ? '自动计算 · 按未突破估算' : '自动计算'
    default: return undefined
  }
}

// 缺失最终值时不能读取旧候选值、推算面板或推断来源。
export function operatorShareCombatValue(entry, key) {
  if (key !== 'attack' && key !== 'hp') return '未知'
  const value = entry?.growth?.display_panel?.[key]
  return Number.isSafeInteger(value) && value >= 0 ? value.toLocaleString('zh-CN') : '未知'
}

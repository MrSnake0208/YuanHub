import {
  OPERATOR_LEVEL_MAX,
  OPERATOR_ELITE_MAX,
  getMaxEliteForLevel,
} from '@/utils/operatorGrowthRules.js'
import {
  OPERATOR_RARITY_LABELS,
  OPERATOR_RARITY_OPTIONS,
  matchesOperatorSearch,
  matchesProfSubFilter,
  subProfList,
} from '@/utils/operatorFilters.js'
import { matchesOperatorQuality } from '@/utils/operatorForms.js'
import { operatorHuaji } from '@/utils/operatorHuaji.js'

export const STAR_LEVEL_AWAKEN = 31

export const STAR_CHOICES = [
  { value: 1, label: '1星', short: '1★' },
  { value: 2, label: '2星', short: '2★' },
  { value: 3, label: '3星', short: '3★' },
  { value: 4, label: '4星', short: '4★' },
  { value: 5, label: '5星', short: '5★' },
  { value: 6, label: '觉醒', short: '觉醒' },
]

export const GROWTH_PRESETS = [
  { label: '100级 / 修为17', short: '100/17', level: 100, elite: 17 },
  { label: '90级 / 修为15', short: '90/15', level: 90, elite: 15 },
  { label: '80级 / 修为13', short: '80/13', level: 80, elite: 13 },
  { label: '1级 / 修为1', short: '1/1', level: 1, elite: 1 },
]

export function isSpOperator(op) {
  return Boolean(op && (op.spOf || op.sp_of || /sp$/i.test(String(op.id || ''))))
}

export function maxStarForOperator(op) {
  if (!op) return 6
  if (isSpOperator(op)) return 5
  if (Number(op.rarity) === 3) return 4
  return 6
}

export function starLimitReason(op, targetStar) {
  if (!op || targetStar <= 0) return ''
  if (isSpOperator(op) && targetStar === 6) return 'SP 密探最高 5 星，无觉醒'
  if (!isSpOperator(op) && Number(op.rarity) === 3 && targetStar >= 5) return '隐密（蓝卡）最高 4 星'
  return ''
}

export function clampGrowth(level, elite) {
  const safeLevel = Math.max(0, Math.min(OPERATOR_LEVEL_MAX, Math.trunc(Number(level) || 0)))
  const maxElite = getMaxEliteForLevel(safeLevel)
  const safeElite = Math.max(0, Math.min(OPERATOR_ELITE_MAX, maxElite, Math.trunc(Number(elite) || 0)))
  return { level: safeLevel, elite: safeElite, maxElite }
}

/**
 * 将后端 current entry 结合目录项归一化为页面记录状态。
 * 已有/未建档严格依据 huaji.owned（缺失 huaji 时由 operatorHuaji 兜底转换）。
 */
export function normalizeSavedRecord(entry, op) {
  if (!entry) return null
  const huaji = operatorHuaji({ ...op, ...entry })
  const owned = Boolean(huaji.owned)
  const isSp = isSpOperator(op)
  let star = 0
  let node = 0
  let stageUnknown = false

  if (owned) {
    if (!isSp && huaji.stage === 25 && huaji.awakened === true) {
      star = 6
      node = 0
    } else if (huaji.stage != null && huaji.stage >= 1 && huaji.stage <= 25) {
      star = Math.floor((huaji.stage - 1) / 6) + 1
      node = isSp ? 0 : (huaji.stage - 1) % 6
      if (isSp && star > 5) star = 5
      if (!isSp && Number(op?.rarity) === 3 && star > 4) star = 4
    } else {
      stageUnknown = true
    }
  }

  return {
    owned,
    star,
    node,
    stageUnknown,
    awakened: Boolean(huaji.awakened),
    level: Math.max(0, Math.min(OPERATOR_LEVEL_MAX, Math.trunc(Number(entry.level) || 0))),
    elite: Math.max(0, Math.min(OPERATOR_ELITE_MAX, Math.trunc(Number(entry.elite) || 0))),
    discs: Array.isArray(entry.discs) ? entry.discs : [],
    starStones: Array.isArray(entry.starStones) ? entry.starStones : [],
    revision: entry.revision ?? 0,
    huaji,
  }
}

/**
 * 将页面的星阶+节点编码为 v2 import 协议的 starLevel。
 * 隐密最高 4 星(19)；SP 编码为 1..5；普通 5 星为 25，觉醒为 31。
 */
export function encodeStarLevel(op, star, node = 0) {
  const s = Math.trunc(Number(star) || 0)
  if (s <= 0) return 0
  if (isSpOperator(op)) {
    return Math.max(1, Math.min(5, s))
  }
  if (Number(op?.rarity) === 3) {
    const safeStar = Math.max(1, Math.min(4, s))
    const safeNode = Math.max(0, Math.min(5, Math.trunc(Number(node) || 0)))
    return 6 * (safeStar - 1) + safeNode + 1
  }
  if (s >= 6) return STAR_LEVEL_AWAKEN
  if (s === 5) return 25
  const safeStar = Math.max(1, Math.min(4, s))
  const safeNode = Math.max(0, Math.min(5, Math.trunc(Number(node) || 0)))
  return 6 * (safeStar - 1) + safeNode + 1
}

export function starLabel(star, node = 0, op = null, stageUnknown = false) {
  if (stageUnknown) return '化极待确认'
  const s = Number(star) || 0
  if (s <= 0) return '未拥有'
  if (s === 6) return '觉醒'
  if (s === 5 || isSpOperator(op)) return `${s}星`
  return node > 0 ? `${s}星·${node}节` : `${s}星`
}

export function isRecordOwned(rec) {
  return Boolean(rec && rec.owned && (rec.star > 0 || rec.stageUnknown))
}

export function formatRecordSummary(rec, op) {
  if (!isRecordOwned(rec)) return '未建档'
  return `${starLabel(rec.star, rec.node, op, rec.stageUnknown)} · Lv${rec.level} / 修${rec.elite}`
}

export function recordsEqual(a, b) {
  const ownedA = isRecordOwned(a)
  const ownedB = isRecordOwned(b)
  if (!ownedA && !ownedB) return true
  if (ownedA !== ownedB) return false
  if (Boolean(a.stageUnknown) !== Boolean(b.stageUnknown)) return false
  return (
    Number(a.star) === Number(b.star) &&
    Number(a.level) === Number(b.level) &&
    Number(a.elite) === Number(b.elite)
  )
}

export function matchesFilters(op, { search, rarity, prof, subProf }) {
  if (!matchesOperatorQuality(op, rarity)) return false
  if (!matchesProfSubFilter(op, prof, subProf)) return false
  if (search) {
    // 同时兼容 alias 字段与共享拼音/ID搜索
    const matchedAlias = op.alias && String(op.alias).toLowerCase().includes(String(search).trim().toLowerCase())
    if (!matchedAlias && !matchesOperatorSearch(op, search)) return false
  }
  return true
}

export function rarityBadgeClass(op) {
  if (isSpOperator(op)) return 'rarity-movie'
  return `rarity-r${op.rarity}`
}

export function rarityText(op) {
  if (isSpOperator(op)) return '电影'
  return OPERATOR_RARITY_LABELS[op.rarity] || `${op.rarity}星`
}

export function formatSubProfText(op) {
  const list = subProfList(op)
  return list.length ? list.join('·') : ''
}

export function monogram(op) {
  return Array.from(String(op?.name || op?.id || '?'))[0] || '?'
}

export {
  OPERATOR_LEVEL_MAX,
  OPERATOR_ELITE_MAX,
  OPERATOR_RARITY_OPTIONS,
  OPERATOR_RARITY_LABELS,
  getMaxEliteForLevel,
}

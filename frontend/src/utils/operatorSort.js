import { HEART_PAPER_ORDER } from '../data/inventory/heartPaperOrder.js'
import { subProfList, tokens } from './operatorFilters.js'
import { operatorHuaji } from './operatorHuaji.js'

const sortFields = {
  rarity: ['rarity', 'level', 'star', 'elite'],
  level: ['level', 'rarity', 'star', 'elite'],
  elite: ['elite', 'level', 'rarity', 'star'],
  star: ['star', 'level', 'rarity', 'elite'],
}
const profOrder = ['地', '水', '火', '风', '阳', '阴', '混沌']
const subProfOrder = ['破军', '龙盾', '岐黄', '神纪', '诡道']

function rank(order, value) {
  const index = order.indexOf(value)
  return index < 0 ? order.length : index
}

function numericSortValue(entry, mode) {
  const raw = mode === 'star' ? operatorHuaji(entry).stage : entry[mode]
  if (typeof raw !== 'number' && typeof raw !== 'string') return null
  if (typeof raw === 'string' && !raw.trim()) return null
  const value = Number(raw)
  return Number.isFinite(value) ? value : null
}

// 仅比较四种显式排序；默认模式仍由页面的 compareCurrentEntries 处理。
export function compareOperatorEntries(a, b, mode, direction = 'desc') {
  if (typeof mode !== 'string' || !Object.hasOwn(sortFields, mode)) throw new RangeError('不支持的密探排序字段')
  if (!['asc', 'desc'].includes(direction)) throw new RangeError('不支持的密探排序方向')

  for (const field of sortFields[mode]) {
    const aValue = numericSortValue(a, field)
    const bValue = numericSortValue(b, field)
    if (aValue === bValue) continue
    if (aValue == null) return 1
    if (bValue == null) return -1
    return field === mode && direction === 'asc' ? aValue - bValue : bValue - aValue
  }
  return rank(profOrder, tokens(a.prof)[0]) - rank(profOrder, tokens(b.prof)[0]) ||
    rank(subProfOrder, subProfList(a)[0]) - rank(subProfOrder, subProfList(b)[0]) ||
    (HEART_PAPER_ORDER.get(a.id) ?? HEART_PAPER_ORDER.size) - (HEART_PAPER_ORDER.get(b.id) ?? HEART_PAPER_ORDER.size) ||
    (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
}

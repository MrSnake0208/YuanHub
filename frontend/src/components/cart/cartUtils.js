import { reactive } from 'vue'
import { formatMoney as formatLedgerMoney } from '../../utils/ledgerPricing.js'

export const savedDrafts = reactive(new WeakMap())

export const CATEGORY_ORDER = ['超值', '卡池', '贤士', '恋念', '其他', '自定义']

/**
 * 与 frontend/src/data/inventory/catalog.js (ITEM_CATALOG) 名称对齐，
 * 仅映射 frontend/public/inventory-icons/items/<id>.webp 实际存在的图标。
 * 未匹配到的奖励仅显示文字，不出现裂图。
 */
export const ITEM_ICON_MAP = {
  符传: 'fuchuan',
  天机符传: 'tianjifuchuan',
  白金币: 'baijinbi',
  善恶簿: 'shanebu',
  功过格: 'gongguoge',
  骨算筹: 'gusuanchou',
  金算筹: 'jinsuanchou',
  兵书残卷: 'bingshucanjuan',
  兵书全卷: 'bingshuquanjuan',
  六韬兵书: 'liutaobingshu',
  蒹葭: 'jianjia',
  解谪瓶: 'jiezheping',
  解殃瓶: 'jieyangping',
  解注瓶: 'jiezhuping',
  醉骨草: 'zuigucao',
  紫云英: 'ziyunying',
  鸢羽: 'yuanyu',
}

export function getItemIconUrl(name) {
  const id = ITEM_ICON_MAP[name]
  if (!id) return null
  const base = (import.meta.env && import.meta.env.BASE_URL) || '/'
  return `${base}inventory-icons/items/${id}.webp`
}

export function formatRewardCount(count) {
  const n = Number(count)
  if (!Number.isFinite(n)) return String(count ?? '')
  if (n >= 10000) {
    const w = n / 10000
    return (Number.isInteger(w) ? String(w) : w.toFixed(1)) + '万'
  }
  return String(n)
}

export function formatMoney(amount, currency, digits) {
  return amount == null || !Number.isFinite(amount) ? '待填汇率' : formatLedgerMoney(amount, currency, digits)
}

export function formatCompactNumber(n) {
  if (n == null || !Number.isFinite(n)) return '0'
  return Math.round(n).toLocaleString('zh-CN')
}

export function formatDraws(draws) {
  return String(draws || 0)
}

/**
 * 解析恋念礼包名称，归组为 19 期：
 * 例如「孙策·金窗绣户恋念礼包 1」/「傅融·神游览念礼包 2」
 */
export function parseLiannianMeta(pkg) {
  const match = String(pkg.name || '').match(/^(.+?)[·・](.+?)((?:恋念|览念)礼包\s*(\d+))$/)
  if (!match) return null
  const [, character, theme, suffix, tier] = match
  const extraTopic = pkg.extra ? String(pkg.extra).replace(/^\d+\s*/, '') : ''
  const cleanChar = character.trim()
  const cleanTheme = theme.trim()
  const cleanSuffix = suffix.trim()
  return {
    character: cleanChar,
    theme: cleanTheme,
    tier: Number(tier),
    seriesKey: `${cleanChar}·${cleanTheme}`,
    seriesTitle: `${cleanChar} · ${cleanTheme}`,
    shortLabel: cleanSuffix,
    flatLabel: `${cleanChar}·${cleanTheme} · ${cleanSuffix}`,
    extraTopic,
  }
}

/**
 * 按期聚合恋念礼包
 */
export function groupLiannianSeries(packages, cart) {
  const map = new Map()
  for (const pkg of packages) {
    const meta = parseLiannianMeta(pkg)
    const key = meta ? meta.seriesKey : `other-${pkg.id}`
    if (!map.has(key)) {
      map.set(key, {
        key,
        character: meta?.character || '其他',
        theme: meta?.theme || pkg.name,
        title: meta?.seriesTitle || pkg.name,
        extraTopic: meta?.extraTopic || '',
        items: [],
      })
    }
    map.get(key).items.push(pkg)
  }

  return Array.from(map.values()).map((series) => {
    series.items.sort((a, b) => a.id - b.id)
    let selectedQty = 0
    let subtotal = 0
    let hasValidSubtotal = true
    let minPrice = Infinity
    for (const item of series.items) {
      const qty = cart[item.id] || 0
      if (item.calculatedPrice != null && item.calculatedPrice < minPrice) {
        minPrice = item.calculatedPrice
      }
      if (qty > 0) {
        selectedQty += qty
        if (item.calculatedPrice == null) hasValidSubtotal = false
        else subtotal += item.calculatedPrice * qty
      }
    }
    return {
      ...series,
      selectedQty,
      subtotal: hasValidSubtotal ? subtotal : null,
      minPrice: Number.isFinite(minPrice) ? minPrice : null,
    }
  })
}

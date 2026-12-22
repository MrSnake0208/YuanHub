export const num = n => (typeof n === 'number' && Number.isFinite(n) ? n.toLocaleString('en-US') : '0')

const monthOf = date => (date ? Number(date.slice(5, 7)) : 1)

export const dot = (date, withYear = false) => {
  if (!date) return ''
  const [y, m, d] = date.split('-').map(Number)
  return (withYear ? y + '.' : '') + m + '.' + d
}

export const md = date => {
  if (!date) return ''
  const [, m, d] = date.split('-').map(Number)
  return `${m} 月 ${d} 日`
}

export const poolSpan = pool => {
  if (!pool) return ''
  if (pool.type === 'permanent') return '常驻'
  if (!pool.start) return ''
  return dot(pool.start) + (pool.end ? '–' + dot(pool.end) : ' 起')
}

export const pct = (part, total) => (total ? Math.round((part / total) * 100) : 0)

export function buildReviewModel(data) {
  if (!data) return null
  const { year, cutoff, records: rec, baijinbi: coin, balance, pulls, recruitment, roster, xinzhi, operators } = data

  const hasContent = Boolean(rec || pulls || coin || roster || recruitment || xinzhi || operators)

  const spanStart = rec?.firstDate || data.journey?.startDate || `${year}-01-01`
  const clampedStart = spanStart < `${year}-01-01` ? `${year}-01-01` : spanStart
  const spanDays = Math.max(1, Math.round((Date.parse(cutoff) - Date.parse(clampedStart)) / 86400000) + 1)
  const startMonth = monthOf(clampedStart)
  const endMonth = monthOf(cutoff)
  const spanLabel = `${dot(clampedStart)} – ${dot(cutoff)}`

  // 记录志月度切片
  const recMonths = rec
    ? rec.months.slice(startMonth - 1, endMonth).map((n, i) => ({ m: startMonth + i, n }))
    : []
  const recBusiest = recMonths.reduce((best, row) => (!best || row.n > best.n ? row : best), null)
  const recPeak = Math.max(1, recBusiest?.n || 1)

  // 白金币月度切片（补录的奖励可能早于今年首次接收记录）
  const firstCoinIdx = coin ? coin.monthsIn.findIndex((n, i) => n > 0 || (coin.monthsOut[i] || 0) > 0) : -1
  const coinStart = firstCoinIdx < 0 ? startMonth : Math.min(startMonth, firstCoinIdx + 1)
  const coinMonths = coin
    ? coin.monthsIn.slice(coinStart - 1, endMonth).map((n, i) => ({
        m: coinStart + i,
        in: n || 0,
        out: coin.monthsOut[coinStart + i - 1] || 0,
      }))
    : []
  const coinPeak = Math.max(1, ...coinMonths.flatMap(row => [row.in, row.out]))
  const coinMaxPair = coin ? Math.max(1, coin.collected || 0, coin.spent || 0) : 1

  // 卡池与出金关联
  const goldEvents = recruitment?.events || []
  const uniqueGolds = recruitment?.golds || []
  const hasRepeatGolds = uniqueGolds.some(g => g.count > 1)
  const byPool = new Map()
  for (const ev of goldEvents) {
    if (!byPool.has(ev.pool)) byPool.set(ev.pool, [])
    byPool.get(ev.pool).push(ev)
  }
  const pools = (pulls?.pools || []).map(p => ({
    ...p,
    goldOps: byPool.get(p.id) || [],
  }))
  const poolPeak = Math.max(1, ...pools.map(p => p.pulls || 0))
  const perGold = pulls?.golds && pulls.total && !pulls.incomplete
    ? Math.round(pulls.total / pulls.golds)
    : null

  const rosterSummary = roster
    ? [
        `在册 ${roster.owned} 位`,
        roster.awakened ? `觉醒 ${roster.awakened} 位` : '',
        roster.fivePlus ? `五星以上 ${roster.fivePlus} 位` : '',
      ]
        .filter(Boolean)
        .join(' · ')
    : ''

  return {
    year,
    game: data.game || '代号鸢',
    cutoffLabel: `截至 ${dot(cutoff)}`,
    missing: data.missing || [],
    hasContent,
    spanDays,
    spanLabel,
    rec,
    recMonths,
    recBusiest,
    recPeak,
    coin,
    coinMonths,
    coinPeak,
    coinMaxPair,
    balance,
    pulls,
    pools,
    poolPeak,
    perGold,
    recruitment,
    goldEvents,
    uniqueGolds,
    hasRepeatGolds,
    roster,
    rosterSummary,
    operators,
    xinzhi,
  }
}

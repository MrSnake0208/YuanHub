export const num = n => n.toLocaleString('en-US')
export const month = date => Number(date.slice(5, 7))
export const dot = (date, withYear = false) => {
  if (!date) return ''
  const [y, m, d] = date.split('-').map(Number)
  return (withYear ? y + '.' : '') + m + '.' + d
}
export const md = date => month(date) + ' 月 ' + Number(date.slice(8)) + ' 日'
export const poolSpan = pool => {
  if (pool.type === 'permanent') return '常驻'
  if (!pool.start) return ''
  return dot(pool.start) + (pool.end ? '–' + dot(pool.end) : ' 起')
}
export const share = (n, total) => Math.round(n / total * 100)
export const barSize = (n, peak, min) => (n ? Math.max(min, Math.round(n / peak * 100)) : 0) + '%'

// 只选海报需要的字段，账号名称、用户标识、逐笔库存流水不进图。
export function posterSnapshot(data) {
  const { year, cutoff, records: rec, baijinbi: coin, balance, pulls, recruitment, roster } = data
  const golds = recruitment?.events || []
  const byPool = new Map()
  for (const event of golds) {
    if (!byPool.has(event.pool)) byPool.set(event.pool, [])
    byPool.get(event.pool).push(event)
  }
  const pools = (pulls?.pools || []).map(pool => ({ ...pool, goldOps: byPool.get(pool.id) || [] }))
  const art = recruitment?.topGold || recruitment?.firstGold || golds[0]
  const artNote = recruitment?.topGold ? `抽到 ${art.count} 次`
    : art?.date ? `${dot(art.date)} · 记下的第一位出金` : ''

  const spanStart = rec?.firstDate || `${year}-01-01`
  const spanDays = Math.round((Date.parse(cutoff) - Date.parse(spanStart)) / 86400000) + 1
  const startMonth = month(spanStart)
  const endMonth = month(cutoff)
  const recMonths = rec ? rec.months.slice(startMonth - 1, endMonth).map((n, i) => ({ m: startMonth + i, n })) : []
  const busiest = recMonths.reduce((best, row) => !best || row.n > best.n ? row : best, null)
  // 补录的奖励可能早于今年第一次接收记录，不能从收支图中裁掉。
  const firstCoin = coin?.monthsIn.findIndex((n, i) => n || coin.monthsOut[i]) ?? -1
  const coinStart = firstCoin < 0 ? startMonth : Math.min(startMonth, firstCoin + 1)
  const coinMonths = coin ? coin.monthsIn.slice(coinStart - 1, endMonth).map((n, i) => ({
    m: coinStart + i, in: n, out: coin.monthsOut[coinStart + i - 1],
  })) : []
  const rosterLine = roster ? [
    `在册 ${roster.owned} 位`,
    roster.awakened && `觉醒 ${roster.awakened} 位`,
    roster.fivePlus && `五星以上 ${roster.fivePlus} 位`,
  ].filter(Boolean).join(' · ') : ''
  return {
    spanStart, spanDays, startMonth, rec, recMonths, recBusiestMonth: busiest?.m, recPeak: busiest?.n || 1,
    coin, coinStart, coinMonths, balance, coinPeak: Math.max(1, ...coinMonths.flatMap(row => [row.in, row.out])),
    pulls, pools, golds, art, artNote, roster, rosterLine,
    perGold: pulls?.golds && pulls.total && !pulls.incomplete ? Math.round(pulls.total / pulls.golds) : null,
    poolPeak: Math.max(1, ...pools.map(pool => pool.pulls)),
  }
}

// html2canvas 1.x 不认识浏览器为 color-mix(in srgb, …) 生成的 color(srgb …)。
// 只转换离屏海报的计算样式，保持站内 token 的颜色和透明度。
export function preparePosterColors(root) {
  const properties = ['color', 'backgroundColor', 'borderTopColor', 'borderRightColor', 'borderBottomColor', 'borderLeftColor', 'boxShadow']
  const changes = []
  for (const node of root.querySelectorAll('*')) {
    const style = getComputedStyle(node)
    for (const key of properties) {
      if (!style[key].includes('color(srgb ')) continue
      const value = style[key].replace(/color\(srgb ([\d.]+) ([\d.]+) ([\d.]+)(?: \/ ([\d.]+))?\)/g, (_, r, g, b, a) => {
        const rgb = [r, g, b].map(n => Math.round(n * 255))
        return `rgba(${rgb.join(',')},${a ?? 1})`
      })
      changes.push({ node, key, value })
    }
  }
  for (const { node, key, value } of changes) node.style[key] = value
}

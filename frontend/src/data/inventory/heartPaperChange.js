import { localDayKey } from './acquiredStats.js'
import { compareStockPoints, resourceDayNumber, resourceRangeDates } from './resourceBalance.js'
import { getOperator } from '../../store/operatorCatalog.js'

export function crossesMissingDays(day, previousDay) {
  return !!previousDay && resourceDayNumber(day) - resourceDayNumber(previousDay) > 1
}

function isSuspiciousPoint(point, next) {
  if (point.originalCount != null || point.delta === null || !next) return false
  const out = Math.abs(point.delta), back = Math.abs(next.delta)
  return out >= 10 && Math.sign(point.delta) !== Math.sign(next.delta) && back * 100 >= out * 80 && back * 100 <= out * 125
}

export function buildHeartPaperHistory(records, from, to) {
  const snapshots = records
    .filter(record => record.record_type === 'stock_snapshot' && record.entity_type === 'agent')
    .map(record => ({ record, day: localDayKey(record.effective_at) }))
    .filter(({ day }) => day && day <= to)
    .sort((a, b) => Date.parse(a.record.effective_at) - Date.parse(b.record.effective_at)
      || Date.parse(a.record.received_at) - Date.parse(b.record.received_at)
      || a.record.record_id.localeCompare(b.record.record_id))

  const histories = new Map()
  const scanned = new Map()
  const seen = new Set()
  const observed = new Set()
  let latestDay = ''
  let hasPriorScan = false
  let priorDay = ''
  for (const { record, day } of snapshots) {
    if (seen.has(record.record_id)) continue
    seen.add(record.record_id)
    const channel = record.acquisition_channel
    if (record.snapshot_scope !== 'listed' || channel !== '手动调整') observed.clear()
    const source = channel === '手动调整' ? '手动盘点' : channel
    if (day < from) {
      hasPriorScan = true
      priorDay = day
    } else {
      latestDay = day
      if (!scanned.has(day)) scanned.set(day, new Set())
      if (source) scanned.get(day).add(source)
    }
    for (const entry of record.entries) {
      observed.add(entry.id)
      let history = histories.get(entry.id)
      if (!history) {
        const agent = getOperator(entry.id)
        history = { id: entry.id, name: agent?.name || entry.name || entry.id, rarity: agent?.rarity, points: [] }
        histories.set(entry.id, history)
      }
      const point = { id: record.record_id, day, stock: entry.count, originalCount: entry.original_count ?? null, source }
      // Keep just the last explicit count preceding the interval for each agent.
      if (day < from) history.points[0] = point
      else if (history.points.at(-1)?.day === day) history.points[history.points.length - 1] = point
      else history.points.push(point)
    }
  }

  const agents = Array.from(histories.values(), ({ points, ...agent }) => {
    const series = compareStockPoints(points)
    series.forEach((point, i) => { point.suspect = isSuspiciousPoint(point, series[i + 1]) })
    const steps = series.slice(1)
    const first = series[0]
    const last = series.at(-1)
    return {
      ...agent,
      series,
      steps,
      suspect: series.some(point => point.suspect),
      saved: steps.reduce((sum, step) => sum + Math.max(0, step.delta), 0),
      used: steps.reduce((sum, step) => sum + Math.max(0, -step.delta), 0),
      comparable: steps.length > 0,
      startStock: first.stock,
      endStock: last.stock,
      lastDay: last.day,
      holding: observed.has(agent.id) ? last.stock : null
    }
  })
  return { agents, scanned, hasPriorScan, priorDay, latestDay }
}

export function summarizeHeartPaperDays(agents, scanned, hasPriorScan, from, to) {
  const comparisons = new Map()
  for (const agent of agents) {
    for (const step of agent.steps) {
      if (!comparisons.has(step.day)) comparisons.set(step.day, { gains: [], uses: [], previousDays: new Set() })
      const { gains, uses, previousDays } = comparisons.get(step.day)
      previousDays.add(step.previousDay)
      if (!step.delta) continue
      const used = step.delta < 0
      const changes = used ? uses : gains
      changes.push({
        id: agent.id, name: agent.name, rarity: agent.rarity, used, amount: Math.abs(step.delta),
        gapFrom: crossesMissingDays(step.day, step.previousDay) ? step.previousDay : ''
      })
    }
  }

  let seenScan = hasPriorScan
  return resourceRangeDates(from, to).map(day => {
    const label = day.endsWith('-01') || day === from ? formatHeartPaperDay(day) : String(Number(day.slice(8)))
    if (!scanned.has(day)) {
      const stateText = seenScan ? '未更新' : '—'
      return { day, label, kind: 'stale', stateText, aria: formatHeartPaperDay(day) + '，当天未更新' }
    }
    seenScan = true
    const source = [...scanned.get(day)].join('、')
    const comparison = comparisons.get(day)
    if (!comparison) return { day, label, kind: 'base', stateText: '基准', source, aria: formatHeartPaperDay(day) + '，本期基准' }
    const gains = comparison.gains.sort((a, b) => b.amount - a.amount)
    const uses = comparison.uses.sort((a, b) => b.amount - a.amount)
    const saved = gains.reduce((sum, change) => sum + change.amount, 0)
    const used = uses.reduce((sum, change) => sum + change.amount, 0)
    const previousDays = [...comparison.previousDays].sort()
    const gapFrom = previousDays.find(previous => crossesMissingDays(day, previous))
    const aria = [formatHeartPaperDay(day), saved && '攒下 ' + saved, used && '用于养成 ' + used,
      !saved && !used && '无变化', gapFrom && '较 ' + formatHeartPaperDay(gapFrom)].filter(Boolean).join('，')
    return {
      day, label, kind: saved || used ? 'change' : 'zero', stateText: '0', previousDays, gapFrom,
      gains, uses, saved, used, source, aria, stickers: topStickers(uses, gains)
    }
  })
}

export function heartPaperDays(history, scopedRows, from, to, afterScan = {}) {
  const ids = new Set(scopedRows.map(row => row.id))
  const agents = history.agents.filter(agent => ids.has(agent.id))
  const days = summarizeHeartPaperDays(agents, history.scanned, history.hasPriorScan, from, to)
  let lastDay = history.latestDay
  const cursors = scopedRows.map(({ id, agent, series, holding }) => {
    const change = afterScan[id]
    let extra = 0
    for (const [day, count] of Object.entries(change?.gains || {})) {
      if (day < from) extra += count
      else if (day <= to && day > lastDay) lastDay = day
    }
    return { id, name: agent.name, series, holding, change, extra, index: -1 }
  })
  let previous = history.priorDay
  return days.map(row => {
    const { day } = row
    const gains = new Map(row.gains?.map(item => [item.id, item]))
    const uses = row.uses || []
    const added = []
    const stocks = new Map()
    let total = null
    let gain = row.saved || 0
    for (const cursor of cursors) {
      const { id, name, series, change } = cursor
      while (cursor.index + 1 < series.length && series[cursor.index + 1].day <= day) cursor.index++
      const point = series[cursor.index]
      if (previous && series[0]?.day === day && point.stock > 0) added.push({ id, name, amount: point.stock })
      const count = change?.gains?.[day]
      if (count) {
        cursor.extra += count
        gain += count
        gains.set(id, { id, name, amount: (gains.get(id)?.amount || 0) + count, logged: count })
      }
      // 消耗没有逐日明细，最后一个有效点沿用指标已核对的持有数。
      const stock = day >= lastDay ? cursor.holding
        : point || cursor.extra ? (point?.stock ?? 0) + cursor.extra : null
      if (stock != null) total = (total ?? 0) + stock
      if (count || point?.day === day) stocks.set(id, stock)
    }
    const sorted = byAmount(gains)
    const usedIds = new Set(uses.map(item => item.id))
    const result = {
      day, previous, stocks, added, gains: sorted, uses, saved: gain, used: row.used || 0, total,
      kind: gain || uses.length ? 'change' : row.kind,
      loggedOnly: row.kind === 'stale' && gain > 0, gapFrom: row.gapFrom,
      top: [...uses, ...sorted.filter(item => !usedIds.has(item.id))]
    }
    if (history.scanned.has(day)) previous = day
    return result
  })
}

export function summarizeHeartPaperWeeks(days) {
  const weeks = []
  for (const row of days) {
    const dayNumber = resourceDayNumber(row.day)
    const key = dayNumber - ((dayNumber + 3) % 7 + 7) % 7 // Monday
    let week = weeks.at(-1)
    if (!week || week.key !== key) {
      week = { key, start: row.day, days: 0, scanned: 0, added: [], comparable: false, saved: 0, used: 0, gains: new Map(), uses: new Map() }
      weeks.push(week)
    }
    week.end = row.day
    week.days++
    if (row.kind !== 'stale') {
      week.scanned++
      week.total = row.total
      week.added.push(...(row.added || []))
    }
    if (!row.gains || row.kind === 'stale' || row.kind === 'base') continue
    week.comparable = true
    week.saved += row.saved
    week.used += row.used
    for (const change of row.gains) addWeeklyChange(week.gains, change)
    for (const change of row.uses) addWeeklyChange(week.uses, change)
  }
  return weeks.map(week => ({
    ...week,
    partial: week.days < 7,
    stickers: topStickers(byAmount(week.uses), byAmount(week.gains))
  })).reverse()
}

function addWeeklyChange(changes, change) {
  const amount = (changes.get(change.id)?.amount || 0) + change.amount
  changes.set(change.id, { ...change, amount })
}

function byAmount(changes) {
  return [...changes.values()].sort((a, b) => b.amount - a.amount)
}

function topStickers(uses, gains) {
  const usedIds = new Set(uses.map(change => change.id))
  return [...uses, ...gains.filter(change => !usedIds.has(change.id))].slice(0, 3)
}

export function formatHeartPaperDay(day) {
  return day ? Number(day.slice(5, 7)) + '/' + Number(day.slice(8)) : ''
}

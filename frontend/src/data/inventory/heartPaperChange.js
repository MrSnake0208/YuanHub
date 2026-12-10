import { localDayKey } from './acquiredStats.js'
import { AGENT_CATALOG } from './catalog.js'
import { compareStockPoints, resourceDayNumber, resourceRangeDates } from './resourceBalance.js'

const catalogById = new Map(AGENT_CATALOG.map(agent => [agent.id, agent]))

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
  let latestRecord
  let hasPriorScan = false
  let priorDay = ''
  for (const { record, day } of snapshots) {
    if (seen.has(record.record_id)) continue
    seen.add(record.record_id)
    const channel = record.acquisition_channel
    const source = channel === '手动调整' ? '手动盘点' : channel
    latestRecord = { id: record.record_id, day }
    if (day < from) {
      hasPriorScan = true
      priorDay = day
    } else {
      if (!scanned.has(day)) scanned.set(day, new Set())
      if (source) scanned.get(day).add(source)
    }
    for (const entry of record.entries) {
      let history = histories.get(entry.id)
      if (!history) {
        const agent = catalogById.get(entry.id)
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
    const observedInLatest = last.id === latestRecord.id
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
      holding: observedInLatest ? last.stock : null
    }
  })
  return { agents, scanned, hasPriorScan, priorDay, latestDay: scanned.size ? latestRecord.day : '' }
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

export function summarizeHeartPaperWeeks(days) {
  const weeks = []
  for (const row of days) {
    const dayNumber = resourceDayNumber(row.day)
    const key = dayNumber - ((dayNumber + 3) % 7 + 7) % 7 // Monday
    let week = weeks.at(-1)
    if (!week || week.key !== key) {
      week = { key, start: row.day, days: 0, scanned: 0, comparable: false, saved: 0, used: 0, gains: new Map(), uses: new Map() }
      weeks.push(week)
    }
    week.end = row.day
    week.days++
    if (row.kind !== 'stale') week.scanned++
    if (!row.gains) continue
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

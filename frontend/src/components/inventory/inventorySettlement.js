import { localDayKey } from '../../data/inventory/acquiredStats.js'
import { MANUAL_ITEM_IDS } from '../../data/inventory/manualItems.js'
import { DRAW_RESOURCES, resourceCalendarValue, resourceRangeDates } from '../../data/inventory/resourceBalance.js'
import { dayInfo, formatCnDate } from './inventoryDates.js'

export const fmt = n => n == null ? '—' : Number(n).toLocaleString('zh-CN')
export const signed = n => n == null ? '—' : (n > 0 ? '+' : n < 0 ? '−' : '') + fmt(Math.abs(n))

export function parseSnapshot(record) {
  const items = record.snapshot.lines.map(([id, name, curr, prev]) => {
    const delta = prev == null ? null : curr - prev
    return { id, name, curr, prev, delta, changed: delta != null && delta !== 0 }
  })
  return {
    items,
    changedItems: items.filter(item => item.changed).sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta)),
    addedCount: items.filter(item => item.delta > 0).length,
    reducedCount: items.filter(item => item.delta < 0).length,
    unchangedCount: items.filter(item => item.delta === 0).length,
    unknownCount: items.filter(item => item.delta == null).length
  }
}

export function addSnapshotFlow(net, record) {
  if (record.transaction_id?.startsWith('upgrade_') && record.paired_record_id) return
  const direction = record.record_type === 'consumption_delta' ? -1 : 1
  for (const entry of record.entries) {
    net.set(entry.id, (net.get(entry.id) ?? 0) + direction * entry.count)
  }
}

export function kindLabelColor(kind) {
  return {
    gain: 'is-gain', daily: 'is-gain', mail: 'is-gain', spend: 'is-spend', exchange: 'is-exchange',
    restore: 'is-restore', count: 'is-snapshot', import: 'is-snapshot'
  }[kind]
}

export function orderStockRecords(records) {
  return records.map(record => ({ record, day: localDayKey(record.effective_at) }))
    .sort((a, b) => Date.parse(a.record.effective_at) - Date.parse(b.record.effective_at)
      || Number(a.record.record_type === 'stock_snapshot') - Number(b.record.record_type === 'stock_snapshot')
      || Number(a.record.resource_revision || 0) - Number(b.record.resource_revision || 0)
      || String(a.record.received_at || '').localeCompare(String(b.record.received_at || ''))
      || a.record.record_id.localeCompare(b.record.record_id))
}

export function stockPeriod(ordered, id, from = '', to = '') {
  let stock = null
  let start = null
  let firstCount = ''
  let lastCount = ''
  const points = new Map()
  const flows = []
  for (const { record, day } of ordered) {
    if (to && day > to) break
    const entry = record.entries.find(entry => entry.id === id)
    if (record.record_type === 'stock_snapshot') {
      const full = record.snapshot_scope === 'full' && !(record.entity_type === 'item' && MANUAL_ITEM_IDS.has(id))
      if (!entry && !full) continue
      stock = entry?.count ?? 0
      lastCount = day
      if (day >= from && start == null) {
        // A first observation establishes the balance; it is not a gain from zero.
        start = stock
        firstCount = day
        flows.length = 0
      }
    } else {
      if (!entry) continue
      const n = record.record_type === 'consumption_delta' ? -entry.count : entry.count
      if (day >= from) flows.push({ channel: record.acquisition_channel || '', n })
      if (stock == null) continue
      stock += n
      if (stock < 0) stock = null
    }
    if (day < from) start = stock
    points.set(day, { day, stock })
  }
  const delta = stock == null || start == null ? null : stock - start
  const flowNet = flows.reduce((net, flow) => net + flow.n, 0)
  return {
    start, firstCount, lastCount, points: [...points.values()], flows, n: stock, delta,
    adjustment: delta == null ? null : delta - flowNet,
    net: start == null ? flowNet : delta
  }
}

export function settleDrawResources(records, from, to, mailbox, mailboxHistory, basis, sourceLabel) {
  const dates = resourceRangeDates(from, to)
  const ordered = orderStockRecords(records)
  const zhuyu = stockPeriod(ordered, 'zhuyu', from, to)
  const addZhuyu = basis === 'zhuyu' || basis === 'all'
  const addMail = basis === 'mailbox' || basis === 'all'
  const mailPoints = addMail ? [...mailboxHistory]
    .sort((a, b) => Date.parse(a.effective_at) - Date.parse(b.effective_at) || a.version - b.version)
    .map(mail => ({ day: localDayKey(mail.effective_at), stock: mailboxCoins(mail) })) : []
  const aggregateFlow = (flows, positive) => {
    const sources = new Map()
    for (const { channel, n } of flows) {
      if (positive ? n > 0 : n < 0) sources.set(channel, (sources.get(channel) || 0) + n)
    }
    return [...sources].map(([channel, n]) => ({ channel, source: sourceLabel(channel), n }))
      .sort((a, b) => Math.abs(b.n) - Math.abs(a.n))
  }
  const resources = DRAW_RESOURCES.map(({ id, name }) => {
    const period = stockPeriod(ordered, id, from, to)
    // 余额会沿用到未更新的日期，单看净变化无法区分未更新和零变化。
    const recordedDays = new Set(period.points.map(point => point.day))
    if (id === 'baijinbi') {
      if (addZhuyu) for (const point of zhuyu.points) recordedDays.add(point.day)
      for (const point of mailPoints) recordedDays.add(point.day)
    }
    const series = dates.map(day => resourceCalendarValue(period.points, day).stock)
    const daily = series.map((v, i) => {
      const prev = period.firstCount === dates[i] ? period.start : i ? series[i - 1] : period.firstCount ? null : period.start
      return prev == null || v == null ? null : v - prev
    })
    const income = aggregateFlow(period.flows, true)
    const expense = aggregateFlow(period.flows, false)
    return {
      id, name, n: period.n, start: period.start, firstCount: period.firstCount, daily, recordedDays,
      delta: period.delta, adjustment: period.adjustment, income, expense,
      totalIncome: income.reduce((sum, row) => sum + row.n, 0),
      totalExpense: expense.reduce((sum, row) => sum + row.n, 0),
      series: id === 'baijinbi' && (addMail || addZhuyu) ? dates.map((day, i) => {
        const fruit = addZhuyu ? resourceCalendarValue(zhuyu.points, day).stock : 0
        const mail = addMail ? resourceCalendarValue(mailPoints, day).stock : 0
        return series[i] == null || fruit == null || mail == null ? null : series[i] + fruit * 50 + mail
      }) : series,
      lastCount: formatCnDate(period.lastCount)
    }
  })
  return {
    days: dates.map(dayInfo), resources, zhuyu: zhuyu.n,
    mail: mailbox ? mailboxCoins(mailbox) : null,
    mailTickets: mailbox ? mailbox.fu_chuan_mail_count * 3 : null
  }
}

function mailboxCoins(mailbox) {
  return mailbox.white_coin_mails.reduce((sum, line) => sum + line.count * line.coins_per_mail, 0)
}

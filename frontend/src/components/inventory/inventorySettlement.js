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

export function settleRecentHarvest(records, from, favorites) {
  const undone = new Set()
  const coins = new Map([['baijinbi', null], ['zhuyu', null]])
  const papers = new Map()
  const agents = Object.create(null)
  const paperDays = new Map()
  for (const id of favorites ?? []) papers.set(id, null)
  function notePaper(day, id, gain) {
    if (gain > 0) agents[id] = (agents[id] ?? 0) + gain
    if (!favorites?.has(id)) return
    if (!paperDays.has(day)) paperDays.set(day, { total: null, gains: new Map() })
    const summary = paperDays.get(day)
    // null 只表示建立基准，不能覆盖同日已有的获得或可比较盘点。
    if (gain == null) return
    summary.total = (summary.total ?? 0) + gain
    if (gain > 0) summary.gains.set(id, (summary.gains.get(id) ?? 0) + gain)
  }
  for (const record of records) {
    if (record.record_type === 'resource_delta' && record.transaction_id?.startsWith('upgrade_')) {
      undone.add(record.transaction_id)
    }
    // A full snapshot also establishes zero for agents first named in later records.
    if (record.entity_type === 'agent') {
      for (const { id } of record.entries) papers.set(id, null)
    }
  }

  let whiteCoin = 0, snapshotCoin = 0, snapshotPaper = 0
  for (const { record, day } of orderStockRecords(records)) {
    const type = record.record_type
    if ((type === 'resource_delta' || type === 'consumption_delta') && undone.has(record.transaction_id)) continue
    const item = record.entity_type === 'item'
    const stock = item ? coins : papers
    if (type !== 'stock_snapshot') {
      for (const { id, count } of record.entries) {
        if (!stock.has(id)) continue
        if (day >= from && type === 'reward_delta') {
          if (!item) notePaper(day, id, Math.max(0, count))
          else if (count > 0) whiteCoin += count * (id === 'zhuyu' ? 50 : 1)
        }
        const expected = stock.get(id)
        if (expected != null) stock.set(id, expected + (type === 'consumption_delta' ? -count : count))
      }
      continue
    }

    const observed = new Map(record.entries.map(({ id, count }) => [id, count]))
    const include = day >= from && !/导入|备份/.test(record.acquisition_channel)
    let value = 0
    for (const [id, expected] of stock) {
      if (record.snapshot_scope !== 'full' && !observed.has(id)) continue
      const count = observed.get(id) ?? 0
      stock.set(id, count)
      if (!include || expected == null) {
        if (!item && day >= from) notePaper(day, id, null)
        continue
      }
      const delta = count - expected
      if (item) value += delta * (id === 'zhuyu' ? 50 : 1)
      else {
        const gain = Math.max(0, delta)
        notePaper(day, id, gain)
        snapshotPaper += gain
      }
    }
    // Net conversions within this snapshot before counting gains.
    snapshotCoin += Math.max(0, value)
  }
  return { whiteCoin: whiteCoin + snapshotCoin, snapshotCoin, agents, snapshotPaper, paperDays }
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
  function settleResource({ id, name }, period) {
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
  }
  const resources = DRAW_RESOURCES.map(resource => settleResource(resource, stockPeriod(ordered, resource.id, from, to)))
  return {
    days: dates.map(dayInfo), resources, zhuyu: zhuyu.n,
    zhuyuResource: settleResource({ id: 'zhuyu', name: '茱萸' }, zhuyu),
    mail: mailbox ? mailboxCoins(mailbox) : null,
    mailTickets: mailbox ? mailbox.fu_chuan_mail_count * 3 : null
  }
}

function mailboxCoins(mailbox) {
  return mailbox.white_coin_mails.reduce((sum, line) => sum + line.count * line.coins_per_mail, 0)
}

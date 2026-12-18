import { reactive, shallowReactive, watch } from 'vue'
import { listRecords } from '../../api/inventory.js'
import { itemIconUrl as icon, itemName } from '../../store/itemCatalog.js'
import { operatorAgents, readOperatorCatalog, xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { buildRewardInsights, localDayKey, summarizeDispatchDuration } from '../../data/inventory/acquiredStats.js'
import { BASE_INTEL_CHANNEL, REWARD_CHANNELS, SHOUCHUN_DISPATCH_CHANNEL } from '../../data/inventory/rewardChannels.js'
import { MANUAL_ITEM_IDS } from '../../data/inventory/manualItems.js'
import { DRAW_RESOURCES, resourceCalendarValue, resourceRangeDates } from '../../data/inventory/resourceBalance.js'
import { BUSINESS_TIMEZONE } from '../../utils/businessDay.js'
import { fallbackXinzhiIcon, onXinzhiLoad } from '../../api/request.js'

const dateWeekday = new Intl.DateTimeFormat('zh-CN', { timeZone: 'UTC', weekday: 'short' })
const clock = new Intl.DateTimeFormat('zh-CN', { timeZone: BUSINESS_TIMEZONE, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
const channelLabels = new Map(REWARD_CHANNELS.map(channel => [channel.id, channel.label]))
const LUOYANG = '派遣-洛阳'

export { icon }
// 首次使用即读取一次后台图鉴；读取中或失败时沿用本地目录兜底。
void readOperatorCatalog().catch(() => {})
// 展示用的密探条目，统一由密探图鉴 store 派生：后台图鉴覆盖本地目录，新密探同样有名称、属性、品质与头像。
// q（品质数字）与 el（属性）沿用既有模板字段；属性取展示用的单个属性字符串。
export const AGENT_MAP = shallowReactive({})
watch(operatorAgents, entries => {
  const next = {}
  for (const entry of entries) next[entry.id] = { ...entry, q: Number(entry.rarity), el: entry.prof }
  for (const id of Object.keys(AGENT_MAP)) if (!(id in next)) delete AGENT_MAP[id]
  Object.assign(AGENT_MAP, next)
}, { immediate: true, flush: 'sync' })
// 库存统计与历史的密探小圆头像统一用心纸图标，与「心纸」页签一致。
export const xinzhiIcon = agent => xinzhiIconUrl(agent.id)
// 所有图片都失败后显示名字首字。目录更新时允许重试新链接。
export function useXinzhiIcon() {
  const failed = reactive(new Set())
  watch(operatorAgents, () => failed.clear())
  return {
    failed,
    onXinzhiLoad,
    onXinzhiError: (event, id) => { if (!fallbackXinzhiIcon(event)) failed.add(id) }
  }
}
export const fmt = n => n == null ? '—' : Number(n).toLocaleString('zh-CN')
export const signed = n => n == null ? '—' : (n > 0 ? '+' : n < 0 ? '−' : '') + fmt(Math.abs(n))
export const formatCnDate = date => date ? `${Number(date.slice(5, 7))}月${Number(date.slice(8, 10))}日` : ''
export const shortDate = date => date ? `${Number(date.slice(5, 7))}/${Number(date.slice(8, 10))}` : ''
export const sourceLabel = channel => channelLabels.get(channel) || channel || '未标注来源'

export function dayInfo(date) {
  return { date, label: formatCnDate(date), short: shortDate(date), dow: dateWeekday.format(new Date(date + 'T00:00:00Z')) }
}

export function recordRow(record) {
  const date = localDayKey(record.effective_at)
  const agent = record.entity_type === 'agent'
  const channel = record.acquisition_channel || ''
  const source = sourceLabel(channel)
  const type = record.record_type
  const snapshot = type === 'stock_snapshot'
  const upgrade = type === 'consumption_delta'
  const isRefund = type === 'resource_delta' && record.transaction_id?.startsWith('upgrade_')
  const isReset = record.transaction_id?.startsWith('reset_')
  const undone = upgrade && !!record.paired_record_id
  const daily = record.record_id.startsWith('yuanhub:daily-reward:') || record.record_id.startsWith('yuanhub:daily-whitecoin:')
  const kind = snapshot ? (channel.includes('导入') || channel.includes('备份') ? 'import' : 'count')
    : upgrade ? 'spend' : isRefund ? 'restore' : isReset ? 'exchange'
      : type === 'resource_delta' ? (record.entries.some(entry => entry.count > 0) ? 'exchange' : 'spend')
        : channel.includes('邮件') ? 'mail' : daily ? 'daily' : 'gain'
  const title = { count: '盘点', import: '导入', spend: upgrade ? '升级消耗' : '使用', restore: '撤销返还',
    exchange: isReset ? '密探重置' : '兑换', mail: '领取', daily: '今日奖励', gain: '获得' }[kind]
  const entries = record.entries.map(entry => {
    const name = agent ? AGENT_MAP[entry.id]?.name || entry.name || entry.id : itemName(entry.id, entry.name || entry.id)
    return [entry.id, name, upgrade ? -entry.count : entry.count, entry.previous_count ?? null]
  })
  const d = dayInfo(date)
  return {
    id: record.record_id, date, dateLabel: d.label, dow: d.dow, time: clock.format(new Date(record.effective_at)),
    entityType: record.entity_type, agent, source, channel, kind, title, lines: snapshot ? null : entries,
    snapshot: snapshot ? { total: entries.length, lines: entries } : null,
    undone, undoable: upgrade && record.transaction_id && !undone,
    deletable: !upgrade && !isRefund && !isReset,
    transaction: record.transaction_id, pairId: record.paired_record_id, original: record
  }
}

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

export function acquiredEntries(records) {
  return records.filter(record => record.record_type === 'reward_delta').flatMap(record => {
    const row = recordRow(record)
    return row.lines.filter(([, , count]) => count > 0).map(([id, name, count]) => ({
      recordId: row.id, itemId: id, itemName: name, amount: count, entityType: row.entityType,
      isAgent: row.agent, source: row.source, channel: row.channel
    }))
  })
}

export function baseHarvest(records, dates, favorites) {
  const rewards = records.filter(record => record.record_type === 'reward_delta')
  const bySource = rewards.filter(record => record.acquisition_channel === LUOYANG)
  const agentRewards = rewards.filter(record => record.entity_type === 'agent' &&
    /派遣|据点/.test(record.acquisition_channel || ''))
  const drops = agentRewards.filter(record =>
    [BASE_INTEL_CHANNEL, SHOUCHUN_DISPATCH_CHANNEL].includes(record.acquisition_channel))
  const randomDrops = new Map()
  for (const record of drops) {
    for (const entry of record.entries) randomDrops.set(entry.id, (randomDrops.get(entry.id) || 0) + entry.count)
  }
  const insights = buildRewardInsights({
    itemRecords: bySource, agentRecords: agentRewards, favoriteAgents: favorites.map(id => AGENT_MAP[id]).filter(Boolean)
  })
  const duration = summarizeDispatchDuration(rewards)
  const luoyangDuration = summarizeDispatchDuration(bySource)
  const frenzy = new Set([insights.whiteCoin.bestDay?.date])
  const lucky = new Set([insights.agents.luckyDay?.date, ...insights.agents.luckyCoframes.map(day => day.date)])
  return {
    days: dates.map(dayInfo), favorites, value: insights.whiteCoin.equivalent, coin: insights.whiteCoin.luoyang,
    zhuyu: insights.whiteCoin.luoyangZhuyu,
    hours: duration.convertedRecordCount ? duration.totalHours : null,
    luoyangHours: duration.luoyangHours,
    shouchunHours: duration.shouchunHours,
    partialHours: duration.unconvertedRecordCount > 0,
    partialLuoyangHours: luoyangDuration.unconvertedRecordCount > 0,
    frenzyDays: dates.flatMap((day, index) => frenzy.has(day) ? [index] : []),
    luckyDays: dates.flatMap((day, index) => lucky.has(day) ? [index] : []),
    rank: insights.agents.ranking.map(agent => ({
      ...agent, n: agent.count, random: randomDrops.has(agent.id), randomCount: randomDrops.get(agent.id)
    })),
    records: bySource.map(recordRow)
  }
}

export async function ledgerOpeningAt({ accountId, entityType, ids, from }, readOptions, isCurrent) {
  if (!from) return from
  const params = { accountId, entityType, kind: 'count', to: from, limit: 1 }
  const baseline = (await listRecords(params, readOptions)).items[0]
  if (!baseline || !isCurrent()) return from
  const missingIds = ids.filter(id => !baseline.entries.some(entry => entry.id === id)
    && (baseline.snapshot_scope !== 'full' || (entityType === 'item' && MANUAL_ITEM_IDS.has(id))))
  const additional = await Promise.all(missingIds.map(item => listRecords({ ...params, item }, readOptions)))
  return [baseline, ...additional.map(page => page.items[0])].filter(Boolean)
    .reduce((oldest, record) => Date.parse(record.effective_at) < Date.parse(oldest) ? record.effective_at : oldest, from)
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

export function drawLedger(records, from, to, mailbox, mailboxHistory, basis) {
  const dates = resourceRangeDates(from, to)
  const rows = records.filter(record => localDayKey(record.effective_at) >= from && record.record_type !== 'stock_snapshot').map(recordRow)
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
    days: dates.map(dayInfo), resources, rows, zhuyu: zhuyu.n,
    mail: mailbox ? mailboxCoins(mailbox) : null,
    mailTickets: mailbox ? mailbox.fu_chuan_mail_count * 3 : null
  }
}

function mailboxCoins(mailbox) {
  return mailbox.white_coin_mails.reduce((sum, line) => sum + line.count * line.coins_per_mail, 0)
}

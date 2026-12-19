import { reactive, shallowReactive, watch } from 'vue'
import { listRecords } from '../../api/inventory.js'
import { itemIconUrl as icon, itemName } from '../../store/itemCatalog.js'
import { operatorAgents, readOperatorCatalog, xinzhiIconUrl } from '../../store/operatorCatalog.js'
import { buildRewardInsights, localDayKey, summarizeDispatchDuration } from '../../data/inventory/acquiredStats.js'
import { BASE_INTEL_CHANNEL, REWARD_CHANNELS, SHOUCHUN_DISPATCH_CHANNEL } from '../../data/inventory/rewardChannels.js'
import { MANUAL_ITEM_IDS } from '../../data/inventory/manualItems.js'
import { fallbackXinzhiIcon, onXinzhiLoad } from '../../api/images.js'
import { dayInfo, formatClock } from './inventoryDates.js'
import { settleDrawResources } from './inventorySettlement.js'

export { dayInfo, formatCnDate, shortDate } from './inventoryDates.js'
export { addSnapshotFlow, fmt, kindLabelColor, orderStockRecords, parseSnapshot, signed, stockPeriod } from './inventorySettlement.js'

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
export const sourceLabel = channel => channelLabels.get(channel) || channel || '未标注来源'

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
    id: record.record_id, date, dateLabel: d.label, dow: d.dow, time: formatClock(record.effective_at),
    entityType: record.entity_type, agent, source, channel, kind, title, lines: snapshot ? null : entries,
    snapshot: snapshot ? { total: entries.length, lines: entries } : null,
    undone, undoable: upgrade && record.transaction_id && !undone,
    deletable: !upgrade && !isRefund && !isReset,
    transaction: record.transaction_id, pairId: record.paired_record_id, original: record
  }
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

export function drawLedger(records, from, to, mailbox, mailboxHistory, basis) {
  const rows = records.filter(record => localDayKey(record.effective_at) >= from && record.record_type !== 'stock_snapshot').map(recordRow)
  return { ...settleDrawResources(records, from, to, mailbox, mailboxHistory, basis, sourceLabel), rows }
}

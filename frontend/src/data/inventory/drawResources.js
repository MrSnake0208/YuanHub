import { OFFICIAL_AFFAIRS_CHANNEL } from './officialAffairsRewards.js'

export const DRAW_TICKETS = [
  { id: 'fuchuan', name: '符传' },
  { id: 'tianjifuchuan', name: '天机符传' }
]
const RESOURCE_NAMES = { baijinbi: '白金币', zhuyu: '茱萸', jizhi: '鸡炙' }
const MAX = 2147483647

export function drawResourceName(id) {
  return RESOURCE_NAMES[id] || DRAW_TICKETS.find(ticket => ticket.id === id)?.name
}

export function drawResourceChanges({ action, ticketId, quantity, channel }) {
  if (!DRAW_TICKETS.some(ticket => ticket.id === ticketId) &&
    !(ticketId === 'baijinbi' && action === 'use') &&
    !(ticketId === 'jizhi' && action === 'use' && ['use', OFFICIAL_AFFAIRS_CHANNEL].includes(channel)) &&
    !(ticketId === 'zhuyu' && action === 'exchange' && channel === 'standard')) throw new Error('请选择适用于该操作的资源')
  if (!/^[1-9]\d*$/.test(String(quantity)) || !Number.isSafeInteger(Number(quantity)) || Number(quantity) > MAX) throw new Error('数量须为有效正整数')
  const count = Number(quantity)
  if (ticketId === 'baijinbi') {
    const purpose = typeof channel === 'string' ? channel.trim() : ''
    if (!purpose || purpose.length > 64) throw new Error('请填写 1–64 字的白金币用途')
    return [{ id: 'baijinbi', count: -count }]
  }
  if (ticketId === 'zhuyu') {
    if (count * 50 > MAX) throw new Error('兑换所得超过支持上限')
    return [{ id: 'zhuyu', count: -count }, { id: 'baijinbi', count: count * 50 }]
  }
  if (action === 'gain') {
    if (!channel.trim() || channel.length > 64 || channel.includes('派遣')) throw new Error('请填写有效的奖励来源')
    return [{ id: ticketId, count }]
  }
  if (action === 'use' && (ticketId === 'jizhi' || channel === 'use')) return [{ id: ticketId, count: -count }]
  if (action !== 'exchange' || !['standard', 'monthly-shop'].includes(channel)) throw new Error('请选择有效的操作与渠道')
  if (channel === 'monthly-shop' && (ticketId !== 'fuchuan' || count % 10 !== 0)) throw new Error('月卡商店每份兑换10张普通符传')
  const cost = channel === 'monthly-shop' ? count / 10 * 1600 : count * 200
  if (cost > MAX) throw new Error('兑换花费超过支持上限')
  return [{ id: 'baijinbi', count: -cost }, { id: ticketId, count }]
}

export function drawResourcePreview(draft, balances) {
  return drawResourceChanges(draft).map(change => {
    const balance = balances?.[change.id]
    const name = drawResourceName(change.id)
    if (!Number.isInteger(balance) || balance < 0) throw new Error(`请先盘点${name}库存`)
    const after = balance + change.count
    if (after < 0) throw new Error(`${name}库存不足（当前 ${balance.toLocaleString()}，需要 ${Math.abs(change.count).toLocaleString()}），请减少数量`)
    if (after > MAX) throw new Error(`${name}库存超过支持上限`)
    return { ...change, name, before: balance, after }
  })
}

// A full or listed snapshot is required for every side, including the currency received.
export function drawBackfillCutoff({ action, ticketId }, cutoffs) {
  const ids = action === 'exchange' ? [ticketId, 'baijinbi'] : [ticketId]
  const times = ids.map(id => Date.parse(cutoffs?.[id]))
  return times.every(Number.isFinite) ? Math.max(...times) : null
}

export function resourceEntrySummary(entries, recordType) {
  return (entries || []).map(entry => {
    const sign = recordType === 'resource_delta' ? (entry.count < 0 ? '−' : '+')
      : recordType === 'reward_delta' ? '+' : recordType === 'consumption_delta' ? '−' : '='
    return (entry.name || entry.id) + sign + (recordType === 'resource_delta' ? Math.abs(entry.count) : entry.count)
  }).join('、')
}

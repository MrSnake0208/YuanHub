import { invalidateReads } from '../api/readCache.js'
import { reactive } from 'vue'
import { openAccountEventStream } from '../api/accountEvents.js'
import { findLoadedAccountName } from '../api/accounts.js'
import { listRecords } from '../api/inventory.js'
import { AGENT_CATALOG } from '../data/inventory/catalog.js'
import { getItem } from './itemCatalog.js'
import { activeAccount } from './activeAccount.js'
import { auth } from './auth.js'
import { beta } from './beta.js'
import { operatorUpdateFromEvent } from '../utils/operatorEvents.js'

const listeners = new Set()
const seenEventIds = new Set()
const toastTimers = new Map()
const agentNames = new Map(AGENT_CATALOG.map(entry => [entry.id, entry.name]))
const entityName = (entry, type) => (type === 'agent' ? agentNames.get(entry.id) : getItem(entry.id)?.name) || entry.name || entry.id
let inventoryToastFavoriteAgentIds = new Set()
let stream = null
let streamAccountId = ''
let streamUserId = ''

export const accountEvents = reactive({
  toasts: [], history: [], connected: false
})

export function hasLiveAccountEvents(accountId) {
  return Boolean(accountId && accountEvents.connected && streamAccountId === accountId && streamUserId === auth.userInfo?.id)
}

function eventIdOf(message) {
  const data = message && message.data
  return (message && message.id) || (data && data.event_id) || ''
}

function rememberEvent(eventId) {
  if (!eventId) return true
  if (seenEventIds.has(eventId)) return false
  seenEventIds.add(eventId)
  if (seenEventIds.size > 300) seenEventIds.delete(seenEventIds.values().next().value)
  return true
}

function removeToast(id) {
  const timer = toastTimers.get(id)
  if (timer != null) clearTimeout(timer)
  toastTimers.delete(id)
  accountEvents.toasts = accountEvents.toasts.filter(function (toast) { return toast.id !== id })
}

function showToast(toast) {
  const id = globalThis.crypto && typeof globalThis.crypto.randomUUID === 'function'
    ? globalThis.crypto.randomUUID()
    : 'account-event-' + Date.now() + '-' + Math.random().toString(36).slice(2)
  const entry = Object.assign({ id: id, tone: 'success', kind: 'system', title: '', detail: '' }, toast)
  accountEvents.toasts = accountEvents.toasts.concat(entry).slice(-3)
  accountEvents.history = [entry, ...accountEvents.history].slice(0, 20)
  if (entry.tone !== 'warning') {
    const timer = setTimeout(function () { removeToast(id) }, entry.detail || entry.entries?.length ? 10000 : 3800)
    toastTimers.set(id, timer)
  }
}

function formatInventoryEntry(entry, recordType, entityType) {
  const name = entry && entityName(entry, entityType)
  const rawCount = Number(entry && entry.count)
  const count = Number.isFinite(rawCount) ? rawCount : 0
  const sign = recordType === 'stock_snapshot' ? '=' : (count > 0 ? '+' : '')
  return name + sign + count
}

function inventoryRecordId(record) {
  return String(record && (record.record_id || record.recordId) || '').trim()
}

function inventoryRecordType(record) {
  return String(record && (record.record_type || record.recordType) || '').trim()
}

function inventoryRecordChannel(record) {
  return String(record && (record.acquisition_channel || record.acquisitionChannel) || '').trim()
}

function inventoryToastRecord(records) {
  const record = Array.isArray(records) ? records.find(function (item) {
    return Array.isArray(item && item.entries) && item.entries.length
  }) : null
  return record || null
}

function inventoryToastEntries(records, channel) {
  const matchingRecords = (Array.isArray(records) ? records : []).filter(function (record) {
    return record && inventoryRecordType(record) !== 'stock_snapshot' && inventoryRecordChannel(record) === channel && Array.isArray(record.entries)
  })
  return matchingRecords.flatMap(function (record) {
    return record.entries.map(function (entry) {
      const entityType = entry && (entry.entity_type || entry.entityType) || record.entity_type || record.entityType || ''
      return Object.assign({}, entry, {
        name: entry && entityName(entry, entityType),
        entityType: entityType,
        display: formatInventoryEntry(entry, inventoryRecordType(record), entityType),
        highlight: entry && entry.id === 'baijinbi'
          ? 'is-white-coin'
          : (entry && entry.id === 'zhuyu'
              ? 'is-zhuyu'
              : (entityType === 'agent' && inventoryToastFavoriteAgentIds.has(entry.id) ? 'is-favorite-agent' : ''))
      })
    })
  })
}

function inventoryToastDetail(records) {
  return (Array.isArray(records) ? records : []).filter(function (record) {
    return record && inventoryRecordType(record) !== 'stock_snapshot' && Array.isArray(record.entries)
  }).flatMap(function (record) {
    return record.entries.map(function (entry) {
      return formatInventoryEntry(entry, inventoryRecordType(record), record.entity_type || record.entityType)
    })
  }).join(' · ')
}

async function resolveInventoryToastRecords(data) {
  const records = Array.isArray(data && data.records) ? data.records : []
  const missingChannelIds = new Set(records.filter(function (record) {
    return inventoryRecordType(record) !== 'stock_snapshot' && !inventoryRecordChannel(record) && inventoryRecordId(record)
  }).map(inventoryRecordId))
  if (!missingChannelIds.size || !auth.isLoggedIn) return records

  const accountId = String(data.account_id || data.accountId || activeAccount.id || '').trim()
  if (!accountId) return records
  try {
    const page = await listRecords({ accountId: accountId, limit: 100 })
    const storedById = new Map((Array.isArray(page && page.items) ? page.items : []).map(function (record) {
      return [inventoryRecordId(record), record]
    }))
    return records.map(function (record) {
      if (inventoryRecordChannel(record)) return record
      const stored = storedById.get(inventoryRecordId(record))
      const channel = inventoryRecordChannel(stored)
      return channel ? Object.assign({}, record, { acquisition_channel: channel }) : record
    })
  } catch (_) {
    // Older event payloads omit the channel. A failed history lookup must not suppress the toast.
    return records
  }
}

async function notifyInventoryImport(data) {
  const accountId = String(data.account_id || data.accountId || activeAccount.id || '').trim()
  const records = await resolveInventoryToastRecords(data)
  if (accountId && accountId !== activeAccount.id) return
  const record = inventoryToastRecord(records)
  const isSnapshot = records.some(function (item) { return inventoryRecordType(item) === 'stock_snapshot' })
  const channel = inventoryRecordChannel(record)
  const isExpandedChannel = channel === '据点情报' || channel.indexOf('派遣') === 0
  showToast({
    kind: 'inventory',
    title: isSnapshot ? '库存已同步' : (isExpandedChannel ? channel : '新增库存流水'),
    detail: isSnapshot ? '' : (isExpandedChannel ? '' : (inventoryToastDetail(records) || '库存已同步')),
    entries: isSnapshot || !isExpandedChannel ? [] : inventoryToastEntries(records, channel),
    inventoryChannel: channel,
    inventorySnapshot: isSnapshot
  })
}

function notifyForEvent(message) {
  const data = message.data || {}
  const operatorUpdate = operatorUpdateFromEvent(message)
  if (operatorUpdate) {
    const operatorId = operatorUpdate.operatorId
    const operator = AGENT_CATALOG.find(function (entry) { return entry.id === operatorId })
    const name = (operator && operator.name) || entityNames.get(operatorId) || operatorId || '密探'
    const isRecruitment = operatorUpdate.effect === 'new'
    showToast({
      kind: 'operator',
      operatorId: operatorId,
      rarity: operator && operator.rarity,
      action: isRecruitment ? 'recruited' : 'updated',
      title: name + ' · ' + (isRecruitment ? '已招募' : '已更新'),
      detail: isRecruitment ? 'NEW RECRUITMENT' : 'COMPENDIUM UPDATED'
    })
  } else if (message.event === 'operator_scan_import' && (data.status === 'review' || data.status === 'rejected')) {
    const operator = AGENT_CATALOG.find(function (entry) { return entry.id === data.operator_id })
    const name = (operator && operator.name) || entityNames.get(data.operator_id) || data.operator_id || '密探'
    const recordId = data.record_id || data.recordId || ''
    const operatorId = data.operator_id || data.operatorId || ''
    const accountId = data.account_id || data.accountId || activeAccount.id
    const reviewHref = recordId && operatorId && accountId
      ? '/operator?' + new URLSearchParams({ account_id: accountId, review_record: recordId, review_operator: operatorId })
      : '/operator'
    showToast({ kind: 'operator', tone: 'warning', title: name + '需要复核', detail: '部分内容可能已保存，请核对采集结果', reviewHref })
  } else if (message.event === 'star_inventory_synced') {
    const accountName = findLoadedAccountName(data.account_id || data.accountId || activeAccount.id)
    showToast({
      kind: 'system',
      title: accountName ? accountName + ' · 星石背包已同步' : '星石背包已同步',
      detail: data.inheritance_pending
        ? '旧养成计划来源已保留，继承处理功能将在后续开放。重新打开星石页面可读取新背包。'
        : '重新打开星石页面可读取新背包，旧背包恢复点已保留。'
    })
  } else if (message.event === 'inventory_import') {
    void notifyInventoryImport(data)
  }
}

function publish(message) {
  if (!message) return
  const data = message.data || {}
  if (data.account_id && data.account_id !== activeAccount.id) return
  if (!rememberEvent(eventIdOf(message))) return
  const event = message.event || ''
  const account = data.account_id || data.accountId || activeAccount.id
  // Subscriptions and mailbox responses are read directly by their active views.
  if (!data.preview && !['calendar_subscriptions_changed', 'mailbox_changed', 'daily_zhuyu_preference_changed'].includes(event)) {
    let domains
    if (event === 'calendar_private_items_changed') domains = ['private-calendar']
    else if (event.startsWith('star_')) domains = ['star', 'inventory']
    else if (event === 'operator_favorites' || event.startsWith('inventory_')) domains = ['inventory']
    else if (event.startsWith('operator')) domains = ['operator', 'inventory']
    invalidateReads(auth.userInfo?.id, account, domains)
  }
  notifyForEvent(message)
  listeners.forEach(function (listener) { listener(message) })
}

export function subscribeAccountEvents(listener) {
  listeners.add(listener)
  return function unsubscribe() { listeners.delete(listener) }
}

export function syncAccountEventStream() {
  const accountId = auth.isLoggedIn && beta.canUseBetaFeatures ? activeAccount.id : ''
  const userId = auth.userInfo?.id || ''
  if (stream && streamAccountId === accountId && streamUserId === userId) return
  stopAccountEventStream()
  if (!accountId) return
  streamAccountId = accountId
  streamUserId = userId
  seenEventIds.clear()
  let openCount = 0
  const current = () => streamAccountId === accountId && streamUserId === userId && auth.userInfo?.id === userId && activeAccount.id === accountId
  stream = openAccountEventStream({
    accountId: accountId,
    onOpen: function () {
      if (!current()) return
      accountEvents.connected = true
      const reconnected = openCount > 0
      openCount += 1
      if (reconnected) invalidateReads(userId, accountId)
      listeners.forEach(function (listener) {
        listener({ event: 'account_stream_open', data: { account_id: accountId, reconnected } })
      })
    },
    onEvent: message => { if (current() && beta.canUseBetaFeatures) publish(message) },
    onError: () => { if (current()) accountEvents.connected = false }
  })
}

export function stopAccountEventStream() {
  accountEvents.connected = false
  if (stream) stream.close()
  stream = null
  streamAccountId = ''
  streamUserId = ''
  for (const timer of toastTimers.values()) clearTimeout(timer)
  toastTimers.clear()
  accountEvents.toasts = []
  accountEvents.history = []
}

export function dismissAccountEventToast(id) {
  removeToast(id)
}

export function setInventoryToastFavoriteAgentIds(ids) {
  inventoryToastFavoriteAgentIds = new Set(Array.isArray(ids) ? ids.filter(Boolean) : [])
}

export function previewAccountEvent(kind) {
  if (!import.meta.env.DEV) return
  const base = {
    event_id: 'preview:' + Date.now() + ':' + Math.random().toString(36).slice(2),
    account_id: activeAccount.id,
    preview: true
  }
  if (kind === 'inventory' || kind === 'inventory-dispatch' || kind === 'inventory-snapshot') {
    publish({ event: 'inventory_import', data: Object.assign({}, base, {
      accepted: 1,
      records: [{
        record_type: kind === 'inventory-snapshot' ? 'stock_snapshot' : 'reward_delta',
        acquisition_channel: kind === 'inventory-dispatch' ? '派遣' : (kind === 'inventory' ? '据点情报' : ''),
        entity_type: 'item',
        entries: [
          { id: 'baimozhijiu', count: 3 },
          { id: 'bingshucanjuan', count: 1 },
          { id: 'baijinbi', count: 500 },
          { id: 'zhuyu', count: 50 },
          { id: 'char_001_yangxiu', entity_type: 'agent', count: 2 }
        ]
      }]
    }) })
    return
  }
  const status = kind === 'review' ? 'review' : 'accepted'
  publish({
    event: 'operator_scan_import',
    data: Object.assign({}, base, {
      operator_id: kind === 'fazheng-new'
        ? 'char_108_fazheng'
        : (kind === 'shizimiao-sp-new'
            ? 'char_085_shizimiaosp'
            : (kind === 'chendeng-sp-new' ? 'char_084_chendengsp' : 'char_121_menghuo')),
      status: status,
      record_id: 'scan:preview',
      revision: kind === 'operator-new' || kind === 'fazheng-new' || kind === 'shizimiao-sp-new' || kind === 'chendeng-sp-new' ? 1 : 8
    })
  })
}

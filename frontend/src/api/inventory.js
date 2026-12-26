import { readCatalog } from './catalogCache.js'
// 库存（inventory）接口封装 —— 对照《5.1-库存数据交换协议-v2.md》《5.0-库存数据后端设计.md》
// 后端为 Spring Boot，BaseURL 见 src/api/base.js 的 API_BASE；
// 响应统一包 ApiResult{ status_code, message, data }，request() 成功时返回 data。
// 例外：导出接口（exportInventory）直接返回完整交换文档（无 ApiResult 包装），故用 raw。
//
// Jackson SNAKE_CASE：请求/响应 JSON 字段均为 snake_case（entity_type、catalog_version、
// record_id、record_type、effective_at、snapshot_scope、account_id 等）。
// 约定同 src/api/ledger.js：函数入参一律 camelCase，内部转 snake_case。
import { request } from './request.js'
import { auth } from '../store/auth.js'
import { deserializeInventoryRecordPage, serializeInventoryExchangeDocument, validateInventoryExchangeDocument } from '../data/inventory/exchange.js'

const PATH = '/v1/inventory'

function notifyInventoryUpdated(userId, accountIds) {
  if (typeof window === 'undefined' || !userId) return
  for (const accountId of new Set(accountIds)) {
    if (accountId) window.dispatchEvent(new CustomEvent('yuanhub:inventory-updated', { detail: { accountId, userId } }))
  }
}

// —— 统一子账号（库存 × 密探共用） ——
// 账号 CRUD 已统一到 /v1/accounts（见 src/api/accounts.js）；
// 这里保留导出，兼容既有调用方，库存/密探两页共用同一批子账号。
export {
  listAccounts,
  createAccount,
  updateAccountGame,
  renameAccount,
  deleteAccount
} from './accounts.js'

// —— 密探特别关注（按子账号隔离，仅普通登录 JWT）——

export function listAgentFavorites(accountId, onRevalidated) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/agent-favorites' + (qs ? '?' + qs : ''), { auth: true, onRevalidated })
}

export function addAgentFavorite(accountId, agentId, { expectedUserId } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/agent-favorites/' + encodeURIComponent(agentId) + (qs ? '?' + qs : ''), {
    method: 'PUT',
    expectedUserId,
    auth: true
  })
}

export function removeAgentFavorite(accountId, agentId, { expectedUserId } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/agent-favorites/' + encodeURIComponent(agentId) + (qs ? '?' + qs : ''), {
    method: 'DELETE',
    expectedUserId,
    auth: true
  })
}

// 对象目录（公开，无需登录）
// 返回 { format, version, catalog_version, entities: [{ entity_type, id, name }] }
export function getCatalog({ fresh = false } = {}) {
  if (fresh) return request(PATH + '/catalog', { cache: 'reload' })
  return readCatalog('inventory', PATH + '/catalog', 'entities')
}

// 导入（POST，需登录）——body 为完整交换文档 v2；staminaCost、dispatchHours 分别映射为 stamina_cost、dispatch_hours。
// 响应 { accepted, duplicates, history_only, superseded, warnings: [] }
export async function importInventory(doc, { expectedUserId } = {}) {
  const userId = String(expectedUserId ?? auth.userInfo?.id ?? '')
  const result = await request(PATH + '/import', {
    method: 'POST',
    auth: true,
    body: serializeInventoryExchangeDocument(doc),
    ...(expectedUserId === undefined ? {} : { expectedUserId })
  })
  if (result?.accepted > 0) notifyInventoryUpdated(userId, doc.records.map(record => record.account_id))
  return result
}

export function previewRewardAnnotations(doc, { expectedUserId } = {}) {
  return request(PATH + '/reward-annotations/preview', {
    method: 'POST', auth: true, body: serializeInventoryExchangeDocument(doc),
    ...(expectedUserId === undefined ? {} : { expectedUserId }),
  })
}

export async function annotateRewards(doc, expectedInventoryRevision, { expectedUserId } = {}) {
  const userId = String(expectedUserId ?? auth.userInfo?.id ?? '')
  const result = await request(PATH + '/reward-annotations', {
    method: 'POST', auth: true,
    body: { document: serializeInventoryExchangeDocument(doc), expected_inventory_revision: expectedInventoryRevision },
    ...(expectedUserId === undefined ? {} : { expectedUserId }),
  })
  if (result?.accepted > 0) notifyInventoryUpdated(userId, doc.records.map(record => record.account_id))
  return result
}

// 第三方导入（Open API Token）——与登录导入共用同一份协议序列化和校验。
export function importInventoryOpenApi(doc, token) {
  return request('/open-api/inventory/import', {
    method: 'POST',
    headers: { Authorization: 'Bearer ' + token },
    body: serializeInventoryExchangeDocument(doc)
  })
}

// 当前库存（GET，需登录）——accountId 必填；entityType?：'item' | 'agent'
// 返回 [{ entity_type, entries: { "<id>": { count, listed_baseline_at } } }]
export function getCurrent({ accountId, entityType, summary = false } = {}, { expectedUserId, fresh = false, onRevalidated, select } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (entityType != null && entityType !== '') params.set('entity_type', entityType)
  const qs = params.toString()
  const options = { auth: true, expectedUserId, onRevalidated, select, ...(fresh ? { headers: { 'Cache-Control': 'no-cache' } } : {}) }
  if (summary && entityType === 'item') {
    const path = PATH + '/item-summary'
    return request(path + '?' + new URLSearchParams({ account_id: accountId }), options).catch(error => {
      // 新前端连到旧后端时，仅在摘要路由不存在时回退。
      if (error?.status !== 404 || error.code || ![path, path.slice(1)].some(p => error.message === '请求资源 ' + p + ' 不存在')) throw error
      return request(PATH + '/current?' + qs, options)
    })
  }
  return request(PATH + '/current' + (qs ? '?' + qs : ''), options)
}

// 时段获得量（GET，需登录）——{ accountId, entityType, from, to }
// from/to 为 RFC 3339 时刻（后端 OffsetDateTime）；返回 { entity_type, from, to, acquired: { "<id>": count } }
export function getAcquired({ accountId, entityType, from, to }, { fresh = false, expectedUserId } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (entityType != null && entityType !== '') params.set('entity_type', entityType)
  if (from != null) params.set('from', from)
  if (to != null) params.set('to', to)
  const qs = params.toString()
  return request(PATH + '/acquired' + (qs ? '?' + qs : ''), { auth: true, fresh, expectedUserId })
}

// 导出（GET，需登录）——{ accountId?, scope?, include, from, to }
// 二选一：account_id（单账号）或 scope=all（全部账号）；include 为 current 或 current,rewards。
// 注意：后端导出接口直接返回交换文档（无 ApiResult 包装），故用 raw。
export async function exportInventory({ accountId, scope, include, from, to }) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (scope != null && scope !== '') params.set('scope', scope)
  if (include != null) params.set('include', include)
  if (from != null) params.set('from', from)
  if (to != null) params.set('to', to)
  const qs = params.toString()
  const data = await request(PATH + '/export' + (qs ? '?' + qs : ''), { auth: true, raw: true })
  if (data?.format !== 'myshare-inventory-exchange' || data.version !== 2 ||
      !Number.isFinite(Date.parse(data.exported_at)) || !data.producer?.platform ||
      !Array.isArray(data.records) || !data.records.length ||
      data.records.some(record => !record?.record_id || !Array.isArray(record.entries))) {
    throw new Error('库存备份格式不完整，请重新导出。')
  }
  return validateInventoryExchangeDocument(data)
}

// 库存记录（游标分页，from 含起点、to 不含终点）。details 返回上次快照数量和关联升级记录。
export async function listRecords({ accountId, entityType, from, to, cursor, limit, item, source, searchSource, kind, recordId, details, includeTotal } = {}, { expectedUserId, fresh = false } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (entityType != null && entityType !== '') params.set('entity_type', entityType)
  if (from != null) params.set('from', from)
  if (to != null) params.set('to', to)
  if (cursor != null && cursor !== '') params.set('cursor', cursor)
  if (limit != null) params.set('limit', String(limit))
  for (const id of Array.isArray(item) ? item : item ? [item] : []) params.append('item', id)
  if (source != null) params.set('source', source)
  if (searchSource) params.set('search_source', searchSource)
  if (kind) params.set('kind', kind)
  if (recordId) params.set('record_id', recordId)
  if (details) params.set('details', 'true')
  if (includeTotal) params.set('include_total', 'true')
  const qs = params.toString()
  const page = await request(PATH + '/records' + (qs ? '?' + qs : ''), { auth: true, ...(expectedUserId === undefined ? {} : { expectedUserId }), ...(fresh ? { headers: { 'Cache-Control': 'no-cache' } } : {}) })
  return deserializeInventoryRecordPage(page)
}

export function readInventoryMailbox(accountId, expectedUserId) {
  return request(PATH + '/mailbox-reserve?' + new URLSearchParams({ account_id: accountId }), { auth: true, expectedUserId, fresh: true })
}

export async function changeRewardCounts(accountId, recordId, entries, expectedUserId) {
  const path = PATH + '/records/' + encodeURIComponent(recordId) + '/entries'
  const params = new URLSearchParams({ account_id: accountId })
  const result = await request(path + '?' + params, {
    method: 'PATCH', auth: true, expectedUserId, body: { entries }
  })
  notifyInventoryUpdated(String(expectedUserId), [accountId])
  return result
}

export async function changeHeartPaperCount(accountId, { recordId, agentId, value, expectedCount }, expectedUserId) {
  const path = PATH + '/records/' + encodeURIComponent(recordId) + '/entries/' + encodeURIComponent(agentId)
  const params = new URLSearchParams({ account_id: accountId })
  const undo = value === null
  if (undo) params.set('expected_count', String(expectedCount))
  const result = await request(path + '?' + params, {
    method: undo ? 'DELETE' : 'PATCH', auth: true, expectedUserId,
    ...(undo ? {} : { body: { count: value, expected_count: expectedCount } })
  })
  notifyInventoryUpdated(String(expectedUserId), [accountId])
  return result
}

// 删除单条记录（DELETE，需登录）——删除后后端全量重放剩余记录重建库存
// 返回 true；不存在/越权抛 404
export async function deleteRecord(recordId, accountId) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  const userId = String(auth.userInfo?.id ?? '')
  const result = await request(PATH + '/records/' + encodeURIComponent(recordId) + (qs ? '?' + qs : ''), {
    method: 'DELETE',
    auth: true
  })
  if (result === true) notifyInventoryUpdated(userId, [accountId])
  return result
}

export async function restoreRecord(recordId, accountId) {
  const params = new URLSearchParams({ account_id: accountId })
  const userId = String(auth.userInfo?.id ?? '')
  const result = await request(PATH + '/records/' + encodeURIComponent(recordId) + '/restore?' + params, {
    method: 'POST',
    auth: true
  })
  if (result === true) notifyInventoryUpdated(userId, [accountId])
  return result
}

// Positive rewards and distinct acquisition dates in [fromDate, toDate), in the selected timezone.
export function getAcquiredSummary({ accountId, entityType, fromDate, toDate, timezone }) {
  const params = new URLSearchParams({ account_id: accountId, entity_type: entityType, from_date: fromDate, to_date: toDate, timezone })
  return request(PATH + '/acquired-summary?' + params, { auth: true })
}

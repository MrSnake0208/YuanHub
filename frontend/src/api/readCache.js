import { shallowRef } from 'vue'
import { deleteReads, endReadSession, restoreReads, saveRead, startReadSession, SNAPSHOT_MAX_AGE } from './readSnapshots.js'

// Only successful JSON reads on these routes may survive a request.
const resources = new Map([
  ['/v1/accounts', 'accounts'],
  ['/v1/today/preferences/mobile', 'today-preferences'],
  ['/v1/today/preferences/desktop', 'today-preferences'],
  ['/v1/operator/current', 'operator'],
  ['/v1/operator/annotations', 'operator'],
  ['/v1/operator/growth-targets', 'operator'],
  ['/v1/operator/training-workspace', 'operator'],
  ['/v1/operator/reserve-workspace', 'operator'],
  ['/v1/inventory/current', 'inventory'],
  ['/v1/inventory/item-summary', 'inventory'],
  ['/v1/inventory/agent-favorites', 'inventory'],
  ['/v1/star-state/current', 'star'],
  ['/v1/activity-calendar', 'calendar'],
  ['/v1/activity-calendar/private-items', 'private-calendar']
])
// New display-only reads must not change caching for editors and other consumers.
const displayResources = new Map([
  ['/v1/operator/organization', 'operator'],
  ['/v1/star-loadout/current', 'star'],
  ['/v1/activity-calendar/subscriptions', 'subscriptions'],
  ['/v1/redeem-codes', 'redeem'],
  ['/v1/inventory/mailbox-reserve/daily-status', 'daily'],
  ['/v1/inventory/mailbox-reserve/sync', 'mailbox'],
  ['/hub/ledger/purchases', 'purchases'],
  ['/v1/changelog/notice', 'notice']
])
const entries = new Map()
const FRESH_MS = 30_000
const STALE_MS = 180_000
export let readSession = 0

const keyFor = (user, scope) => JSON.stringify([user, scope.account, scope.path])
const createEntry = (scope, user) => ({ ...scope, user, time: null, listeners: new Set(), selections: new WeakMap() })
export const readWarning = shallowRef('')
export const readRetryAvailable = shallowRef(false)
const failed = new Set()
const unconfirmed = new Map()
export const hasUnconfirmedReads = () => unconfirmed.size > 0
let invalidations = 0

export async function preloadReads(user) {
  startReadSession(user)
  if (!user) return
  const session = readSession, stamp = invalidations
  let timer
  const rows = await Promise.race([restoreReads(user), new Promise(resolve => { timer = setTimeout(resolve, 200) })])
  clearTimeout(timer)
  if (!rows || session !== readSession || stamp !== invalidations) return
  for (const { path, data, time } of rows) {
    const scope = readScope(path)
    if (!scope?.persistent || !data || typeof data !== 'object') continue
    const key = keyFor(user, scope)
    if (!entries.has(key)) entries.set(key, { ...createEntry(scope, user), data, time, restored: true })
  }
}

export function clearAllReadCache() {
  readSession++
  entries.clear()
  failed.clear()
  readRetryAvailable.value = false
  unconfirmed.clear()
  readWarning.value = ''
  return endReadSession()
}

export function readScope(path) {
  const separator = path.indexOf('?')
  const pathname = separator < 0 ? path : path.slice(0, separator)
  const summary = /^\/v1\/accounts\/([A-Za-z0-9_-]+)\/today-summary$/.exec(pathname)
  const daily = /^\/v1\/operator\/training-plans\/[^/]+\/daily-tasks$/.test(pathname)
  const domain = summary ? 'today-summary' : daily ? 'training-daily' : resources.get(pathname) || displayResources.get(pathname)
  if (!domain) return null
  const params = new URLSearchParams(separator < 0 ? '' : path.slice(separator + 1))
  const account = summary?.[1] || params.get('account_id') || ''
  if (!account && domain !== 'accounts' && domain !== 'calendar' && !['today-preferences', 'notice'].includes(domain)) return null
  params.sort()
  const range = { calendar: 8, 'private-calendar': 7, subscriptions: 90 }[domain]
  const persistent = !/\/(growth-targets|reserve-workspace)$/.test(pathname) &&
    [...params.keys()].every(key => ['account_id', 'entity_type', 'game', 'from', 'to', 'day', 'date'].includes(key)) &&
    (!range || Date.parse(params.get('to')) - Date.parse(params.get('from')) === range * 86400000)
  return { domain, account, persistent, displayOnly: daily || displayResources.has(pathname), path: pathname + (params.size ? '?' + params : '') }
}

export function invalidateReads(user, account, domains) {
  invalidations++
  function matches(entry) {
    if ((user && entry.user !== user) || (account && entry.account && entry.account !== account)) return false
    if (entry.domain === 'today-summary' && (domains?.includes('operator') || domains?.includes('star'))) return true
    if (entry.domain === 'daily' && domains?.includes('inventory')) return true
    if (entry.domain === 'training-daily' && domains?.includes('operator')) return true
    return !domains || domains.includes(entry.domain)
  }
  for (const [key, entry] of entries) {
    if (matches(entry)) {
      entries.delete(key)
      forgetFailure(entry)
    }
  }
  return deleteReads(matches)
}

export function invalidateWrite(path, body, user) {
  const [pathname, query] = path.split('?')
  if (/(?:\/preview|-preview|\/panel\/current)$/.test(pathname)) return
  if (pathname === '/v1/inventory/mailbox-reserve/sync' || pathname === '/v1/inventory/reward-screenshots/diagnostics') return
  const account = new URLSearchParams(query).get('account_id') || body?.account_id
  if (/^\/v1\/accounts(?:\/[^/]+)?$/.test(pathname)) {
    invalidateReads(user, pathname.split('/')[3], null)
  } else if (pathname.startsWith('/v1/activity-calendar/subscriptions/')) {
    invalidateReads(user, account, ['subscriptions'])
  } else if (pathname.startsWith('/v1/redeem-codes/')) {
    invalidateReads(user, account, ['redeem'])
  } else if (pathname === '/hub/ledger/purchases') {
    invalidateReads(user, account, ['purchases'])
  } else if (pathname.startsWith('/v1/inventory/mailbox-reserve')) {
    invalidateReads(user, account, pathname.endsWith('/claim') ? ['mailbox', 'inventory'] : ['mailbox', 'daily'])
  } else if (resources.get(pathname) === 'today-preferences') {
    invalidateReads(user, null, ['today-preferences'])
  } else if (pathname.startsWith('/v1/admin/activity-calendar')) {
    invalidateReads(null, null, ['calendar'])
  } else if (pathname.startsWith('/v1/activity-calendar/private-items')) {
    invalidateReads(user, account, ['private-calendar'])
  } else if (/^\/(?:v1|open-api)\/inventory(?:\/|$)/.test(pathname)) {
    invalidateReads(user, account, ['inventory'])
  } else if (pathname.startsWith('/v1/operator/')) {
    const changesInventory = pathname === '/v1/operator/import' || /\/(?:upgrades|resets|training-plans)\//.test(pathname)
    invalidateReads(user, account, changesInventory ? ['operator', 'inventory'] : ['operator'])
  } else if (/^\/v1\/star(?:-state|-loadout(?:-presets)?)?\//.test(pathname)) {
    invalidateReads(user, account, ['star', 'inventory'])
  } else if (pathname.startsWith('/v1/admin/recruitment-catalog')) {
    invalidateReads(null, null, ['calendar'])
  }
}

export function cloneResult(value) {
  if (value === undefined) return undefined
  try {
    if (typeof structuredClone === 'function') return structuredClone(value)
  } catch { /* Fall back for non-cloneable values from a caller. */ }
  return JSON.parse(JSON.stringify(value))
}

export function peekCachedRead(path, user, { allowStale = false } = {}) {
  const scope = readScope(path)
  if (!scope || !user) return undefined
  const entry = entries.get(keyFor(user, scope))
  if (entry?.restored || entry?.time == null || (!allowStale && Date.now() - entry.time >= STALE_MS)) return undefined
  return cloneResult(entry.data)
}

export function cachedDisplay(path, user, fetchData, onRevalidated) {
  const session = readSession
  if (!user || !onRevalidated) return fetchData()
  return cachedRead(readScope(path), user, fetchData, () => {
    if (session !== readSession) throw new Error('登录身份已变化，请重新读取。')
  }, { onRevalidated })
}

export function hasRestoredRead(user, domain, account) {
  return [...entries.values()].some(entry => entry.restored && entry.user === user &&
    entry.domain === domain && (!account || entry.account === account))
}

function notify(entry) {
  for (const listener of entry.listeners) {
    try { listener() } catch (error) { console.error('读取缓存更新处理失败', error) }
  }
}

// Cache a small derived value alongside its source (e.g. the dashboard count).
function resultFor(entry, select) {
  if (!select) return cloneResult(entry.data)
  if (!entry.selections.has(select)) entry.selections.set(select, select(cloneResult(entry.data)))
  return cloneResult(entry.selections.get(select))
}

function forgetFailure(entry) {
  if (failed.delete(entry) && !failed.size) {
    readRetryAvailable.value = false
    readWarning.value = ''
  }
}

export function retryReads() {
  for (const entry of failed) void entry.retry().catch(() => {})
}

// Only wait for snapshots actually used by the view. A changed value invalidates
// the click's captured arguments; let the player check the updated values first.
export async function confirmDisplayedReads(account, domains = [], silent = false) {
  const session = readSession
  const reads = [...unconfirmed.values()].filter(entry =>
    (!entry.account || entry.account === account) && (entry.domain === 'accounts' || domains.includes(entry.domain)))
  try {
    await Promise.all(reads.map(entry => entry.pending || entry.retry()))
    if (session !== readSession) return false
    if (reads.some(entry => entry.changed || entry.restored)) {
      if (!silent) readWarning.value = '内容已更新，请核对后再操作'
      return false
    }
    return true
  } catch {
    if (!silent && session === readSession) readWarning.value = '暂未更新，显示的是上次内容'
    return false
  }
}

function previousRange(scope, user) {
  if (!scope.persistent || !['calendar', 'private-calendar', 'subscriptions'].includes(scope.domain)) return
  const withoutDates = path => path.replace(/(from|to)=\d{4}-\d{2}-\d{2}/g, '$1=')
  const range = withoutDates(scope.path)
  if (range === scope.path) return
  let latest
  for (const entry of entries.values()) {
    if (entry.restored && entry.user === user && entry.domain === scope.domain &&
        entry.account === scope.account && withoutDates(entry.path) === range && (!latest || entry.time > latest.time)) latest = entry
  }
  return latest
}

export async function cachedRead(scope, user, fetchData, assertCurrent, { onRevalidated, force, joinPending, select }) {
  const key = keyFor(user, scope)
  assertCurrent()
  const previous = entries.get(key)
  const previousDisplay = previous?.displayed || previous?.restored
  if (force && !(joinPending && previous?.pending)) {
    forgetFailure(previous)
    entries.delete(key)
  }
  for (;;) {
    assertCurrent()
    let entry = entries.get(key)
    const now = Date.now()
    if (!entry) {
      for (const [oldKey, old] of entries) {
        if (!old.pending && !old.restored && now - old.time >= STALE_MS) entries.delete(oldKey)
      }
      entry = createEntry(scope, user)
      const range = !force && onRevalidated && previousRange(scope, user)
      if (range) Object.assign(entry, { data: range.data, time: range.time, restored: true })
      entries.set(key, entry)
    }
    const age = now - entry.time
    const waitForPending = force && joinPending && entry.pending
    const fresh = !waitForPending && !entry.restored && entry.time !== null && age >= 0 && age < FRESH_MS
    if (onRevalidated || previousDisplay) {
      if (fresh && !entry.displayed && scope.persistent) void saveRead(entry)
      entry.displayed = true
    }
    if (fresh) return resultFor(entry, select)
    if (!entry.pending) {
      entry.pending = fetchData().then(data => {
        assertCurrent()
        if (entries.get(key) !== entry) {
          // A stale snapshot is already on screen. Its reader can now join the replacement read.
          notify(entry)
          return
        }
        if (data === null || typeof data !== 'object') throw new Error('服务器读取结果不完整，请重试。')
        const changed = entry.listeners.size && JSON.stringify(entry.data) !== JSON.stringify(data)
        entry.selections = new WeakMap()
        entry.data = data
        entry.time = Date.now()
        const displayed = unconfirmed.get(key)
        unconfirmed.delete(key)
        if (displayed && displayed !== entry) notify(displayed)
        entry.changed = changed
        entry.restored = false
        forgetFailure(entry)
        if (scope.persistent && (entry.displayed || displayed)) void saveRead(entry)
        entry.retry = null
        if (changed) notify(entry)
      }).catch(error => {
        if (entries.get(key) === entry) {
          const denied = [401, 403, 404].includes(error.status)
          if (denied) void deleteReads(row => row.user === user && row.path === scope.path)
          if (entry.time === null || denied) {
            entries.delete(key)
            forgetFailure(entry)
            notify(entry)
          } else if (entry.retry) {
            failed.add(entry)
            readRetryAvailable.value = true
            readWarning.value = '暂未更新，显示的是上次内容'
          }
        }
        throw error
      }).finally(() => { entry.pending = null; if (!failed.has(entry)) entry.listeners.clear() })
    }
    if (!waitForPending && onRevalidated && entry.time !== null && age >= 0 && age < (entry.restored ? SNAPSHOT_MAX_AGE : STALE_MS)) {
      entry.retry = () => cachedRead(scope, user, fetchData, assertCurrent, {})
      if (entry.restored) unconfirmed.set(key, entry)
      entry.listeners.add(onRevalidated)
      void entry.pending.catch(() => {})
      return resultFor(entry, select)
    }
    await entry.pending
    assertCurrent()
    // A write or SSE event retired the in-flight read. Join the newer generation.
    if (entries.get(key) === entry) return resultFor(entry, select)
  }
}

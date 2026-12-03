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
const entries = new Map()
const FRESH_MS = 30_000
const STALE_MS = 180_000
export let readSession = 0

export function clearAllReadCache() {
  readSession++
  entries.clear()
}

export function readScope(path) {
  const separator = path.indexOf('?')
  const pathname = separator < 0 ? path : path.slice(0, separator)
  const summary = /^\/v1\/accounts\/([A-Za-z0-9_-]+)\/today-summary$/.exec(pathname)
  const domain = summary ? 'today-summary' : resources.get(pathname)
  if (!domain) return null
  const params = new URLSearchParams(separator < 0 ? '' : path.slice(separator + 1))
  const account = summary?.[1] || params.get('account_id') || ''
  if (!account && domain !== 'accounts' && domain !== 'calendar' && domain !== 'today-preferences') return null
  params.sort()
  return { domain, account, path: pathname + (params.size ? '?' + params : '') }
}

export function invalidateReads(user, account, domains) {
  for (const [key, entry] of entries) {
    if ((user && entry.user !== user) || (account && entry.account && entry.account !== account)) continue
    const summaryChanged = entry.domain === 'today-summary' && (domains?.includes('operator') || domains?.includes('star'))
    if (!domains || domains.includes(entry.domain) || summaryChanged) entries.delete(key)
  }
}

export function invalidateWrite(path, body, user) {
  const [pathname, query] = path.split('?')
  if (/(?:\/preview|-preview|\/panel\/current)$/.test(pathname)) return
  // Mailbox settings and daily accrual affect reserve mail only. Claiming still invalidates stock below.
  if (pathname === '/v1/inventory/mailbox-reserve' || pathname === '/v1/inventory/mailbox-reserve/sync') return
  const account = new URLSearchParams(query).get('account_id') || body?.account_id
  if (/^\/v1\/accounts(?:\/[^/]+)?$/.test(pathname)) {
    invalidateReads(user, pathname.split('/')[3], null)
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
  const entry = entries.get(JSON.stringify([user, scope.account, scope.path]))
  if (entry?.time == null || (!allowStale && Date.now() - entry.time >= STALE_MS)) return undefined
  return cloneResult(entry.data)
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

export async function cachedRead(scope, user, fetchData, assertCurrent, { onRevalidated, force, joinPending, select }) {
  const key = JSON.stringify([user, scope.account, scope.path])
  assertCurrent()
  if (force && !(joinPending && entries.get(key)?.pending)) entries.delete(key)
  for (;;) {
    assertCurrent()
    let entry = entries.get(key)
    const now = Date.now()
    if (!entry) {
      for (const [oldKey, old] of entries) {
        if (!old.pending && now - old.time >= STALE_MS) entries.delete(oldKey)
      }
      entry = { ...scope, user, time: null, listeners: new Set(), selections: new WeakMap() }
      entries.set(key, entry)
    }
    const age = now - entry.time
    const waitForPending = force && joinPending && entry.pending
    if (!waitForPending && entry.time !== null && age >= 0 && age < FRESH_MS) return resultFor(entry, select)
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
        if (changed) notify(entry)
      }).catch(error => {
        if (entries.get(key) === entry && (entry.time === null || [401, 403, 404].includes(error.status))) {
          entries.delete(key)
          notify(entry)
        }
        throw error
      }).finally(() => { entry.pending = null; entry.listeners.clear() })
    }
    if (!waitForPending && onRevalidated && entry.time !== null && age >= 0 && age < STALE_MS) {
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

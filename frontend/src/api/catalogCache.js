import { cloneData } from '../utils/browserPolyfills.js'
import { request } from './request.js'

const prefix = 'yh:catalog:v1:' + (import.meta.env?.VITE_API_BASE || '') + ':'
const memory = new Map()
const revisions = new Map()
const subscriptions = new Map()
const ttl = 300_000
const staleLimit = 86_400_000

export function subscribeCatalog(key, listener) {
  let group = subscriptions.get(key)
  if (!group) {
    group = { listeners: new Set(), previous: memory.get(key)?.data }
    subscriptions.set(key, group)
  }
  group.listeners.add(listener)
  return () => {
    group.listeners.delete(listener)
    if (!group.listeners.size && subscriptions.get(key) === group) subscriptions.delete(key)
  }
}

function publish(key, data) {
  const group = subscriptions.get(key)
  if (!group) return
  const previous = group.previous
  group.previous = data
  if (!previous || JSON.stringify(previous) === JSON.stringify(data)) return
  for (const listener of [...group.listeners]) {
    if (!group.listeners.has(listener)) continue
    try { listener(cloneData(data)) } catch (error) { console.error('目录更新处理失败', error) }
  }
}

function stored(key) {
  try { return localStorage.getItem(prefix + key) } catch { return null }
}

function persist(key, value) {
  try {
    if (value === null) localStorage.removeItem(prefix + key)
    else localStorage.setItem(prefix + key, value)
    return true
  } catch { return false }
}

function revision(key) {
  return revisions.get(key) || stored(key + ':revision') || ''
}

export function catalogPath(key, path, stamp = revision(key)) {
  return stamp ? path + (path.includes('?') ? '&' : '?') + '_rev=' + encodeURIComponent(stamp) : path
}

export function invalidateCatalogs(...keys) {
  const stamp = Date.now().toString(36) + '-' + Math.random().toString(36).slice(2)
  for (const key of keys) {
    memory.delete(key)
    if (persist(key + ':revision', stamp)) revisions.delete(key)
    else revisions.set(key, stamp)
    persist(key, null)
  }
}

function restore(key, stamp, field) {
  try {
    const entry = JSON.parse(stored(key))
    if (entry?.stamp === stamp && Number.isFinite(entry.time) && Array.isArray(entry.data?.[field])) return entry
  } catch { /* Discard incompatible or malformed snapshots. */ }
  return { stamp, time: 0, data: null }
}

export async function readCatalog(key, path, field, { waitForFresh = false } = {}) {
  const stamp = revision(key)
  let entry = memory.get(key)
  if (!entry || entry.stamp !== stamp) {
    entry = restore(key, stamp, field)
    memory.set(key, entry)
  }
  const group = subscriptions.get(key)
  if (group && !group.previous) group.previous = entry.data
  const age = Date.now() - entry.time
  if (entry.data && age >= 0 && age < ttl) return cloneData(entry.data)
  if (!entry.pending) {
    entry.pending = request(catalogPath(key, path, stamp)).then(data => {
      if (memory.get(key) !== entry || revision(key) !== stamp) return readCatalog(key, path, field, { waitForFresh: true })
      if (Array.isArray(data?.[field])) {
        entry.data = data
        entry.time = Date.now()
        persist(key, JSON.stringify({ stamp, time: entry.time, data }))
        publish(key, data)
      }
      return data
    }).finally(() => { entry.pending = null })
  }
  if (!waitForFresh && entry.data && age >= 0 && age < staleLimit) {
    void entry.pending.catch(() => {})
    return cloneData(entry.data)
  }
  return cloneData(await entry.pending)
}

export const recruitmentCatalogKeys = ['recruitment:如鸢', 'recruitment:代号鸢']

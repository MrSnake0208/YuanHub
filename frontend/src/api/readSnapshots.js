import { productVersion } from '../config/buildInfo.js'
import { API_BASE } from './base.js'

const VERSION = '1:' + productVersion
export const SNAPSHOT_MAX_AGE = 7 * 86400000
const MAX_BYTES = 16 * 1024 * 1024
const sessionKey = 'yh:read-session:' + API_BASE
const grantKey = 'yh:beta-grant:' + API_BASE
let session
let opening

function database() {
  if (!opening) opening = new Promise((resolve, reject) => {
    const request = indexedDB.open('yuanhub-read-snapshots', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('reads')
    request.onerror = request.onblocked = () => reject()
    request.onsuccess = () => {
      const db = request.result
      db.onversionchange = () => { db.close(); opening = null }
      resolve(db)
    }
  })
  return opening
}

function current(owner) {
  return owner && owner === session && localStorage.getItem(sessionKey) === owner.id
}

export function startReadSession(user, login = false) {
  session = null
  if (!user) return
  try {
    let id = !login && localStorage.getItem(sessionKey)
    if (!id || JSON.parse(id)[0] !== user) {
      id = JSON.stringify([user, Date.now(), Math.random()])
      localStorage.setItem(sessionKey, id)
    }
    session = { user, id }
  } catch { /* Storage is optional. */ }
}

export function rememberedAccess(user) {
  try {
    if (user !== session?.user || !current(session)) return false
    const [id, time] = JSON.parse(localStorage.getItem(grantKey) || '[]')
    const age = Date.now() - time
    return id === session.id && age >= 0 && age < SNAPSHOT_MAX_AGE
  } catch { return false }
}

export function rememberAccess(user) {
  try {
    if (session?.user === user && current(session)) localStorage.setItem(grantKey, JSON.stringify([session.id, Date.now()]))
  } catch { /* Keep the normal route guard. */ }
}

// Keys carry the metadata so eviction and invalidation never deserialize other accounts' JSON.
async function transact(action) {
  try {
    const db = await database()
    await new Promise((resolve, reject) => {
      const tx = db.transaction('reads', 'readwrite')
      tx.oncomplete = resolve
      tx.onabort = reject
      const store = tx.objectStore('reads')
      const keys = store.getAllKeys()
      keys.onsuccess = () => {
        try {
          const now = Date.now()
          const rows = []
          for (const key of keys.result) {
            if (!Array.isArray(key)) { store.delete(key); continue }
            const [version, api, user, id, domain, account, path, time, size] = key
            if (version !== VERSION || typeof path !== 'string' || !Number.isSafeInteger(size) ||
                !Number.isSafeInteger(time) || time > now || now - time >= SNAPSHOT_MAX_AGE) store.delete(key)
            else rows.push({ key, api, user, id, domain, account, path, time, size })
          }
          action(store, rows)
        } catch { tx.abort() }
      }
    })
  } catch { /* A denied database or a full disk must never fail a read. */ }
}

export async function restoreReads(user) {
  const owner = session
  const result = []
  if (!owner || owner.user !== user) return result
  await transact((store, rows) => {
    if (!current(owner)) return
    for (const row of rows) {
      if (row.api !== API_BASE) continue
      if (row.id !== owner.id || row.user !== user) { store.delete(row.key); continue }
      const request = store.get(row.key)
      request.onsuccess = () => result.push({ ...row, data: request.result })
    }
  })
  try { return current(owner) ? result : [] } catch { return [] }
}

export function saveRead({ user, domain, account, path, time, data }) {
  const owner = session
  if (!owner || owner.user !== user) return
  return transact((store, rows) => {
    if (!current(owner)) return
    let bytes = 0
    for (const row of rows) {
      if (row.api === API_BASE && row.user === user && row.path === path) store.delete(row.key)
      else bytes += row.size
    }
    const json = JSON.stringify(data)
    if (/"(?:[a-z_]*token|password|secret|api_?key|share_?(?:code|url|link))"\s*:/i.test(json)) return
    const size = new Blob([path, json]).size
    if (size <= 2 * 1024 * 1024 && bytes + size <= MAX_BYTES) {
      store.put(data, [VERSION, API_BASE, user, owner.id, domain, account, path, time, size])
    }
  })
}

export function deleteReads(matches) {
  const owner = session
  if (!owner) return
  return transact((store, rows) => {
    for (const row of rows) {
      if (row.api === API_BASE && row.id === owner.id && matches(row)) store.delete(row.key)
    }
  })
}

export function endReadSession() {
  const removal = deleteReads(() => true)
  try {
    // Revoke synchronously, even if navigation interrupts the IndexedDB transaction.
    if (current(session)) {
      localStorage.removeItem(sessionKey)
      localStorage.removeItem(grantKey)
    }
  } catch { /* The database deletion still runs. */ }
  session = null
  return removal
}

export function onReadSessionRevoked(clear) {
  window.addEventListener('storage', event => {
    if (session && (event.key === sessionKey || event.key === null) && event.newValue !== session.id) clear()
  })
}

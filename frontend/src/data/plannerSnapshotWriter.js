import { isStorageQuotaError, writeWithCacheEviction } from './plannerCacheStorage.js'

const activeWriters = new WeakMap()
const clone = value => JSON.parse(JSON.stringify(value))
const stable = value => JSON.stringify(value, function (key, item) {
  return item && !Array.isArray(item) && typeof item === 'object'
    ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b))) : item
})
const conflict = () => Object.assign(new Error('云端已有其他修改。请导出未保存内容，或放弃本次修改并读取云端。'), { status: 409 })

function fingerprint(text) {
  // cyrb53 over the same canonical request body used for snapshot equality.
  let a = 0xdeadbeef, b = 0x41c6ce57
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i)
    a = Math.imul(a ^ code, 2654435761)
    b = Math.imul(b ^ code, 1597334677)
  }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909)
  b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909)
  return (4294967296 * (b & 0x1fffff) + (a >>> 0)).toString(36)
}

function storageErrorMessage(err) {
  if (isStorageQuotaError(err)) return '本机存储空间不足'
  if (['SecurityError', 'InvalidStateError', 'NS_ERROR_DOM_SECURITY_ERR'].includes(err?.name)) return '浏览器暂时无法访问本机存储'
  return null
}

// One sequential CAS writer per account + plan. Pending drafts survive navigation
// when local storage is available. Retry reconciles a potentially committed request.
export function createPlannerSnapshotWriter({ initial, read, write, body, storage, key, currentCacheKey, requireFullDraft = false, equals, sameVersion = (a, b) => a.revision === b.revision, isCurrent = () => true, onChange = () => {}, onSaved = () => {} }) {
  const owners = activeWriters.get(storage) || new Map()
  activeWriters.set(storage, owners)
  const owner = {}
  owners.set(key, owner)
  const active = () => owners.get(key) === owner && isCurrent()
  let base = clone(initial), pending = null, sent = null, error = null, running = null, latest = null, discarding = false
  let memoryOnly = false
  let persisted = storage.getItem(key)
  const restored = JSON.parse(persisted || 'null')
  const sentFingerprint = value => fingerprint(stable(body(value, 0)))
  if (restored) {
    pending = restored.pending
    sent = restored.sent
    if (sent && typeof sent === 'object' && !requireFullDraft) sent = sentFingerprint(sent)
    const version = restored.base || { revision: restored.revision,
      ...(Object.hasOwn(base, 'generation') && pending?.generation !== undefined ? { generation: pending.generation } : {}) }
    base = { ...base, ...version }
    error = new Error('发现上次未完成的保存，可重试恢复或读取云端。')
  }
  function state() {
    let visibleError = error
    if (error) {
      const localMessage = storageErrorMessage(error)
      if (localMessage || (pending && memoryOnly)) {
        const warning = pending && memoryOnly ? ' 本机空间不足，未保存内容只保留在当前页面，请勿刷新或关闭' : ''
        visibleError = Object.assign(new Error((localMessage || error.message) + warning), { cause: error, status: error.status, code: error.code })
      }
    }
    return { base: clone(base), pending: pending && clone(pending), saving: Boolean(running), error: visibleError, latest, revision: base.revision }
  }
  function notify() { onChange(state()) }
  function assertOwner() {
    if (!active() || storage.getItem(key) !== persisted) throw conflict()
  }
  function persist() {
    assertOwner()
    if (pending) {
      const value = requireFullDraft ? JSON.stringify({ base, pending, sent, revision: base.revision })
        : JSON.stringify({ base: { revision: base.revision, generation: base.generation }, pending, sent })
      try {
        if (requireFullDraft) storage.setItem(key, value)
        else writeWithCacheEviction(storage, key, value, currentCacheKey, assertOwner)
        persisted = value
        memoryOnly = false
        return
      } catch (err) {
        if (requireFullDraft || !isStorageQuotaError(err)) throw err
        assertOwner()
      }
    }
    storage.removeItem(key)
    persisted = null
    memoryOnly = Boolean(pending)
  }
  function same(a, b) { return equals ? equals(a, b) : stable(body(a, 0)) === stable(body(b, 0)) }
  async function drain() {
    while (pending && !error && active()) {
      const draft = pending
      try {
        sent = requireFullDraft ? draft : sentFingerprint(draft)
        persist()
        const saved = await write(body(draft, base.revision))
        assertOwner()
        base = clone(saved)
        sent = null
        if (pending === draft) pending = null
        persist()
        onSaved(saved, Boolean(pending))
      } catch (err) { error = err; try { persist() } catch (_) {} }
      notify()
    }
    return !pending
  }
  function start() {
    if (running) return running
    // Assign before drain callbacks so a synchronous storage failure is observable.
    running = Promise.resolve().then(drain).finally(() => { running = null; notify() })
    notify()
    return running
  }
  return {
    state, isActive: active,
    async save(value) {
      if (!active()) return false
      if (!pending && !running && same(value, base)) return false
      pending = clone(value)
      try { persist() } catch (err) { error = new Error('本机无法保留待保存内容：' + (storageErrorMessage(err) || err.message)); notify(); return false }
      // Keep later local commits even while an earlier request needs reconciliation.
      if (error || discarding) { notify(); return false }
      return start()
    },
    retry() {
      if (!active()) return Promise.resolve(false)
      if (running) return running
      running = Promise.resolve().then(async () => {
        try {
          assertOwner()
          latest = await read()
          assertOwner()
          if (sent && (requireFullDraft ? same(latest, sent) : sentFingerprint(latest) === sent)) {
            base = clone(latest)
            sent = null
            if (pending && same(latest, pending)) pending = null
          } else if (!sameVersion(latest, base)) throw conflict()
          error = null
          persist()
          if (!pending) { onSaved(base, false); return true }
          return drain()
        } catch (err) { error = err; return false }
      }).finally(() => { running = null; notify() })
      notify()
      return running
    },
    discard({ beforeDiscard = async () => {} } = {}) {
      if (!active()) return Promise.resolve(false)
      if (running) return running
      discarding = true
      const draft = pending
      const assertUnchanged = () => { assertOwner(); if (pending !== draft) throw conflict() }
      running = Promise.resolve().then(async () => {
        try {
          assertUnchanged()
          const remote = await read()
          assertUnchanged()
          // The caller may back up and hydrate its workspace. Failure must keep the draft.
          await beforeDiscard(clone(remote))
          assertUnchanged()
          storage.removeItem(key)
          persisted = null
          memoryOnly = false
          base = remote; pending = null; sent = null; error = null; latest = null
          onSaved(remote, false); return true
        } catch (err) { error = err; return false }
      }).finally(() => { discarding = false; running = null; notify() })
      notify()
      return running
    },
    async refresh() {
      if (running || pending) return false
      const remote = await read()
      // A write may have begun while GET was in flight.
      if (!active() || running || pending || remote.revision < base.revision) return false
      base = remote; onSaved(remote, false); notify(); return true
    },
    adopt(value) {
      if (!active() || running || pending || error) return false
      base = clone(value); sent = null; latest = null
      try { persist() } catch (err) { error = new Error('本机无法更新云端版本：' + (storageErrorMessage(err) || err.message)); notify(); return false }
      onSaved(base, false); notify(); return true
    },
    stop() { if (owners.get(key) === owner) owners.delete(key) }
  }
}

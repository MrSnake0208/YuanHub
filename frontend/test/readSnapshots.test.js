import test from 'node:test'
import assert from 'node:assert/strict'
import { IDBFactory } from 'fake-indexeddb'
import { deferred } from '../test-support/factories.js'
import { rememberAccess, restoreReads, saveRead, startReadSession } from '../src/api/readSnapshots.js'

const user = 'reader-a'
const path = '/v1/inventory/current?account_id=one&entity_type=item'
const data = { count: 12 }
const noop = () => {}
const display = { onRevalidated: noop }

function storage(t) {
  const values = new Map()
  for (const [key, value] of Object.entries({
    indexedDB: new IDBFactory(),
    localStorage: {
      getItem: key => values.get(key) ?? null,
      setItem: (key, value) => values.set(key, value),
      removeItem: key => values.delete(key)
    }
  })) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { value, configurable: true })
    t.after(() => {
      if (original) Object.defineProperty(globalThis, key, original)
      else delete globalThis[key]
    })
  }
}

test('首屏快照仅供本人展示，重读、失效和退出沿用同一会话边界', async t => {
  storage(t)
  const cache = await import('../src/api/readCache.js')
  const scope = cache.readScope(path)
  const seed = async () => {
    startReadSession(user)
    await saveRead({ ...scope, user, time: Date.now(), data })
  }
  await seed()
  assert.equal((await restoreReads(user)).length, 1)
  assert.deepEqual(await restoreReads('reader-b'), [])
  assert.equal(cache.readScope('/v1/accounts/share'), null)
  assert.equal(cache.readScope('/v1/admin/overview'), null)

  await cache.preloadReads(user)
  const pending = deferred()
  const read = options => cache.cachedRead(scope, user, () => pending.promise, noop, options)
  assert.deepEqual(await read(display), data)
  assert.equal(cache.peekCachedRead(path, user), undefined)
  const editor = read({})
  const confirmation = cache.confirmDisplayedReads('one', ['inventory'])
  pending.resolve({ count: 13 })
  assert.deepEqual(await editor, { count: 13 })
  assert.equal(await confirmation, false)
  assert.equal((await restoreReads(user))[0].data.count, 13)

  cache.invalidateWrite('/v1/inventory/import', { account_id: 'one' }, user)
  assert.deepEqual(await restoreReads(user), [])
  await seed()
  const removal = cache.clearAllReadCache()
  await removal
  startReadSession(user)
  assert.deepEqual(await restoreReads(user), [])

  await seed()
  const [row] = await restoreReads(user)
  const db = await new Promise((resolve, reject) => {
    const request = indexedDB.open('yuanhub-read-snapshots')
    request.onerror = reject
    request.onsuccess = () => resolve(request.result)
  })
  const store = db.transaction('reads', 'readwrite').objectStore('reads')
  store.delete(row.key)
  store.put(data, ['previous', ...row.key.slice(1)])
  db.close()
  assert.deepEqual(await restoreReads(user), [])

  startReadSession('reader-b')
  await saveRead({ ...scope, user, time: Date.now(), data })
  assert.deepEqual(await restoreReads('reader-b'), [])
  await cache.clearAllReadCache()
})

test('资格暂时无法确认时仅允许展示，明确拒绝后停止使用上次资格', async t => {
  storage(t)
  const { createBetaStore } = await import('../src/store/beta.js')
  let status = 0
  const beta = createBetaStore({ getBetaMe: async () => {
    if (status === 200) return { campaign: {}, canUseBetaFeatures: false }
    throw Object.assign(new Error('读取失败'), { status })
  } })
  startReadSession(user)
  beta.setIdentity(user)
  await beta.refresh()
  assert.equal(beta.canDisplayRemembered(), false)
  rememberAccess(user)
  for (status of [0, 408, 503, 429]) {
    await beta.refresh({ force: true })
    assert.equal(beta.canDisplayRemembered(), true)
    assert.equal(beta.canUseBetaFeatures, false)
    await assert.rejects(beta.requireAccess())
  }
  for (status of [403, 401, 200]) {
    await beta.refresh({ force: true, manual: true })
    assert.equal(beta.canDisplayRemembered(), false)
  }
})

test('存储不可用时保留内存读取和服务端结果', async t => {
  storage(t)
  localStorage.getItem = () => { throw new Error('Storage denied') }
  const cache = await import('../src/api/readCache.js')
  await cache.preloadReads(user)
  const scope = cache.readScope(path)
  const fetch = async () => data
  assert.deepEqual(await cache.cachedRead(scope, user, fetch, noop, display), data)
  assert.deepEqual(cache.peekCachedRead(path, user), data)
  await cache.clearAllReadCache()
})

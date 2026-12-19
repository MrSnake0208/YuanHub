import test from 'node:test'
import assert from 'node:assert/strict'
import { effectScope, nextTick } from 'vue'
import { installBetaAccessFixture } from '../test-support/betaContractFixture.js'
import { deferred } from '../test-support/factories.js'
import { auth } from '../src/store/auth.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { clearAllReadCache } from '../src/api/readCache.js'
import { readOperatorFavorites, useOperatorFavorites } from '../src/composables/useOperatorFavorites.js'

installBetaAccessFixture()
const reply = data => Response.json({ status_code: 200, data })
const list = ids => reply({ account_id: 'a', agent_ids: ids })
const receipt = (agent_id, favorite) => reply({ account_id: 'a', agent_id, favorite })

function setup(t, fetch) {
  const scope = effectScope()
  const { accessToken, userInfo } = auth
  const previousAccount = activeAccount.id
  t.after(() => {
    scope.stop()
    activeAccount.id = previousAccount
    Object.assign(auth, { accessToken, userInfo })
    clearAllReadCache()
  })
  t.mock.method(globalThis, 'fetch', fetch)
  auth.accessToken = 'test-token'
  auth.userInfo = { id: 'test-owner' }
  activeAccount.id = 'a'
  return scope
}

test('拒绝错号、缺字段和无效 ID，重试不复用坏名单', async t => {
  const responses = [reply({ account_id: 'b', agent_ids: [] }), reply({ account_id: 'a' }), list([' ']), list([1]), list([])]
  setup(t, async () => responses.shift())
  for (let i = 0; i < 4; i++) await assert.rejects(readOperatorFavorites('a'), /读取结果不完整/)
  assert.deepEqual(await readOperatorFavorites('a'), new Set())
})

async function editor(t, save, ids = ['x']) {
  const scope = setup(t, async (url, options) => options.method === 'GET' ? list(ids) : save(url, options))
  let enabled = false
  const state = scope.run(() => useOperatorFavorites({ enabled: () => enabled, humanErr: error => error.message }))
  enabled = true
  await state.loadAgentFavorites()
  assert.deepEqual([...state.favoriteAgentIds.value], ['x'])
  return { scope, ...state }
}

test('并发点星按密探防重复，失败只恢复对应项，回执缺布尔值不确认取消', async t => {
  const removal = deferred(), calls = []
  const state = await editor(t, (url, options) => {
    calls.push([options.method, url])
    return options.method === 'DELETE' ? removal.promise : receipt('y', true)
  })
  const removing = state.toggleAgentFavorite({ id: 'x' })
  await state.toggleAgentFavorite({ id: 'x' })
  const adding = state.toggleAgentFavorite({ id: 'y' })
  assert.deepEqual([...state.favoriteAgentIds.value], ['y'])
  await adding
  assert.deepEqual([...state.favoriteBusyIds.value], ['x'])
  removal.resolve(receipt('x', undefined))
  await removing
  assert.deepEqual([...state.favoriteAgentIds.value].sort(), ['x', 'y'])
  assert.match(state.favoriteError.value, /未确认/)
  assert.equal(state.favoriteBusyIds.value.size, 0)
  assert.deepEqual(calls, [['DELETE', '/v1/inventory/agent-favorites/x?account_id=a'], ['PUT', '/v1/inventory/agent-favorites/y?account_id=a']])
})

test('跨页读取等待原页保存，卸载后的回执不再更新原页', async t => {
  const saving = deferred(), ids = ['x']
  const state = await editor(t, async () => {
    await saving.promise
    ids.push('y')
    return receipt('y', true)
  }, ids)
  const write = state.toggleAgentFavorite({ id: 'y' })
  state.scope.stop()
  const next = readOperatorFavorites('a')
  saving.resolve()
  await write
  assert.equal(state.favoriteAgentIds.value.size, 0)
  assert.deepEqual(await next, new Set(['x', 'y']))
  assert.equal(globalThis.fetch.mock.callCount(), 3)
})

test('A → B → A 后迟到的旧回执不能覆盖新星标或释放新请求的锁', async t => {
  const old = deferred(), started = deferred(), recent = deferred()
  const replies = [old, recent]
  const state = await editor(t, () => {
    started.resolve()
    return replies.shift().promise
  })
  const first = state.toggleAgentFavorite({ id: 'x' })
  await started.promise
  activeAccount.id = 'b'
  activeAccount.id = 'a'
  await nextTick()
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(state.favoriteLoaded.value, true)
  const second = state.toggleAgentFavorite({ id: 'x' })
  old.resolve(receipt('x', true))
  await first
  assert.equal(state.favoriteAgentIds.value.has('x'), false)
  assert.equal(state.favoriteBusyIds.value.has('x'), true)
  recent.resolve(receipt('x', false))
  await second
  assert.equal(state.favoriteBusyIds.value.size, 0)
})

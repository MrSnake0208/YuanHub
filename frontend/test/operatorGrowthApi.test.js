import { installBetaAccessFixture } from '../test-support/betaContractFixture.js'
installBetaAccessFixture()
import test from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { auth } from '../src/store/auth.js'
import { combatInputSignature } from '../src/utils/operatorCombatStats.js'
import {
  deleteOperatorHeartTarget,
  executeOperatorUpgrade,
  exportOperator,
  getOperatorAnnotations,
  getOperatorGrowthTargets,
  getOperatorHeartTargets,
  getOperatorOrganization,
  getOperatorReserveWorkspace,
  importOperator,
  patchOperatorCurrent,
  previewOperatorImport,
  previewOperatorUpgrade,
  putOperatorAnnotation,
  putOperatorGrowthTarget,
  putOperatorHeartTarget,
  putOperatorOrganization,
  putOperatorReserveWorkspace
} from '../src/api/operator.js'

function success(data) {
  return Promise.resolve(new Response(JSON.stringify({ status_code: 200, data: data }), {
    status: 200,
    headers: { 'Content-Type': 'application/json' }
  }))
}

test('培养储备只调用独立工作区端点，保留正文、账号编码及冲突回执', async t => {
  const calls = []
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    calls.push({ url: String(url), options })
    if (calls.length === 3) return new Response(JSON.stringify({ error: { code: 'reserve_workspace_revision_conflict', message: '请读回比较' } }), { status: 409, headers: { 'Content-Type': 'application/json' } })
    return success({ account_id: 'a b', revision: 1 })
  })
  const body = { schema_version: 1, expected_revision: 0, active_plan_id: null, plans: [] }
  const before = structuredClone(body)
  await getOperatorReserveWorkspace('a b')
  await putOperatorReserveWorkspace('a b', body)
  await assert.rejects(() => putOperatorReserveWorkspace('a b', body), error => error.status === 409 && error.code === 'reserve_workspace_revision_conflict')
  assert.equal(calls.length, 3)
  calls.forEach(call => assert.match(call.url, /\/v1\/operator\/reserve-workspace\?account_id=a\+b$/))
  assert.equal(calls[1].options.method, 'PUT')
  assert.deepEqual(JSON.parse(calls[1].options.body), body)
  assert.deepEqual(body, before)
})

test('分类接口按当前子账号编码，独立发送快照和revision，不写状态接口', async t => {
  const calls = []
  t.mock.method(globalThis, 'fetch', async (url, options) => { calls.push({ url: String(url), options }); return success({ account_id: 'a b', revision: 1 }) })
  await getOperatorOrganization('a b')
  const body = { schema_version: 1, status_order: ['active', 'graduated', 'skip'], pinned_ids: [], tags: [], expected_revision: 0 }
  await putOperatorOrganization('a b', body)
  assert.equal(calls.length, 2)
  calls.forEach(call => assert.match(call.url, /\/v1\/operator\/organization\?account_id=a\+b$/))
  assert.equal(calls[1].options.method, 'PUT'); assert.deepEqual(JSON.parse(calls[1].options.body), body)
})

for (const cryptoAvailable of [true, false]) {
  test(`手动攻生保存将超长输入及观测签名压缩为摘要，不修改编辑草稿（Web Crypto：${cryptoAvailable}）`, async function (t) {
    if (!cryptoAvailable) t.mock.getter(globalThis, 'crypto', () => ({}))
    const calls = []
    t.mock.method(globalThis, 'fetch', async (url, options) => {
      const body = JSON.parse(options.body)
      calls.push({ url: String(url), options, body })
      return success({ revision: 2, combat_stats: body.combat_stats })
    })
    const input = {
      operatorName: '程普', level: 50, elite: 7, starLevel: 11,
      huaji: { owned: true, stage: 11, awakened: null },
      stones: Object.fromEntries(['main1', 'main2', 'main3', 'assist1', 'assist2', 'assist3'].map(type => [type, { name: '', level: 0 }])),
      oddities: { attack: { current: 0 }, hp: { current: 0 }, special: { current: 0 } }
    }
    for (const values of [input, { ...input, huaji: { ...input.huaji, stage: 12 }, oddities: { ...input.oddities, attack: { current: 100 } } }]) {
      const signature = combatInputSignature(values)
      assert.ok(signature.length > 256)
      const patch = {
        expected_revision: 1, reason: 'manual_correction', level: 50, elite: 7, huaji: values.huaji,
        combat_stats: {
          manual_attack: 1985, manual_hp: 8461, source: 'manual',
          combat_input_signature: signature,
          observed_inputs: {
            level: 50, elite: 7, star_level: 11, huaji: values.huaji,
            oddities_signature: signature,
            equipped_star_stones_signature: signature + ':stones'
          }
        }
      }
      const before = structuredClone(patch)
      const result = await patchOperatorCurrent({ accountId: 'acc one', operatorId: 'char/1', game: '如鸢', patch })
      const { url, options, body } = calls.at(-1)
      assert.match(url, /\/v1\/operator\/current\/char%2F1\?account_id=acc\+one&game=/)
      assert.equal(options.method, 'PATCH')
      const digest = value => 'sha256:' + createHash('sha256').update(value).digest('hex')
      assert.deepEqual(body, {
        ...patch,
        combat_stats: {
          ...patch.combat_stats,
          combat_input_signature: digest(signature),
          observed_inputs: {
            ...patch.combat_stats.observed_inputs,
            oddities_signature: digest(signature),
            equipped_star_stones_signature: digest(signature + ':stones')
          }
        }
      })
      assert.equal(body.combat_stats.combat_input_signature.length, 71)
      assert.deepEqual(result.combat_stats, body.combat_stats)
      assert.deepEqual(patch, before)
    }
    assert.notEqual(calls[0].body.combat_stats.combat_input_signature, calls[1].body.combat_stats.combat_input_signature)
  })
}

test('单卡保存计算长签名期间切换用户，不能用新身份发出 PATCH', async t => {
  const { accessToken, userInfo } = auth
  t.after(() => Object.assign(auth, { accessToken, userInfo }))
  const fetch = t.mock.method(globalThis, 'fetch', () => success({ revision: 2 }))
  auth.accessToken = 'token-a'
  auth.userInfo = { id: 'user-a' }
  const pending = patchOperatorCurrent({
    accountId: 'acc', operatorId: 'op', game: '如鸢',
    patch: { expected_revision: 1, combat_stats: { combat_input_signature: 'x'.repeat(257) } }
  })
  auth.accessToken = 'token-b'
  auth.userInfo = { id: 'user-b' }
  await assert.rejects(pending, { status: 401, code: 'request_identity_changed' })
  assert.equal(fetch.mock.callCount(), 0)
})

test('短签名、清空及不含战斗属性的 PATCH 保持原有语义', async function (t) {
  const bodies = []
  t.mock.method(globalThis, 'fetch', async (_url, options) => {
    bodies.push(JSON.parse(options.body))
    return success({ revision: 2 })
  })
  for (const stats of [undefined, null, {}, {
    combat_input_signature: 'x'.repeat(256),
    observed_inputs: { oddities_signature: 'sha256:existing', equipped_star_stones_signature: 'legacy' }
  }, { combat_input_signature: null, observed_inputs: null }, { combat_input_signature: '' }]) {
    const patch = { expected_revision: 1, reason: 'manual_correction', huaji: { awakened: true } }
    if (stats !== undefined) patch.combat_stats = stats
    await patchOperatorCurrent({ accountId: 'acc', operatorId: 'op', game: '如鸢', patch })
    assert.deepEqual(bodies.at(-1), patch)
  }
})

test('观测签名也单独遵守 256 字符边界，摘要失败时不发出保存请求', async function (t) {
  const calls = []
  t.mock.method(globalThis, 'fetch', async (_url, options) => {
    calls.push(JSON.parse(options.body))
    return success({ revision: 2 })
  })
  const signature = '中'.repeat(257)
  const patch = { combat_stats: { observed_inputs: { oddities_signature: signature } } }
  await patchOperatorCurrent({ accountId: 'acc', operatorId: 'op', game: '如鸢', patch })
  assert.deepEqual(calls[0], {
    combat_stats: { observed_inputs: { oddities_signature: 'sha256:' + createHash('sha256').update(signature).digest('hex') } }
  })
  t.mock.method(globalThis.crypto.subtle, 'digest', async () => { throw new Error('digest failed') })
  await assert.rejects(patchOperatorCurrent({ accountId: 'acc', operatorId: 'op', patch }), /digest failed/)
  assert.equal(calls.length, 1)
  assert.equal(patch.combat_stats.observed_inputs.oddities_signature, signature)
})

test('密探主观数据与快捷提升 API 使用后端约定的路径、字段和幂等头', async function () {
  const originalFetch = globalThis.fetch
  const calls = []
  globalThis.fetch = async function (url, options) {
    calls.push({ url: String(url), options: options || {} })
    if (String(url).includes('/export')) {
      return new Response(JSON.stringify({ format: 'myshare-operator-exchange', version: 3 }), {
        status: 200,
        headers: { 'Content-Type': 'application/json' }
      })
    }
    return success({ items: [] })
  }

  try {
    await getOperatorAnnotations('acc one')
    await putOperatorAnnotation({ accountId: 'acc one', operatorId: 'char/1', annotation: { growth_state: 'active', expected_revision: 2 } })
    await getOperatorGrowthTargets('acc one')
    await putOperatorGrowthTarget({ accountId: 'acc one', operatorId: 'char/1', target: { star_level: 31, expected_revision: 4 } })
    await previewOperatorUpgrade({ accountId: 'acc one', game: '如鸢', operatorId: 'char/1', dimension: 'level', target: 75, expectedOperatorRevision: 7, skipBreakthroughMaterials: true })
    await executeOperatorUpgrade({ accountId: 'acc one', game: '如鸢', operatorId: 'char/1', dimension: 'level', target: 75, expectedOperatorRevision: 7, expectedInventoryRevision: 42, previewToken: 'token', idempotencyKey: 'uuid', skipBreakthroughMaterials: true })
    await exportOperator({ accountId: 'acc one', version: 3 })
  } finally {
    globalThis.fetch = originalFetch
  }

  assert.match(calls[0].url, /\/v1\/operator\/annotations\?account_id=acc\+one$/)
  assert.match(calls[1].url, /\/v1\/operator\/annotations\/char%2F1\?account_id=acc\+one$/)
  assert.deepEqual(JSON.parse(calls[1].options.body), { growth_state: 'active', expected_revision: 2 })
  assert.match(calls[2].url, /\/v1\/operator\/growth-targets\?account_id=acc\+one$/)
  assert.deepEqual(JSON.parse(calls[3].options.body), { star_level: 31, expected_revision: 4 })
  assert.deepEqual(JSON.parse(calls[4].options.body), {
    account_id: 'acc one', game: '如鸢', operator_id: 'char/1', dimension: 'level', target: 75,
    expected_operator_revision: 7, skip_breakthrough_materials: true
  })
  assert.equal(calls[5].options.headers['Idempotency-Key'], 'uuid')
  assert.deepEqual(JSON.parse(calls[5].options.body), {
    account_id: 'acc one', game: '如鸢', operator_id: 'char/1', dimension: 'level', target: 75,
    expected_operator_revision: 7, expected_inventory_revision: 42, preview_token: 'token',
    skip_breakthrough_materials: true
  })
  assert.match(calls[6].url, /\/v1\/operator\/export\?account_id=acc\+one&version=3$/)
})

test('旧备份和旧状态交由服务端兼容处理，三态和仅备注仍可保存', async function () {
  const originalFetch = globalThis.fetch
  const calls = []
  globalThis.fetch = async function (url, options) {
    calls.push({ url: String(url), options })
    return success({ items: [{ operator_id: 'd', growth_state: 'discarded' }] })
  }
  const document = {
    format: 'myshare-operator-exchange', version: 3,
    records: [{ record_type: 'operator_annotation_snapshot', entries: [{ operator_id: 'd', growth_state: 'discarded' }] }]
  }
  try {
    const wrapped = { document, account_mapping: { local: 'a' } }
    const legacy = { growth_state: 'discarded', expected_revision: 0 }
    await putOperatorAnnotation({ accountId: 'a', operatorId: 'd', annotation: legacy })
    await importOperator(document)
    await importOperator(wrapped)
    await previewOperatorImport(wrapped)
    assert.deepEqual(calls.map(call => JSON.parse(call.options.body)), [
      legacy, document, wrapped, wrapped
    ])
    const read = await getOperatorAnnotations('a')
    assert.equal(read.items[0].growth_state, 'discarded')
    for (const state of ['active', 'graduated', 'skip']) {
      await putOperatorAnnotation({ accountId: 'a', operatorId: 'd', annotation: { growth_state: state, expected_revision: 1 } })
    }
    await putOperatorAnnotation({ accountId: 'a', operatorId: 'd', annotation: { note: '保留状态', expected_revision: 2 } })
    assert.deepEqual(calls.slice(5, 8).map(call => JSON.parse(call.options.body).growth_state), ['active', 'graduated', 'skip'])
    assert.deepEqual(JSON.parse(calls[8].options.body), { note: '保留状态', expected_revision: 2 })
    const oldDocument = { ...document, records: [{ entries: [{ operator_id: 'd', growth_state: 'skip' }] }] }
    await previewOperatorImport({ document: oldDocument })
    await importOperator({ document: oldDocument })
    await importOperator({ format: 'myshare-operator-exchange', version: 2, records: [{ entries: [{ id: 'd', level: 90 }] }] })
    assert.equal(calls.length, 12)
  } finally {
    globalThis.fetch = originalFetch
  }
})

test('心纸目标走独立端点，带账号编码与 expected_revision，正文原样转发', async function (t) {
  const calls = []
  t.mock.method(globalThis, 'fetch', async (url, options) => {
    calls.push({ url: String(url), options })
    return success({ account_id: 'a b', items: [] })
  })
  const body = { target_stage: 19, awakening: false, expected_revision: 0 }
  const before = structuredClone(body)
  await getOperatorHeartTargets('a b')
  await putOperatorHeartTarget({ accountId: 'a b', operatorId: 'char/1', target: body })
  await deleteOperatorHeartTarget({ accountId: 'a b', operatorId: 'char/1', expectedRevision: 2 })
  assert.equal(calls.length, 3)
  assert.match(calls[0].url, /\/v1\/operator\/heart-targets\?account_id=a\+b$/)
  assert.equal(calls[0].options.method, 'GET')
  assert.match(calls[1].url, /\/v1\/operator\/heart-targets\/char%2F1\?account_id=a\+b$/)
  assert.equal(calls[1].options.method, 'PUT')
  assert.deepEqual(JSON.parse(calls[1].options.body), body)
  assert.match(calls[2].url, /\/v1\/operator\/heart-targets\/char%2F1\?account_id=a\+b&expected_revision=2$/)
  assert.equal(calls[2].options.method, 'DELETE')
  assert.deepEqual(body, before)
  await deleteOperatorHeartTarget({ accountId: 'a b', operatorId: 'char/1' })
  assert.match(calls[3].url, /expected_revision=0$/)
})

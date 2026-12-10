import test from 'node:test'
import assert from 'node:assert/strict'
import { invalidateCatalogs } from '../src/api/catalogCache.js'
import { getOperator, operatorAgents, operatorIdByName, readOperatorCatalog } from '../src/store/operatorCatalog.js'

// 密探图鉴 store：本地目录兜底，后台条目按 id 覆盖。
function catalogResponse(operators) {
  return new Response(
    JSON.stringify({ status_code: 200, data: { format: 1, version: 1, catalog_version: 'example', operators } }),
    { status: 200, headers: { 'Content-Type': 'application/json' } }
  )
}

async function loadCatalog(t, operators) {
  invalidateCatalogs('operator')
  t.mock.method(globalThis, 'fetch', async () => catalogResponse(operators))
  await readOperatorCatalog()
}

test('后台条目按 id 覆盖静态条目', async function (t) {
  assert.equal(getOperator('char_001_yangxiu').name, '杨修')
  await loadCatalog(t, [{ id: 'char_001_yangxiu', name: '杨修（站务整理）', rarity: 5, prof: '火' }])
  const merged = getOperator('char_001_yangxiu')
  assert.equal(merged.name, '杨修（站务整理）')
  assert.equal(merged.prof, '火')
  // 只在后台出现的新密探进入列表，静态条目继续保留。
  await loadCatalog(t, [{ id: 'char_900_example', name: '示例密探', rarity: 4, prof: '风' }])
  assert.equal(getOperator('char_900_example').name, '示例密探')
  assert.equal(getOperator('char_002_jiaxu').name, '贾诩')
  assert.ok(operatorAgents.value.length > 1)
})

test('prof 与 sub_prof 的数组写法规范化为单值与数组', async function (t) {
  await loadCatalog(t, [{
    id: 'char_003_sunshangxiang',
    name: '孙尚香',
    rarity: 5,
    prof: ['火', '风'],
    sub_prof: ['诡道', '神纪']
  }])
  const entry = getOperator('char_003_sunshangxiang')
  assert.equal(entry.prof, '火')
  assert.deepEqual(entry.profs, ['火', '风'])
  assert.equal(entry.subProf, '诡道')
  assert.equal(entry.sub_prof, '诡道')
  assert.deepEqual(entry.subProfs, ['诡道', '神纪'])
  assert.equal(entry.rarity, 5)
})

test('后台缺属性时沿用静态值，rarity 缺失按三星兜底', async function (t) {
  await loadCatalog(t, [{ id: 'char_002_jiaxu', name: '贾诩（新）', rarity: 5 }])
  const entry = getOperator('char_002_jiaxu')
  assert.equal(entry.name, '贾诩（新）')
  assert.equal(entry.prof, '阴')
  assert.deepEqual(entry.profs, ['阴'])
  assert.equal(entry.subProf, '诡道')
  await loadCatalog(t, [{ id: 'char_901_example', name: '无稀有度' }])
  assert.equal(getOperator('char_901_example').rarity, 3)
})

test('operatorIdByName 遇到重名返回 undefined，唯一命中才反查', async function (t) {
  await loadCatalog(t, [
    { id: 'char_910_alpha', name: '无名氏', prof: '火' },
    { id: 'char_911_beta', name: '无名氏', prof: '火' },
    { id: 'char_912_gamma', name: '唯一名', prof: '风' }
  ])
  assert.equal(operatorIdByName('无名氏'), undefined)
  assert.equal(operatorIdByName('唯一名'), 'char_912_gamma')
  // 静态目录里的名字直接命中，不再被后台重名影响。
  assert.equal(operatorIdByName('杨修'), 'char_001_yangxiu')
  assert.equal(operatorIdByName('不存在的名字'), undefined)
})

test('portrait、portrait_sha256 与 avatar 原样保留', async function (t) {
  await loadCatalog(t, [{
    id: 'char_004_guojia',
    name: '郭嘉',
    rarity: 5,
    prof: '风',
    portrait: 'https://example.com/media/portrait/guojia.png',
    portrait_sha256: 'sha256-example',
    avatar: 'https://example.com/media/avatar/guojia.png'
  }])
  const entry = getOperator('char_004_guojia')
  assert.equal(entry.portrait, 'https://example.com/media/portrait/guojia.png')
  assert.equal(entry.portrait_sha256, 'sha256-example')
  assert.equal(entry.avatar, 'https://example.com/media/avatar/guojia.png')
})

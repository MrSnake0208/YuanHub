import test from 'node:test'
import assert from 'node:assert/strict'
import { buildManualStockSnapshot, nextManualSnapshotTime, preserveHiddenStockEntries } from '../src/data/inventory/manualStock.js'
import { MANUAL_ITEM_CATALOG } from '../src/data/inventory/manualItems.js'
import { ITEM_CATALOG } from '../src/data/inventory/catalog.js'
import { buildItemCategorySections } from '../src/data/inventory/itemSections.js'

test('手动养成道具在现有分类展示，完整盘点保留明确零值并跳过未填写项', () => {
  const entries = MANUAL_ITEM_CATALOG.map((item, index) => ({ ...item, count: [105, 0, ''][index] }))
  for (const snapshotScope of ['full', 'listed']) {
    const doc = buildManualStockSnapshot({ accountId: 'main', snapshotScope, entries })
    assert.deepEqual(doc.records[0].entries, [
      { id: 'chendengzhiying', name: '【陈登】之影', count: 105 },
      { id: 'shizimiaozhiying', name: '【史子眇】之影', count: 0 },
    ])
  }
  const section = buildItemCategorySections(ITEM_CATALOG).find(section => section.id === 'agent-development')
  assert.deepEqual(section.subsections.find(section => section.id === 'manual-development').entries.map(item => item.id),
    MANUAL_ITEM_CATALOG.map(item => item.id))
  assert.throws(() => buildManualStockSnapshot({ snapshotScope: 'listed', entries: [{ id: 'chuqiquegu', count: '' }] }), /listed/)
})

test('手动调整生成 item full stock_snapshot 并省略 0 值', function () {
  const doc = buildManualStockSnapshot({
    accountId: 'acc_main',
    catalogVersion: '2026-08-16',
    effectiveAt: '2026-08-18T08:00:00.000Z',
    recordId: 'yuanhub:manual:test',
    entries: [
      { id: 'zhuangjinboli', name: '装金玻璃', count: 15 },
      { id: 'liutaobingshu', name: '六韬兵书', count: 0 }
    ]
  })

  assert.equal(doc.format, 'myshare-inventory-exchange')
  assert.equal(doc.version, 2)
  assert.deepEqual(doc.producer, { platform: 'yuanhub', version: '1' })
  assert.equal(doc.records[0].snapshot_scope, 'full')
  assert.equal(doc.records[0].entity_type, 'item')
  assert.equal(Object.hasOwn(doc.records[0], 'stamina_cost'), false)
  assert.deepEqual(doc.records[0].entries, [{ id: 'zhuangjinboli', name: '装金玻璃', count: 15 }])
})

test('手动快照时间晚于现有 full 与 listed 基线', function () {
  const time = nextManualSnapshotTime(
    '2026-08-18T08:00:00.000Z',
    ['2026-08-18T09:00:00.000Z'],
    Date.parse('2026-08-18T07:00:00.000Z')
  )

  assert.equal(time, '2026-08-18T09:00:00.001Z')
})

test('密探手动调整生成 agent 快照且只保留库存字段', function () {
  const doc = buildManualStockSnapshot({
    accountId: 'acc_alt',
    entityType: 'agent',
    catalogVersion: '2026-08-18',
    effectiveAt: '2026-08-18T10:00:00.000Z',
    recordId: 'yuanhub:manual:agent',
    entries: [{
      id: 'char_102_jianyong',
      name: '简雍',
      count: '12',
      rarity: 5,
      prof: '阳',
      subProf: '神纪'
    }]
  })

  assert.equal(doc.records[0].entity_type, 'agent')
  assert.deepEqual(doc.records[0].entries, [{ id: 'char_102_jianyong', name: '简雍', count: 12 }])
})

test('手动快照拒绝未知实体类型', function () {
  assert.throws(function () {
    buildManualStockSnapshot({ entityType: 'operator', entries: [] })
  }, /entityType must be item or agent/)
})

test('手动保存时静默保留前端隐藏道具的库存', function () {
  const entries = preserveHiddenStockEntries(
    [{ id: 'liutaobingshu', name: '六韬兵书', count: 12 }],
    [{ id: 'zhuangjinboli', name: '装金玻璃', count: 15 }],
    ['zhuangjinboli']
  )

  assert.deepEqual(entries, [
    { id: 'liutaobingshu', name: '六韬兵书', count: 12 },
    { id: 'zhuangjinboli', name: '装金玻璃', count: 15 }
  ])
})

test('完整全零盘点保留有效快照，entries为空不代表没有录入', function () {
  const doc = buildManualStockSnapshot({ accountId: 'acc_zero', entityType: 'item', catalogVersion: '2026-10-04', effectiveAt: '2026-10-05T08:00:00Z', recordId: 'yuanhub:manual:zero', entries: [{ id: 'baijinbi', count: 0 }] })
  assert.equal(doc.records.length, 1)
  assert.equal(doc.records[0].record_type, 'stock_snapshot')
  assert.equal(doc.records[0].snapshot_scope, 'full')
  assert.deepEqual(doc.records[0].entries, [])
})

test('分类 listed 快照保留明确零值，不替代完整基准', function () {
  const doc = buildManualStockSnapshot({ accountId: 'acc_partial', snapshotScope: 'listed', entries: [
    { id: 'jizhi', count: 17 }, { id: 'mazi', count: 0 },
  ] })
  assert.equal(doc.records[0].snapshot_scope, 'listed')
  assert.deepEqual(doc.records[0].entries, [
    { id: 'jizhi', name: 'jizhi', count: 17 }, { id: 'mazi', name: 'mazi', count: 0 },
  ])
})

test('手动快照拒绝非法范围和空 listed 快照', function () {
  assert.throws(() => buildManualStockSnapshot({ snapshotScope: 'other', entries: [] }), /snapshotScope/)
  assert.throws(() => buildManualStockSnapshot({ snapshotScope: 'listed', entries: [] }), /listed/)
})

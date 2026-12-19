import assert from 'node:assert/strict'
import test from 'node:test'
import { classifyStockReceipt, validateCurrentStock } from '../src/components/inventory/stockReceipt.js'

test('盘点被接受或原单重试已存在都算保存成功', () => {
  assert.equal(classifyStockReceipt({ result: { accepted: 1, duplicates: 0 } }), 'success')
  assert.equal(classifyStockReceipt({ result: { accepted: 0, duplicates: 1 } }), 'success')
})

test('迟到快照优先判为未生效，即使回执同时计入接受或重复', () => {
  for (const result of [{ accepted: 1 }, { duplicates: 1 }, { accepted: 0, duplicates: 0 }]) {
    assert.equal(classifyStockReceipt({ result: { ...result, superseded: 1 } }), 'superseded')
  }
})

test('只有明确拒绝才解除待重试单据，冲突沿用拒绝处理', () => {
  for (const status of [400, 401, 403, 404, 409, 422]) {
    assert.equal(classifyStockReceipt({ error: { status } }), 'rejected')
  }
  for (const error of [new TypeError('Failed to fetch'), { status: 500 }]) {
    assert.equal(classifyStockReceipt({ error }), 'unknown')
  }
})

test('未收到有效保存结果时保留原单重试', () => {
  for (const result of [null, {}, { accepted: 0, duplicates: 0, superseded: 0 }]) {
    assert.equal(classifyStockReceipt({ result }), 'unknown')
  }
})

const current = data => validateCurrentStock({ data, accountId: 'acc-a', entityType: 'item' })
const fullBaseline = '2026-10-04T08:00:00Z'
const stock = {
  account_id: 'acc-a', entity_type: 'item', full_baseline_at: fullBaseline,
  entries: { baijinbi: { count: 100 }, zhuangjinboli: { count: 15 } },
}

test('当前库存可返回单个文档或单元素数组，空数组与已全量盘点的空库存保留不同基线', () => {
  for (const data of [stock, [stock]]) {
    assert.deepEqual(current(data), { kind: 'valid', entries: stock.entries, fullBaselineAt: fullBaseline })
  }
  assert.deepEqual(current([]), { kind: 'valid', entries: {}, fullBaselineAt: null })
  assert.deepEqual(current([{ ...stock, entries: {} }]), { kind: 'valid', entries: {}, fullBaselineAt: fullBaseline })
})

test('部分盘点保留列出项的零值和基线，不补齐未填写项或全量基线', () => {
  const entries = { chuqiquegu: { count: 0, listed_baseline_at: fullBaseline } }
  const partial = { account_id: 'acc-a', entity_type: 'item', entries }
  assert.deepEqual(current(partial), { kind: 'valid', entries, fullBaselineAt: undefined })
})

test('库存文档缺少账号或类型时无法确认归属', () => {
  for (const field of ['account_id', 'entity_type']) {
    const doc = { ...stock }
    delete doc[field]
    assert.equal(current(doc).kind, 'mismatch')
    assert.equal(current([{ ...stock, [field]: '' }]).kind, 'mismatch')
  }
})

test('非法库存响应、空文档和多文档不能当作空库存', () => {
  for (const data of [null, 'invalid', [null], [stock, stock]]) {
    assert.equal(current(data).kind, 'invalid-response')
  }
})

test('账号、类型不符或条目结构错误时拒绝当前库存', () => {
  for (const patch of [
    { account_id: 'acc-b' }, { entity_type: 'agent' }, { entries: null }, { entries: [] }, { entries: 'invalid' },
  ]) {
    assert.equal(current([{ ...stock, ...patch }]).kind, 'mismatch')
  }
})

test('任一库存数量缺失、为负或不是安全整数时拒绝整份响应', () => {
  for (const entry of [null, {}, { count: '0' }, { count: -1 }, { count: 0.5 }, { count: Number.MAX_SAFE_INTEGER + 1 }]) {
    assert.equal(current({ ...stock, entries: { ...stock.entries, jizhi: entry } }).kind, 'invalid-count')
  }
})

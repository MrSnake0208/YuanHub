import assert from 'node:assert/strict'
import test from 'node:test'
import { classifyDeductionReceipt, classifyRewardReceipt } from '../src/components/inventory/rewardReceipt.js'

const targetAccount = 'acc_demo'
const body = Object.freeze({
  account_id: targetAccount, operation_id: 'draw-1', action: 'use', ticket_id: 'jizhi', quantity: 2,
  occurred_at: '2026-09-14T15:42:56+08:00',
})
const deduction = {
  account_id: targetAccount, record_id: 'yuanhub:draw:draw-1', record_type: 'resource_delta',
  entries: [{ id: 'jizhi', count: -2 }], effective_at: '2026-09-14T07:42:56Z',
}
const document = { records: [{ record_id: 'yuanhub:reward:1' }] }
const reward = { accepted: 1, duplicates: 0, history_only: 0, superseded: 0 }

test('扣减超时后沿用原操作 ID，补录时间按同一时刻核对，现记不要求时间', () => {
  const error = new TypeError('Failed to fetch')
  assert.equal(classifyDeductionReceipt({ targetAccount, body, error }), 'retry-deduction')
  assert.equal(classifyDeductionReceipt({ targetAccount, body, response: deduction }), 'deducted')
  assert.equal(classifyDeductionReceipt({
    targetAccount, body: { ...body, occurred_at: undefined }, response: { ...deduction, effective_at: undefined },
  }), 'deducted')
})

test('账号、操作 ID、记录类型、鸡炙数量或补录时间不符时不能继续入账', () => {
  for (const patch of [
    { account_id: 'other' }, { record_id: 'yuanhub:draw:other' }, { record_type: 'reward_delta' },
    { entries: [] }, { entries: [null] }, { entries: [{ id: 'zhuyu', count: -2 }] },
    { entries: [{ id: 'jizhi', count: 2 }] }, { entries: [{ id: 'jizhi', count: -1 }] },
    { effective_at: '2026-09-14T07:42:57Z' }, { effective_at: undefined },
  ]) {
    const response = { ...deduction, ...patch }
    assert.equal(classifyDeductionReceipt({ targetAccount, body, response }), 'retry-deduction', JSON.stringify(patch))
  }
})

test('入账成功及原单重试返回重复都能完成，按接受与重复之和核对原单', () => {
  assert.equal(classifyRewardReceipt({ document, deducted: true, response: reward }), 'success')
  const duplicate = { ...reward, accepted: 0, duplicates: 1 }
  assert.equal(classifyRewardReceipt({ document, deducted: true, response: duplicate }), 'success')
  const batch = { records: [...document.records, { record_id: 'yuanhub:reward:2' }] }
  const mixed = { ...reward, duplicates: 1 }
  assert.equal(classifyRewardReceipt({ document: batch, deducted: true, response: mixed }), 'success')
  assert.equal(classifyRewardReceipt({ document: batch, deducted: true, response: reward }), 'retry-reward')
  assert.equal(classifyRewardReceipt({ document, deducted: true, response: mixed }), 'retry-reward')
})

test('未扣鸡炙也要核对整批奖励，少回或多回都保留原单', () => {
  const batch = { records: [...document.records, { record_id: 'yuanhub:reward:2' }] }
  const mixed = { ...reward, duplicates: 1 }
  assert.equal(classifyRewardReceipt({ document: batch, response: mixed }), 'success')
  assert.equal(classifyRewardReceipt({ document: batch, deducted: false, response: reward }), 'incomplete')
  assert.equal(classifyRewardReceipt({ document, response: mixed }), 'incomplete')
})

test('回执缺失或计数无效时保留原单，已扣减时只续办奖励', () => {
  for (const response of [
    null, { accepted: 1 }, { ...reward, accepted: '1' }, { ...reward, duplicates: -1 },
    { ...reward, history_only: 0.5 }, { ...reward, superseded: undefined },
  ]) {
    assert.equal(classifyRewardReceipt({ document, response }), 'incomplete')
    assert.equal(classifyRewardReceipt({ document, deducted: true, response }), 'retry-reward')
  }
})

test('扣减已确认后，入账明确拒绝或冲突时转为手动核对，401 仍只续办奖励', () => {
  for (const status of [400, 401, 403, 404, 409, 422]) {
    const error = { status }
    const expected = status === 409 ? 'conflict' : 'rejected'
    assert.equal(classifyDeductionReceipt({ targetAccount, body, error }), expected)
    assert.equal(classifyRewardReceipt({ document, error }), expected)
    assert.equal(classifyRewardReceipt({ document, deducted: true, error }), status === 401 ? 'retry-reward' : 'reward-rejected')
  }
})

test('网络和服务异常不能视为明确拒绝，入账续办只针对尚未完成的原单', () => {
  for (const error of [new TypeError('Failed to fetch'), { status: 500 }]) {
    assert.equal(classifyDeductionReceipt({ targetAccount, body, error }), 'retry-deduction')
    assert.equal(classifyRewardReceipt({ document, error }), 'unknown')
    assert.equal(classifyRewardReceipt({ document, deducted: true, error }), 'retry-reward')
    assert.equal(classifyRewardReceipt({ document: null, deducted: true, error }), 'unknown')
  }
})

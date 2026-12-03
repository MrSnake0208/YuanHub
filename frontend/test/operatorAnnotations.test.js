import test from 'node:test'
import assert from 'node:assert/strict'
import { reconcileOperatorAnnotations, operatorAnnotationStatus, operatorAnnotationApiState, operatorAnnotationStatusLabel, matchesOperatorStatus, OPERATOR_STATUS_OPTIONS } from '../src/utils/operatorAnnotations.js'

test('旧状态读取为养成中，编辑提供三种状态', () => {
  assert.deepEqual(OPERATOR_STATUS_OPTIONS.map(option => option.value), ['growing', 'graduated', 'inactive'])
  assert.equal(operatorAnnotationStatusLabel('discarded'), '养成中')
  assert.equal(operatorAnnotationApiState('discarded'), 'active')
  assert.equal(matchesOperatorStatus('discarded', 'growing'), true)
})

test('标注刷新不会让保存中的密探回到旧状态，也不会覆盖已保存的新修订', () => {
  const remote = {
    statuses: { first: 'growing', second: 'growing', third: 'graduated' },
    remarks: { first: '', second: '', third: '新备注' },
    revisions: { first: 1, second: 1, third: 3 },
  }
  const local = {
    statuses: { first: 'graduated', second: 'graduated', third: 'growing' },
    remarks: { first: '', second: '旧备注', third: '旧备注' },
    revisions: { first: 1, second: 2, third: 2 },
  }

  const pending = reconcileOperatorAnnotations(remote, local, new Set(['first']))
  assert.deepEqual(pending.statuses, { first: 'graduated', second: 'graduated', third: 'graduated' })
  assert.deepEqual(pending.remarks, { first: '', second: '旧备注', third: '新备注' })
  assert.deepEqual(pending.revisions, { first: 1, second: 2, third: 3 })

  const settled = reconcileOperatorAnnotations(remote, local, new Set())
  assert.deepEqual(settled.statuses, { first: 'growing', second: 'graduated', third: 'graduated' })

  const beforeFirstSave = reconcileOperatorAnnotations(
    { statuses: {}, remarks: {}, revisions: {} },
    { statuses: { first: 'graduated' }, remarks: {}, revisions: { first: 0 } },
    new Set(['first']),
  )
  assert.equal(beforeFirstSave.statuses.first, 'graduated')
})


test('三态双向映射，缺失默认，未知值保留并拒绝写入', () => {
  for (const [ui, api, label] of [
    ['growing', 'active', '养成中'], ['graduated', 'graduated', '已毕业'],
    ['inactive', 'skip', '养老中'],
  ]) {
    assert.equal(operatorAnnotationStatus(api), ui)
    assert.equal(operatorAnnotationApiState(ui), api)
    assert.equal(operatorAnnotationStatusLabel(api), label)
  }
  for (const missing of [undefined, null, '']) assert.equal(operatorAnnotationStatus(missing), 'growing')
  for (const unknown of ['future', '__proto__', 'constructor']) {
    assert.equal(operatorAnnotationStatus(unknown), unknown)
    assert.match(operatorAnnotationStatusLabel(unknown), /不支持/)
    assert.throws(() => operatorAnnotationApiState(unknown), /不支持/)
    assert.equal(matchesOperatorStatus(unknown, 'growing'), false)
    assert.equal(matchesOperatorStatus(unknown, 'all'), true)
  }
  assert.equal(matchesOperatorStatus('skip', 'inactive'), true)
})

test('本地状态参与保存中及较新revision保护', () => {
  const remote = { statuses: { op: 'growing' }, remarks: { op: '备注' }, revisions: { op: 1 } }
  const local = { statuses: { op: 'graduated' }, remarks: { op: '备注' }, revisions: { op: 2 } }
  assert.equal(reconcileOperatorAnnotations(remote, local, new Set()).statuses.op, 'graduated')
  assert.equal(reconcileOperatorAnnotations(remote, local, new Set(['op'])).statuses.op, 'graduated')
  remote.statuses.op = 'inactive'; remote.revisions.op = 3
  assert.equal(reconcileOperatorAnnotations(remote, local, new Set()).statuses.op, 'inactive')
})

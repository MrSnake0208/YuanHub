import test from 'node:test'
import assert from 'node:assert/strict'
import { calculateAwakeningRequirements, calculateStarRequirements } from '../src/data/operatorRequirements.js'
import {
  HEART_TARGET_MAX_STAGE,
  heartGapFor,
  heartTargetChoices,
  heartTargetFor,
  heartTargetStageLabel,
  nextStarStage,
  savedHeartTarget
} from '../src/data/operatorHeartGap.js'

// 心纸目标只读心纸统计自己保存的目标；这里只覆盖纯计算，不碰任何存储。
function huajiOperator(stage, { awakened = false, rarity = 5 } = {}) {
  return { id: 'char_001_yangxiu', name: '杨修', rarity, prof: '阳', huaji: { owned: true, stage, awakened } }
}

test('保存的心纸目标按 target_stage 解析，越界与非整数视为未设置', function () {
  assert.deepEqual(savedHeartTarget({ target_stage: 13, awakening: false }), { stage: 13, awakened: false })
  assert.deepEqual(savedHeartTarget({ targetStage: 19, awakening: true }), { stage: 19, awakened: true })
  assert.deepEqual(savedHeartTarget({ target_stage: HEART_TARGET_MAX_STAGE }), { stage: 25, awakened: false })
  for (const saved of [null, undefined, {}, { target_stage: 0 }, { target_stage: 26 }, { target_stage: '13.5' }, { target_stage: null }]) {
    assert.equal(savedHeartTarget(saved), null)
  }
})

test('未设置目标时回落到下一整星，已达成目标同样回落到下一整星', function () {
  assert.equal(nextStarStage(7, 25), 13)
  const unset = heartTargetFor(huajiOperator(7), null)
  assert.equal(unset.state, 'ok')
  assert.equal(unset.target, 13)
  assert.equal(unset.defaulted, true)
  assert.equal(unset.awakening, false)

  // 已达成（目标阶段不高于当前阶段）的目标不再作为差额目标。
  const reached = heartTargetFor(huajiOperator(7), { target_stage: 7 })
  assert.equal(reached.target, 13)
  assert.equal(reached.defaulted, true)

  // 未达成的保存目标照用，不再回落到整星。
  const saved = heartTargetFor(huajiOperator(7), { target_stage: 19 })
  assert.equal(saved.target, 19)
  assert.equal(saved.defaulted, false)
})

test('满阶可觉醒时默认觉醒，满阶不可觉醒时为已满', function () {
  const awakenable = heartTargetFor(huajiOperator(25), null)
  assert.equal(awakenable.state, 'ok')
  assert.equal(awakenable.target, 25)
  assert.equal(awakenable.awakening, true)
  assert.equal(awakenable.required, calculateAwakeningRequirements().heart)

  const awakened = heartTargetFor(huajiOperator(25, { awakened: true }), null)
  assert.equal(awakened.state, 'full')
  assert.equal(awakened.target, null)
  assert.equal(awakened.required, null)

  const capped = heartTargetFor(huajiOperator(19, { rarity: 3 }), null)
  assert.equal(capped.state, 'full')
  assert.equal(capped.target, null)
})

test('未拥有为 unowned，形态待确认与数据不足分别为 pending / unknown', function () {
  assert.equal(heartTargetFor({ id: 'char_001_yangxiu', rarity: 5, huaji: { owned: false, stage: null } }, null).state, 'unowned')
  assert.equal(heartTargetFor({ id: 'char_001_yangxiu', rarity: 5, starLevel: 0 }, null).state, 'unowned')

  const sp = heartTargetFor({ spOf: 'char_001_yangxiu', rarity: 5, starLevel: 5 }, null)
  assert.equal(sp.state, 'pending')

  assert.equal(heartGapFor(huajiOperator(7), null, null).state, 'unknown')
  assert.equal(heartGapFor(huajiOperator(7), null, '不是数字').state, 'unknown')
  assert.equal(heartGapFor(huajiOperator(7), null, 0).gap, calculateStarRequirements(7, 13).heart)
})

test('觉醒目标的需求为星阶心纸加觉醒心纸', function () {
  const target = heartTargetFor(huajiOperator(20), { target_stage: 25, awakening: true })
  assert.equal(target.state, 'ok')
  assert.equal(target.target, 25)
  assert.equal(target.awakening, true)
  const starHeart = calculateStarRequirements(20, 25).heart
  assert.ok(starHeart > 0)
  assert.equal(target.required, starHeart + calculateAwakeningRequirements().heart)
  assert.ok(target.required > starHeart)

  // 只到 5 星的目标不含觉醒心纸。
  assert.equal(heartTargetFor(huajiOperator(20), { target_stage: 25 }).required, starHeart)
})

test('改目标候选只列高于当前阶段的阶段，并按整星分组', function () {
  const { groups, awakening } = heartTargetChoices(huajiOperator(7), 7)
  assert.equal(awakening, true)
  assert.deepEqual(groups.map(group => group.value), [2, 3, 4, 5])
  const values = groups.flatMap(group => group.stages.map(stage => stage.value))
  assert.deepEqual(values, Array.from({ length: 25 - 7 }, (_, index) => index + 8))
  assert.ok(values.every(value => value > 7))
  assert.equal(groups[0].label, '2 星')
  assert.equal(groups[0].stages[0].label, '节点 1')
  assert.equal(values.at(-1), HEART_TARGET_MAX_STAGE)

  // 化极到顶的三星密探没有更高阶段，也不再给出觉醒项。
  assert.deepEqual(heartTargetChoices(huajiOperator(19, { rarity: 3 }), 19), { groups: [], awakening: false })
  assert.deepEqual(heartTargetChoices(huajiOperator(7), 0), { groups: [], awakening: false })
  assert.equal(heartTargetChoices(huajiOperator(25, { awakened: true }), 24).awakening, false)
})

test('目标文案区分节点、整星与觉醒', function () {
  assert.equal(heartTargetStageLabel({ target: 13, awakening: false }), '3 星')
  assert.equal(heartTargetStageLabel({ target: 14, awakening: false }), '3 星 · 1 节点')
  assert.equal(heartTargetStageLabel({ target: 25, awakening: false }), '5 星')
  assert.equal(heartTargetStageLabel({ target: 25, awakening: true }), '觉醒')
  assert.equal(heartTargetStageLabel({ target: null }), '')
})

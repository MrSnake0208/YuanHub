import { calculateAwakeningRequirements, calculateStarRequirements } from './operatorRequirements.js'
import { operatorAwakeningSupported, operatorHuaji, operatorHuajiMax } from '../utils/operatorHuaji.js'
import { isMovieOperator } from '../utils/operatorForms.js'

// 心纸目标差额：目标只读取心纸统计自己保存的目标，未设置时按下一整星推算。
// 需求复用化极星阶心纸规则；持有数由调用方传入，本模块不读写任何存储。

export const HEART_TARGET_MAX_STAGE = 25
const FULL_STAR_STAGE = HEART_TARGET_MAX_STAGE
const NODES_PER_STAR = 6

export const HEART_GAP_STATE_RANK = { ok: 0, full: 1, unowned: 2, unknown: 3, pending: 3 }

function gapResult(state, extra) {
  return { state, target: null, required: null, defaulted: false, awakening: false, ...extra }
}

// 当前阶段所在整星的下一整星（0 节点）阶段，不超过该密探的化极上限。
export function nextStarStage(stage, max) {
  const base = NODES_PER_STAR * (Math.floor((Number(stage) - 1) / NODES_PER_STAR) + 1) + 1
  return Math.min(Number(max) || base, base)
}

export function heartTargetStageLabel(target) {
  if (target?.target == null) return ''
  if (target.awakening) return '觉醒'
  const stage = Number(target.target)
  if (stage >= FULL_STAR_STAGE) return '5 星'
  const star = Math.floor((stage - 1) / NODES_PER_STAR) + 1
  const node = (stage - 1) % NODES_PER_STAR
  return node ? star + ' 星 · ' + node + ' 节点' : star + ' 星'
}

// 保存的心纸目标：targetStage 为化极阶段 1..25，awakening 表示目标为觉醒。
export function savedHeartTarget(saved) {
  if (!saved) return null
  const stage = Number(saved.target_stage ?? saved.targetStage)
  if (!Number.isInteger(stage) || stage < 1 || stage > FULL_STAR_STAGE) return null
  return { stage, awakened: saved.awakening === true }
}

// 「改目标」面板的候选阶段：只列高于当前阶段的阶段，可觉醒时额外给出觉醒一项。
export function heartTargetChoices(entry, stage) {
  const current = Number(stage)
  if (!Number.isInteger(current) || current < 1) return { groups: [], awakening: false }
  const max = Math.min(operatorHuajiMax(entry), FULL_STAR_STAGE)
  const groups = []
  for (let value = current + 1; value <= max; value += 1) {
    const star = Math.floor((value - 1) / NODES_PER_STAR) + 1
    const node = (value - 1) % NODES_PER_STAR
    let group = groups.find(item => item.value === star)
    if (!group) {
      group = { value: star, label: star + ' 星', stages: [] }
      groups.push(group)
    }
    group.stages.push({ value, label: '节点 ' + node })
  }
  const awakening = max >= FULL_STAR_STAGE && operatorHuaji(entry).awakened !== true && operatorAwakeningSupported(entry)
  return { groups, awakening }
}

// 返回 { state, target, required, defaulted, awakening }。
// state: ok 可计算 / full 无下一阶 / unowned 未拥有 / pending 口径待确认 / unknown 数据不足。
export function heartTargetFor(entry, saved) {
  const huaji = operatorHuaji(entry)
  if (!huaji.owned) return gapResult('unowned')
  if (isMovieOperator(entry) || huaji.stage == null) return gapResult('pending')
  const stage = huaji.stage
  const max = operatorHuajiMax(entry)
  if (stage < 1 || stage > max) return gapResult('pending')

  const canAwaken = max >= FULL_STAR_STAGE && huaji.awakened !== true && operatorAwakeningSupported(entry)
  // 已达成（或已不再前进）的目标不作为差额目标，回落到下一整星或觉醒。
  const plannedTarget = savedHeartTarget(saved)
  const savedTarget = plannedTarget && (plannedTarget.stage > stage || (plannedTarget.awakened && canAwaken))
    ? plannedTarget
    : null
  let target = savedTarget?.stage ?? null
  let awakening = false

  if (target == null) {
    if (stage >= max) {
      if (!canAwaken) return gapResult('full')
      target = max
      awakening = true
    } else {
      target = nextStarStage(stage, max)
    }
  } else if (savedTarget.awakened && canAwaken && target >= max) {
    awakening = true
  }

  const defaulted = !savedTarget
  const starHeart = target > stage ? Number(calculateStarRequirements(stage, target).heart) || 0 : 0
  const required = starHeart + (awakening ? Number(calculateAwakeningRequirements().heart) || 0 : 0)
  return { state: 'ok', target, required, defaulted, awakening }
}

// 差 = max(目标所需心纸 − 当前持有, 0)。
export function heartGapFor(entry, saved, holding) {
  const target = heartTargetFor(entry, saved)
  if (target.state !== 'ok') return { ...target, gap: null }
  if (holding == null || !Number.isFinite(Number(holding))) return { ...target, state: 'unknown', gap: null }
  return { ...target, gap: Math.max(Number(target.required) - Number(holding), 0) }
}

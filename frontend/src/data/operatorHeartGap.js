import { calculateAwakeningRequirements, calculateStarRequirements } from './operatorRequirements.js'
import { normalizeGrowthTarget } from './operatorPlanGrowth.js'
import { operatorAwakeningSupported, operatorHuaji, operatorHuajiMax } from '../utils/operatorHuaji.js'
import { isMovieOperator } from '../utils/operatorForms.js'

// 心纸目标差额：目标只读取养成规划的化极目标，未设置时按下一整星推算。
// 需求复用化极星阶心纸规则；持有数由调用方传入，本模块不读写任何存储。

const FULL_STAR_STAGE = 25

export const HEART_GAP_STATE_RANK = { ok: 0, full: 1, unowned: 2, unknown: 3, pending: 3 }

function gapResult(state, extra) {
  return { state, target: null, required: null, defaulted: false, awakening: false, ...extra }
}

// 当前阶段所在整星的下一整星（0 节点）阶段，不超过该密探的化极上限。
export function nextStarStage(stage, max) {
  const base = 6 * (Math.floor((Number(stage) - 1) / 6) + 1) + 1
  return Math.min(Number(max) || base, base)
}

export function heartTargetStageLabel(target) {
  if (target?.target == null) return ''
  if (target.awakening) return '觉醒'
  const stage = Number(target.target)
  if (stage >= FULL_STAR_STAGE) return '5 星'
  const star = Math.floor((stage - 1) / 6) + 1
  const node = (stage - 1) % 6
  return node ? star + ' 星 · ' + node + ' 节点' : star + ' 星'
}

function savedHuajiTarget(entry, saved) {
  if (!saved || (!saved.huaji && saved.star_level == null && saved.starLevel == null)) return null
  const normalized = normalizeGrowthTarget(entry, saved)
  if (normalized.huaji?.stage == null) return null
  return { stage: normalized.huaji.stage, awakened: normalized.huaji.awakened === true }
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
  // 已达成的养成目标不再作为差额目标，回落到下一整星。
  const plannedTarget = savedHuajiTarget(entry, saved)
  const savedTarget = plannedTarget && (plannedTarget.stage > stage || (plannedTarget.awakened && canAwaken)) ? plannedTarget : null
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

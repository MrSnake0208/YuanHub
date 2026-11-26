export const OPERATOR_LEVEL_MAX = 100
export const OPERATOR_ELITE_MAX = 17

// 修为 1 为初始阶段；后续修为按以下等级节点逐步解锁。
// 1–9 → 1，10–14 → 2，15–29 → 3，30–39 → 4，
// 40–44 → 5，45–49 → 6，之后每 5 级提升 1，100 级 → 17。
export const OPERATOR_ELITE_UNLOCK_LEVELS = Object.freeze([
  1,
  10,
  15,
  30,
  40,
  45,
  50,
  55,
  60,
  65,
  70,
  75,
  80,
  85,
  90,
  95,
  100,
])

export function getMaxEliteForLevel(level) {
  const normalizedLevel = Math.min(
    OPERATOR_LEVEL_MAX,
    Math.max(0, Math.trunc(Number(level) || 0)),
  )
  if (normalizedLevel <= 0) return 0

  let maxElite = 0
  for (const unlockLevel of OPERATOR_ELITE_UNLOCK_LEVELS) {
    if (normalizedLevel < unlockLevel) break
    maxElite += 1
  }
  return Math.min(OPERATOR_ELITE_MAX, maxElite)
}

export function defaultOperatorUpgradeTarget(entry, field, goal) {
  const current = Number(entry[field]) || 0
  const max = field === 'level' ? OPERATOR_LEVEL_MAX : getMaxEliteForLevel(entry.level)
  const defaultTarget = field === 'level'
    ? Math.min(goal?.level ?? max, (Math.floor(current / 10) + 1) * 10)
    : goal?.elite ?? current + 1
  return Math.min(max, Math.max(current + 1, defaultTarget))
}

// 整十级可在突破前后停留，不能仅凭等级替用户确认。
export function isLevelBreakthroughBoundary(level) {
  return Number.isInteger(Number(level)) && Number(level) >= 10 && Number(level) <= 90 && Number(level) % 10 === 0
}

export function inferredLevelBreakthroughStage(level) {
  const n = Number(level)
  return Number.isInteger(n) && n >= 1 && n <= 100 && !isLevelBreakthroughBoundary(n) ? Math.floor((n - 1) / 10) : null
}

export function validLevelBreakthroughStage(level, stage) {
  const n = Number(level)
  return typeof stage === 'number' && Number.isInteger(stage) && n >= 1 && n <= 100 && Number.isInteger(n) && Number(stage) >= Math.floor((n - 1) / 10) && Number(stage) <= Math.min(9, Math.floor(n / 10))
}

export function operatorLevelBreakthroughStage(entry) {
  const stage = Object.prototype.hasOwnProperty.call(entry || {}, 'levelBreakthroughStage') ? entry.levelBreakthroughStage : entry?.level_breakthrough_stage
  return validLevelBreakthroughStage(entry?.level, stage) ? Number(stage) : inferredLevelBreakthroughStage(entry?.level)
}

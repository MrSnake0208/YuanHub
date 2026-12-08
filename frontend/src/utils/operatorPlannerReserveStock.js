import { allocateSharedPlannerStock, aggregatePlannerState } from '../data/cultivationPlanner.js'
import { sharedPlanCalculations } from '../data/operatorPlanGrowth.js'
import { BOOK_VALUES, bookExperience } from '../data/operatorTraining.js'
import { trainingPlanMemberIds } from '../data/operatorTrainingPlans.js'
import { calculateAwakeningRequirements, calculateLevelRequirements } from '../data/operatorRequirements.js'
import { operatorBaseId } from './operatorForms.js'
import { isLevelBreakthroughBoundary, operatorLevelBreakthroughStage } from './operatorGrowthRules.js'

export function reserveStockAfterPlans({ plans, catalog, current, favorites, stock, targetFor }) {
  const catalogById = Object.fromEntries(catalog.map(entry => [entry.id, entry]))
  const requirements = {}
  const unknownItems = new Set()
  for (const plan of plans) {
    const members = trainingPlanMemberIds(plan, favorites)
    if ([...members].some(id => !catalogById[id])) return null
    const calculations = sharedPlanCalculations(catalog, current, members, row => targetFor(row, plan))
    for (const [id, cost] of Object.entries(calculations)) {
      if (cost.sharedUnsupported) return null
      if (cost.star.unsupported) {
        for (const item of Object.keys(calculateAwakeningRequirements().items)) unknownItems.add(item)
      }
      const baseId = operatorBaseId(catalogById[id])
      const base = catalogById[baseId]
      const state = current[baseId] || current[id]
      const attribute = (Array.isArray(base.prof) ? base.prof : String(base.prof || '').split('、'))[0]
      const profession = (Array.isArray(base.subProf) ? base.subProf : String(base.subProf || '').split('、'))[0]
      if (Object.keys(cost.xiuwei.items).length && !['风', '火', '地', '水', '阴', '阳'].includes(attribute)) return null
      if (cost.level.experience && cost.sharedTarget.level > 70 && !['破军', '龙盾', '岐黄', '神纪', '诡道'].includes(profession)) return null
      if (cost.level.experience && isLevelBreakthroughBoundary(state?.level) && operatorLevelBreakthroughStage(state) == null) {
        const passed = calculateLevelRequirements(state.level, cost.sharedTarget.level, profession, true)
        for (const [item, amount] of Object.entries(cost.level.items)) if ((passed.items[item] || 0) !== amount) unknownItems.add(item)
      }
      const resources = { __xp__: cost.level.experience }
      for (const part of [cost.level, cost.xiuwei, cost.star]) {
        for (const [item, amount] of Object.entries(part.items)) resources[item] = (resources[item] || 0) + amount
      }
      requirements[plan.id + ':' + id] = resources
    }
  }
  const withExperience = { ...stock, __xp__: bookExperience(stock) }
  const total = aggregatePlannerState(requirements)
  const unfilled = aggregatePlannerState(allocateSharedPlannerStock(requirements, withExperience))
  const available = { ...stock }
  for (const [id, need] of Object.entries(total)) {
    available[id] = Math.max(0, (withExperience[id] || 0) - (need - unfilled[id]))
  }
  // 储备计算按经验总值读兵书；这里把预扣后经验折成计算用余额，不是实物扣减。
  if (total.__xp__ > 0) {
    for (const id of Object.keys(BOOK_VALUES)) available[id] = 0
    available.bingshucanjuan = available.__xp__ / BOOK_VALUES.bingshucanjuan
  }
  for (const id of unknownItems) available[id] = null
  delete available.__xp__
  return available
}

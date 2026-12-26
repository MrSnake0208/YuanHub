import { DISPATCH_LOCATIONS, routineForDate } from '../../data/plannerRoutinePeriods.js'

export function splitDispatchStamina(cost, discount, types, feiyunLocation) {
  if (!types.size) return null
  const costs = {}
  if (types.has('item')) costs.luoyang = cost
  if (types.has('agent')) costs.shouchun = cost
  if (cost === null) return costs
  if (!discount) return types.size === 1 && cost <= 80 ? costs : null

  // 只有飞云所在据点每小时减免 1 点，减免数就是各据点共同的派遣时长。
  const locations = (cost + discount) / (10 * discount)
  if (!Number.isInteger(locations) || locations < 1) return null
  if (locations === 1) return types.size === 1 ? costs : null
  if (!DISPATCH_LOCATIONS.includes(feiyunLocation)) feiyunLocation = routineForDate().feiyunLocation
  for (const id of Object.keys(costs)) costs[id] = discount * (id === feiyunLocation ? 9 : 10)
  return costs
}

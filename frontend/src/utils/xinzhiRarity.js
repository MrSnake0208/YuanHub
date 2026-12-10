import { getOperator } from '../store/operatorCatalog.js'

// 流水和成就奖励可能只有 ID；以密探图鉴的品质为准，图鉴未加载时先退回调用方给的品质。
export function xinzhiRarity(id, rarity) {
  return rarity ?? getOperator(id)?.rarity
}

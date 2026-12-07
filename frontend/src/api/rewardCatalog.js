import { getOperatorCatalog } from './operator.js'
import { buildRewardCatalog } from '../data/inventory/rewardCatalog.js'
import { readItemCatalog, useItemCatalog } from '../store/itemCatalog.js'

export async function getRewardCatalog({ onUnavailable } = {}) {
  const reads = [
    readItemCatalog(),
    getOperatorCatalog({ fresh: true }),
  ]
  if (!onUnavailable) {
    // 提交与报告解析使用实时目录，不退回库存目录中的历史密探 ID。
    const [inventory, operators] = await Promise.all(reads)
    return buildRewardCatalog(inventory, operators)
  }

  // 手动浏览可用本地道具；心纸只能选公共图鉴中已确认的密探。
  const [inventory, operators] = await Promise.allSettled(reads)
  const item = inventory.status === 'rejected'
  const catalog = item ? { entities: useItemCatalog().items.value } : inventory.value
  const agent = operators.status === 'rejected'
  onUnavailable({ item, agent })
  return agent ? catalog.entities.filter(entity => entity.entity_type === 'item') : buildRewardCatalog(catalog, operators.value)
}

function mergedEntries(documents) {
  return (Array.isArray(documents) ? documents : documents ? [documents] : []).reduce(function (entries, document) {
    return Object.assign(entries, document && document.entries ? document.entries : {})
  }, {})
}

export function operatorRecordingCount(current) {
  const rows = Array.isArray(current) ? current : current?.entries ? [current] : null
  if (!rows || rows.some(row => !row?.entries || typeof row.entries !== 'object' || Array.isArray(row.entries))) return null
  return Object.values(mergedEntries(rows)).filter(entry => Number(entry?.star_level ?? entry?.starLevel) > 0).length
}

function inventoryRecordingEvidence(inventory) {
  const documents = Array.isArray(inventory) ? inventory : inventory && typeof inventory === 'object' ? [inventory] : null
  if (!documents) return { inventoryRecorded: null, inventoryHasFullBaseline: null }
  if (!documents.length) return { inventoryRecorded: false, inventoryHasFullBaseline: false }
  const inventoryHasFullBaseline = documents.some(function (document) {
    return typeof document?.full_baseline_at === 'string' && Number.isFinite(Date.parse(document.full_baseline_at))
  })
  const hasEntries = documents.some(function (document) {
    if (!document?.entries || typeof document.entries !== 'object' || Array.isArray(document.entries)) return false
    return Object.values(document.entries).some(function (entry) {
      return entry?.count != null && entry.count !== '' && Number.isFinite(Number(entry.count)) && Number(entry.count) >= 0
    })
  })
  return {
    inventoryRecorded: inventoryHasFullBaseline || hasEntries ? true : null,
    inventoryHasFullBaseline
  }
}

const validResourceCount = count => Number.isSafeInteger(count) && count >= 0

export function summarizeTodayInventory(inventory) {
  if (inventory && typeof inventory === 'object' && 'inventory_kind_count' in inventory) {
    const { inventory_kind_count: count, inventory_recorded: recorded, inventory_has_full_baseline: full, key_resources: resources } = inventory
    if (!validResourceCount(count) || typeof full !== 'boolean' ||
      (resources !== undefined && (!resources || typeof resources !== 'object' || Array.isArray(resources) ||
        !Object.values(resources).every(validResourceCount))) ||
      (recorded != null && typeof recorded !== 'boolean') || ((full || count > 0) && recorded !== true)) {
      throw new Error('库存摘要不完整，请重试')
    }
    return { inventoryKindCount: count, inventoryRecorded: recorded ?? null, inventoryHasFullBaseline: full, inventoryKeyResources: resources }
  }
  const entries = mergedEntries(inventory)
  const inventoryKeyResources = {}
  for (const id of ['baijinbi', 'fuchuan', 'tianjifuchuan', 'zhuyu']) {
    const count = entries[id]?.count
    if (validResourceCount(count)) inventoryKeyResources[id] = count
  }
  return {
    inventoryKeyResources,
    inventoryKindCount: Object.values(entries).filter(function (entry) {
      return Number(entry && entry.count) > 0
    }).length,
    ...inventoryRecordingEvidence(inventory)
  }
}

export function summarizeTodayData({ current, inventory, starState, favorites, notifications } = {}) {
  const favoriteIds = Array.isArray(favorites && favorites.agent_ids) ? favorites.agent_ids : []
  const unread = Number(notifications && notifications.count)
  const { inventoryKindCount, inventoryRecorded, inventoryHasFullBaseline } = summarizeTodayInventory(inventory)
  return {
    operatorCount: operatorRecordingCount(current),
    favoriteCount: new Set(favoriteIds).size,
    inventoryKindCount,
    inventoryRecorded,
    inventoryHasFullBaseline,
    starCount: summarizeTodayStarState(starState),
    unreadCount: Number.isFinite(unread) && unread > 0 ? Math.floor(unread) : 0
  }
}

export function summarizeTodayStarState(starState) {
  return Array.isArray(starState && starState.inventory) && starState.inventory.every(item => typeof item?.instance_id === 'string' && !!item.instance_id) ? starState.inventory.length : null
}

function countReadiness(value) {
  if (value == null) return 'unknown'
  return Number(value) > 0 ? 'ready' : 'empty'
}

export function getTodayDataReadiness(summary = {}) {
  return {
    operator: countReadiness(summary.operatorCount),
    inventory: summary.inventoryRecorded === true ? 'ready' : summary.inventoryRecorded === false ? 'empty' : 'unknown',
    star: countReadiness(summary.starCount)
  }
}

export function getTodayOnboardingStage({ isLoggedIn, hasAccounts, summary } = {}) {
  if (!isLoggedIn) return 'auth'
  if (!hasAccounts) return 'account'
  const { operator, inventory } = getTodayDataReadiness(summary)
  return operator === 'ready' && inventory === 'ready' ? 'ready' : 'data'
}

// Readiness is per feature: using one tool does not require filling every tool.
export function hasTodayAccountData(summary = {}) {
  return Object.values(getTodayDataReadiness(summary)).includes('ready')
}

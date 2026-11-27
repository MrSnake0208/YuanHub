export const scheduleCachePrefix = 'yuanhub:planner-cloud-cache:v1:'

export function isStorageQuotaError(error) {
  return ['QuotaExceededError', 'QUOTA_EXCEEDED_ERR', 'NS_ERROR_DOM_QUOTA_REACHED'].includes(error?.name)
    || error?.code === 22 || error?.code === 1014
}

// Only cloud copies can be evicted. Keep the active plan until older alternatives are exhausted.
export function writeWithCacheEviction(storage, key, value, currentCacheKey, assertOwner) {
  try { storage.setItem(key, value); return } catch (error) {
    if (!isStorageQuotaError(error)) throw error
  }
  const caches = []
  for (let index = 0; index < storage.length; index++) {
    const cacheKey = storage.key(index)
    if (!cacheKey?.startsWith(scheduleCachePrefix) || cacheKey === key) continue
    const raw = storage.getItem(cacheKey)
    if (raw === null) continue
    let cachedAt = 0
    try { cachedAt = Number(JSON.parse(raw)?.cachedAt) || 0 } catch { /* Evict unreadable caches first. */ }
    caches.push({ key: cacheKey, cachedAt, size: cacheKey.length + raw.length })
  }
  caches.sort((a, b) => Number(a.key === currentCacheKey) - Number(b.key === currentCacheKey) || a.cachedAt - b.cachedAt)
  const previous = storage.getItem(key)
  let needed = previous === null ? key.length + value.length : value.length - previous.length
  for (const cache of caches) {
    storage.removeItem(cache.key)
    needed -= cache.size
    if (needed <= 0) break
  }
  assertOwner?.()
  storage.setItem(key, value)
}

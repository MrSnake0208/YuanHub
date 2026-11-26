import { onScopeDispose, toValue } from 'vue'
import { subscribeCatalog } from '../api/catalogCache.js'

// A parallel account read may finish after the catalog was revalidated. Hold the
// latest notification until the caller accepts its initial snapshot and context.
export function useCatalogUpdates(key, apply) {
  let stop, disposed = false
  onScopeDispose(() => { disposed = true; stop?.() })
  return function begin(isCurrent = () => true) {
    stop?.()
    if (disposed) return () => {}
    const subscribedKey = toValue(key)
    let latest, ready = false
    const unsubscribe = subscribeCatalog(subscribedKey, data => {
      if (subscribedKey !== toValue(key) || !isCurrent()) return
      if (ready) apply(data, true)
      else latest = data
    })
    stop = unsubscribe
    return initial => {
      if (disposed || stop !== unsubscribe || subscribedKey !== toValue(key) || !isCurrent()) return
      apply(latest ?? initial, latest !== undefined)
      ready = true
      latest = undefined
    }
  }
}

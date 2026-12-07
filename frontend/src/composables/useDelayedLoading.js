import { onScopeDispose, ref, watch } from 'vue'

export function useDelayedLoading(loadingRef, { delay = 300, minDuration = 350 } = {}) {
  const visible = ref(false)
  let timer, shownAt

  watch(loadingRef, loading => {
    clearTimeout(timer)
    if (loading && !visible.value) {
      timer = setTimeout(() => {
        shownAt = performance.now()
        visible.value = true
      }, delay)
    } else if (!loading && visible.value) {
      const remaining = minDuration - (performance.now() - shownAt)
      if (remaining > 0) timer = setTimeout(() => { visible.value = false }, remaining)
      else visible.value = false
    }
  }, { immediate: true })

  onScopeDispose(() => clearTimeout(timer))
  return visible
}

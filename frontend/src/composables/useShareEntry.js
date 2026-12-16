import { computed, shallowRef } from 'vue'
import { cleanSharePath, parseShareLink, shareRoute } from '../utils/shareLink.js'

// 只在查看页活动期间持有码。路由参数、回跳和 history.state 均不携带分享码。
const entry = shallowRef(null)

export function captureShareEntry(path) {
  const clean = cleanSharePath(path)
  if (!clean || clean === path) return ''
  entry.value = parseShareLink(path) || { view: clean.split('/')[1], invalid: true }
  return clean
}

export function clearShareEntry() { entry.value = null }

export function retainCurrentShare(path) {
  if (entry.value && path !== '/' + entry.value.view + '/share') clearShareEntry()
}

export function useShareEntry(view, router) {
  const current = computed(() => entry.value?.view === view ? entry.value : null)
  function submit(target) {
    entry.value = target
    if (target.view !== view) {
      const cancel = () => { if (entry.value === target) clearShareEntry() }
      router.push(shareRoute(target)).then(failure => { if (failure) cancel() }, cancel)
    }
  }
  return {
    token: computed(() => current.value?.token || ''),
    invalid: computed(() => Boolean(current.value?.invalid)),
    submit,
    reset: clearShareEntry
  }
}

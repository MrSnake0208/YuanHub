import { shallowRef, watch } from 'vue'
import { activeRequests } from '../api/request.js'
import { loadRouteModule } from '../utils/assetLoadError.js'
import { readActiveOperatorTab } from '../utils/operatorTabs.js'
import { startupReady } from '../utils/startupFeedback.js'

export const commonPages = ['operator', 'today', 'inventory', 'cart']

// Vite 会记住已尝试的样式地址。真正打开时需要重新插入下载失败的样式。
function retryStyle(link, index, styles) {
  if (link.sheet) return
  return new Promise((resolve, reject) => {
    const copy = link.cloneNode()
    copy.onload = resolve
    copy.onerror = () => reject(new Error('Unable to preload CSS for ' + link.href))
    styles[index] = copy
    if (link.isConnected) link.replaceWith(copy)
    else document.head.append(copy)
  })
}

function prefetchable(load) {
  let pending
  const styles = []
  async function open() {
    const ready = pending && await pending
    if (ready) return ready
    return loadRouteModule(async () => {
      if (styles.length) await Promise.all(styles.map(retryStyle))
      return load()
    })
  }
  open.prefetch = () => {
    if (!pending) {
      const last = document.head.lastElementChild
      pending = load().catch(() => null)
      // Vite 在 import 返回前同步插入本次依赖的 link。
      for (let link = last?.nextElementSibling; link; link = link.nextElementSibling) {
        if (link.rel === 'stylesheet') styles.push(link)
      }
    }
    return pending
  }
  return open
}

export function withPrefetch(route) {
  return route.component ? { ...route, component: prefetchable(route.component) } : route
}

export const operatorTabLoaders = {
  relationships: prefetchable(() => import('../pages/operator/OperatorRelationships.vue')),
  tracking: prefetchable(() => import('../components/operator/OperatorGrowthTracker.vue'))
}

export function useSidebarPrefetch(router, route, shownGroups) {
  const remaining = new Set(commonPages)
  const busy = shallowRef(false)
  async function preload(target) {
    if (!target || target.name === route.name) return
    remaining.delete(target.name)
    const loader = target.matched.at(-1)?.components?.default
    const page = await loader?.prefetch?.()
    if (page && target.name === 'operator') await operatorTabLoaders[readActiveOperatorTab()]?.prefetch()
  }

  function intent(event) {
    const link = event.target.closest?.('a[href]')
    if (!link || link.origin !== location.origin || (event.relatedTarget && link.contains(event.relatedTarget))) return
    void preload(router.resolve(link.pathname + link.search)).catch(() => {})
  }

  const stop = watch(() => startupReady.value && !busy.value && !activeRequests.value, (idle, _, cleanup) => {
    if (!idle) return
    const run = async () => {
      const connection = navigator.connection
      if (connection?.saveData || ['slow-2g', '2g'].includes(connection?.effectiveType)) return stop()
      if (activeRequests.value) return
      if (document.hidden) {
        document.addEventListener('visibilitychange', schedule, { once: true })
        return
      }
      const name = [...remaining].find(name => name !== route.name &&
        (name === 'today' || shownGroups.value.some(group => group.items.some(item => item.id === name))))
      if (!name) return stop()
      busy.value = true
      try {
        await preload(router.resolve({ name }))
      } catch { /* 真正导航时再重试。 */ }
      finally { busy.value = false }
    }
    let id
    function schedule() {
      id = window.requestIdleCallback ? window.requestIdleCallback(run) : setTimeout(run, 120)
    }
    schedule()
    cleanup(() => {
      document.removeEventListener('visibilitychange', schedule)
      if (window.requestIdleCallback) window.cancelIdleCallback(id)
      else clearTimeout(id)
    })
  }, { immediate: true, flush: 'post' })

  return { pointerover: intent, focusin: intent, pointerdown: intent }
}

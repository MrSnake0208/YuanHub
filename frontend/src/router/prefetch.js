import { watch } from 'vue'
import { activeRequests } from '../api/request.js'
import { loadRouteModule } from '../utils/assetLoadError.js'
import { startupReady } from '../utils/startupFeedback.js'

const recentTools = ['operator', 'inventory']
const lastToolKey = user => `yuanhub:last-tool:v1:${user}`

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

export function useSidebarPrefetch(router, route, shownGroups, owner) {
  // 只记真正进入的工具。悬停、取消导航和后台下载都不改变偏好。
  watch([() => route.name, owner], ([name, user]) => {
    if (!user || !recentTools.includes(name)) return
    try { localStorage.setItem(lastToolKey(user), name) } catch { /* 存储不可用时跳过记忆。 */ }
  }, { immediate: true })

  function idlePage() {
    if (route.name !== 'today') return 'today'
    if (!owner.value) return
    let name
    try { name = localStorage.getItem(lastToolKey(owner.value)) } catch { return }
    if (recentTools.includes(name) && shownGroups.value.some(group => group.items.some(item => item.id === name))) return name
  }

  async function preload(to) {
    const target = router.resolve(to)
    if (target.name === route.name) return
    const loader = target.matched.at(-1)?.components?.default
    await loader?.prefetch?.()
  }

  function intent(event) {
    const link = event.target.closest?.('a[href]')
    if (!link || link.origin !== location.origin || (event.relatedTarget && link.contains(event.relatedTarget))) return
    void preload(link.pathname + link.search).catch(() => {})
  }

  const listeners = { pointerover: intent, focusin: intent, pointerdown: intent }
  // 启动完成后侧栏重新挂载时，只响应导航意图。
  if (startupReady.value) return listeners

  const stop = watch(() => startupReady.value && !activeRequests.value, (idle, _, cleanup) => {
    if (!idle) return
    const run = () => {
      const connection = navigator.connection
      if (connection?.saveData || ['slow-2g', '2g'].includes(connection?.effectiveType)) return stop()
      if (activeRequests.value) return
      if (document.hidden) {
        document.addEventListener('visibilitychange', schedule, { once: true })
        return
      }
      // 每次启动只预取一页，后续切页和接口完成不再触发下一轮。
      stop()
      const name = idlePage()
      if (name) void preload({ name }).catch(() => {})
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
  }, { flush: 'post' })

  return listeners
}

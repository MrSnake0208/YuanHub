import { xinzhiFallbackUrl } from '../api/images.js'
import { itemIconFallbackUrl } from '../store/itemCatalog.js'
import { settleCompleteImage } from './operatorImageFade.js'

const MAX_ACTIVE_IMAGES = 8
const MAX_ROSTER_IMAGES = 6
const ICON_TIMEOUT_MS = 3000
const ICON_TIMEOUT_LIMIT = 3
const ICON_RETRY_MS = 30_000
const iconTimeouts = new WeakMap()
const queue = new Set()
const states = new WeakMap()
const observed = new WeakMap()
let active = 0
let activeRoster = 0
const viewport = typeof IntersectionObserver === 'function'
  ? new IntersectionObserver(entries => {
      for (const entry of entries) {
        const state = observed.get(entry.target)
        if (state) state.visible = entry.isIntersecting
      }
    })
  : null

const observer = typeof IntersectionObserver === 'function'
  ? new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const state = observed.get(entry.target)
        if (!state) continue
        if (entry.isIntersecting) queue.add(state)
        else queue.delete(state)
      }
      pump()
    }, { rootMargin: '300px 0px' })
  : null

function stopObserving(state) {
  const target = state.target
  if (!target || observed.get(target) !== state) return
  observer.unobserve(target)
  viewport.unobserve(target)
  observed.delete(target)
}

function startImage(state) {
  const { image, url, owner } = state
  const fallback = owner && (xinzhiFallbackUrl(url) || itemIconFallbackUrl(url))
  if (fallback) {
    const timeouts = iconTimeouts.get(owner)
    if (timeouts?.retryAt > Date.now()) {
      state.url = fallback
      image.src = fallback
      return
    }
    if (timeouts?.retryAt) iconTimeouts.delete(owner)
    // 回退图继续占用原名额，等它加载或报错再推进队列。
    state.timer = setTimeout(() => {
      state.timer = null
      if (image.getAttribute('src') !== url) return
      const count = (iconTimeouts.get(owner)?.count || 0) + 1
      if (count <= ICON_TIMEOUT_LIMIT) {
        iconTimeouts.set(owner, { count, retryAt: count === ICON_TIMEOUT_LIMIT ? Date.now() + ICON_RETRY_MS : 0 })
      }
      state.url = fallback
      image.src = fallback
    }, ICON_TIMEOUT_MS)
  }
  image.src = url
}

function pump() {
  // 先发出视口内的请求，再用空闲名额加载附近的图片。
  for (const visible of [true, false]) {
    for (const state of queue) {
      if (active >= MAX_ACTIVE_IMAGES) return
      if (state.visible !== visible || (state.roster && activeRoster >= MAX_ROSTER_IMAGES)) continue
      queue.delete(state)
      stopObserving(state)
      if (!state.image.isConnected) continue
      if (state.roster) activeRoster += 1
      state.active = true
      active += 1
      state.image.addEventListener('load', state.release)
      state.image.addEventListener('error', state.release)
      startImage(state)
      if (state.roster) settleCompleteImage(state.image)
    }
  }
}

function release(state, completed = false) {
  if (state.done) return
  state.done = true
  queue.delete(state)
  stopObserving(state)
  if (!state.active) return
  if (state.timer != null) {
    clearTimeout(state.timer)
    // 较早发出的请求完成时，不提前结束当前组件的回退期。
    if (completed && !iconTimeouts.get(state.owner)?.retryAt) iconTimeouts.delete(state.owner)
  }
  active -= 1
  if (state.roster) activeRoster -= 1
  pump()
}

export const batchImageDirective = {
  mounted(image, binding) {
    if (!binding.value) return
    const eager = binding.modifiers?.eager
    const roster = !!binding.modifiers?.roster
    if (eager || roster) image.loading = 'eager'
    else {
      image.hidden = true
      image.parentElement?.classList.add('has-icon-error')
    }
    const owner = eager || roster ? null : binding.instance
    const state = { image, url: binding.value, owner, roster, visible: eager || !viewport, active: false, done: false }
    state.release = event => {
      if (owner && event.type === 'load') image.parentElement?.classList.remove('has-icon-error')
      // 页面错误处理已切换到备用图时，继续占用同一个并发名额。
      if (owner && event.type === 'error') {
        const next = image.getAttribute('src')
        if (next && next !== state.url) {
          clearTimeout(state.timer)
          state.timer = null
          state.url = next
          return
        }
      }
      release(state, event.type === 'load')
    }
    states.set(image, state)
    if (!eager && observer && image.parentElement) {
      state.target = image.parentElement
      observed.set(state.target, state)
      viewport.observe(state.target)
      observer.observe(state.target)
    } else {
      queue.add(state)
      pump()
    }
  },
  updated(image, binding) {
    if (binding.value === binding.oldValue) return
    batchImageDirective.unmounted(image)
    if (binding.value && image.src) image.removeAttribute('src')
    batchImageDirective.mounted(image, binding)
  },
  unmounted(image) {
    const state = states.get(image)
    if (!state) return
    states.delete(image)
    image.removeEventListener('load', state.release)
    image.removeEventListener('error', state.release)
    release(state)
  },
}

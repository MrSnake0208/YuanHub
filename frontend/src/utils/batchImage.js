import { settleCompleteImage } from './operatorImageFade.js'

const MAX_ACTIVE_IMAGES = 8
const MAX_ROSTER_IMAGES = 6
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
  if (state.roster) viewport.unobserve(target)
  observed.delete(target)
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
      state.image.src = state.url
      if (state.roster) settleCompleteImage(state.image)
    }
  }
}

function release(state) {
  if (state.done) return
  state.done = true
  queue.delete(state)
  stopObserving(state)
  if (!state.active) return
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
    const state = { image, url: binding.value, roster, visible: !roster || !viewport, active: false, done: false }
    state.release = () => release(state)
    states.set(image, state)
    if (!eager && observer && image.parentElement) {
      state.target = image.parentElement
      observed.set(state.target, state)
      if (roster) viewport.observe(state.target)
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

// The host serializes async disposal so route re-entry cannot race cleanup.
let pendingDisposal = Promise.resolve()

const reviewLevelTrigger = '[data-review-edit-level][readonly][aria-haspopup="dialog"]'
const touchTapSlop = 10

export function bindYuanStarReviewLevelPicker(root) {
  if (!root) return
  const controller = new AbortController()
  const options = { passive: true, signal: controller.signal }
  let tap = null

  function matchesTap(touch) {
    return tap && touch?.identifier === tap.identifier
      && Math.hypot(touch.clientX - tap.x, touch.clientY - tap.y) <= touchTapSlop
  }

  function prioritizeReviewLevelField(event) {
    const field = event.target?.closest?.(reviewLevelTrigger)
    const list = field?.closest('.pending-review-scroll')
    const otherLayout = list?.previousElementSibling
    // The embed resolves shared occurrence IDs in DOM order. Keep the visible layout first.
    if (otherLayout?.matches('.pending-review-scroll') && getComputedStyle(otherLayout).display === 'none') {
      list.after(otherLayout)
    }
  }

  root.addEventListener('click', prioritizeReviewLevelField, { ...options, capture: true })
  root.addEventListener('keydown', event => {
    if (event.key === 'Enter' || event.key === ' ') prioritizeReviewLevelField(event)
  }, { ...options, capture: true })
  root.addEventListener('touchstart', event => {
    const field = event.target?.closest?.(reviewLevelTrigger)
    const touch = event.touches[0]
    tap = field && !field.disabled && event.touches.length === 1
      ? { field, identifier: touch.identifier, x: touch.clientX, y: touch.clientY }
      : null
  }, options)
  root.addEventListener('touchmove', event => {
    if (event.touches.length !== 1 || !matchesTap(event.touches[0])) tap = null
  }, options)
  root.addEventListener('touchcancel', () => { tap = null }, options)
  root.addEventListener('touchend', event => {
    const field = tap?.field
    const isTap = event.touches.length === 0 && matchesTap(event.changedTouches[0])
    tap = null
    if (!isTap || !event.cancelable || field.disabled || !root.contains(field)) return

    // Use the embed's existing click handler and suppress a second synthesized click.
    event.preventDefault()
    field.click()
  }, { passive: false, signal: controller.signal })

  return () => controller.abort()
}

// The embedded picker owns the draft, range and save. Ordinary steps stay in the embed.
export function stepYuanStarLevel(event) {
  const step = event.target?.closest?.('[data-level-step]')
  const picker = step?.closest('.yuanstar-level-picker[data-mode="level"]')
  const range = picker?.querySelector('[data-level-range]')
  const value = picker?.querySelector('[data-level-direct]')?.value.trim()
  if (!range || value == null || step.disabled) return

  const delta = Number(step.dataset.levelStep)
  const isShortcut = delta === 10 && range.value === '1' && /^0*1$/.test(value)
  if ((value !== '' && !isShortcut) || !Number.isFinite(delta)) return

  event.stopPropagation()
  const next = isShortcut ? 10 : delta
  range.value = String(Math.max(Number(range.min), Math.min(Number(range.max), next)))
  range.dispatchEvent(new Event('input'))
}

export function waitForYuanStarDisposal() {
  return pendingDisposal
}

export function disposeYuanStarHandle(handle) {
  const disposal = pendingDisposal.then(function () { return handle.dispose() })
  pendingDisposal = disposal.catch(function () {})
  return disposal
}

import { onScopeDispose, nextTick, ref, watch } from 'vue'

export function useCartPopover(open, close, alignLeft = false) {
  const trigger = ref(null)
  const panel = ref(null)

  function position() {
    if (!trigger.value || !panel.value) return
    const anchor = trigger.value.getBoundingClientRect()
    const popup = panel.value.getBoundingClientRect()
    const narrow = window.innerWidth < 1200
    const topEdge = narrow ? 56 : 8
    const bottomEdge = window.innerHeight - (narrow ? 76 : 8)
    const below = bottomEdge - anchor.bottom - 6
    const above = anchor.top - topEdge - 6
    const y = below >= popup.height || below >= above
      ? Math.min(anchor.bottom + 6, bottomEdge - popup.height)
      : Math.max(topEdge, anchor.top - popup.height - 6)
    const left = alignLeft && window.innerWidth < 768 ? anchor.left : anchor.right - popup.width
    panel.value.style.top = Math.max(topEdge, y) + 'px'
    panel.value.style.left = Math.max(8, Math.min(left, window.innerWidth - popup.width - 8)) + 'px'
    panel.value.style.visibility = 'visible'
  }

  function dismiss() {
    close()
    trigger.value?.focus({ preventScroll: true })
  }

  function onPointerDown(event) {
    if (!trigger.value?.contains(event.target) && !panel.value?.contains(event.target)) dismiss()
  }

  function onKeydown(event) {
    if (event.key !== 'Escape') return
    event.preventDefault()
    event.stopPropagation()
    dismiss()
  }

  let observer
  function stop() {
    observer?.disconnect()
    observer = undefined
    window.removeEventListener('scroll', position, true)
    window.removeEventListener('resize', position)
    document.removeEventListener('pointerdown', onPointerDown)
    document.removeEventListener('keydown', onKeydown)
  }

  watch(open, async (visible, _, onCleanup) => {
    if (!visible) return
    let cancelled = false
    onCleanup(() => { cancelled = true; stop() })
    await nextTick()
    if (cancelled || !panel.value) return
    position()
    panel.value.querySelector('button:not(:disabled), select, input')?.focus({ preventScroll: true })
    observer = new ResizeObserver(position)
    observer.observe(panel.value)
    window.addEventListener('scroll', position, { capture: true, passive: true })
    window.addEventListener('resize', position)
    document.addEventListener('pointerdown', onPointerDown)
    document.addEventListener('keydown', onKeydown)
  })
  onScopeDispose(stop)

  return { trigger, panel, dismiss }
}

import { watch } from 'vue'

export function usePlannerPopoverPosition(anchor, panel) {
  watch([anchor, panel], ([trigger, popup], _, onCleanup) => {
    if (!trigger || !popup) return
    const viewport = window.visualViewport
    function update() {
      const rect = trigger.getBoundingClientRect()
      const box = popup.getBoundingClientRect()
      if (!rect.width || !box.width) return
      const left = (viewport?.offsetLeft ?? 0) + 8
      const top = (viewport?.offsetTop ?? 0) + 8
      const right = left + (viewport?.width ?? document.documentElement.clientWidth) - 16
      const bottom = top + (viewport?.height ?? window.innerHeight) - 16
      const below = Math.max(0, bottom - Math.max(top, rect.bottom + 6))
      const above = Math.max(0, Math.min(bottom, rect.top - 6) - top)
      const height = popup.scrollHeight + popup.offsetHeight - popup.clientHeight
      const flip = below < height && above > below
      const maxHeight = flip ? above : below
      popup.style.maxHeight = maxHeight + 'px'
      popup.style.left = Math.max(left, Math.min(rect.right - box.width, right - box.width)) + 'px'
      popup.style.top = (flip ? Math.min(bottom, rect.top - 6) - Math.min(height, maxHeight) : Math.max(top, rect.bottom + 6)) + 'px'
      popup.style.visibility = 'visible'
    }
    const observer = new ResizeObserver(update)
    observer.observe(trigger)
    observer.observe(popup)
    window.addEventListener('scroll', update, true)
    window.addEventListener('resize', update)
    viewport?.addEventListener('scroll', update)
    viewport?.addEventListener('resize', update)
    update()
    onCleanup(() => {
      observer.disconnect()
      window.removeEventListener('scroll', update, true)
      window.removeEventListener('resize', update)
      viewport?.removeEventListener('scroll', update)
      viewport?.removeEventListener('resize', update)
      popup.style.removeProperty('max-height')
      popup.style.removeProperty('top')
      popup.style.removeProperty('left')
      popup.style.removeProperty('visibility')
    })
  }, { immediate: true, flush: 'post' })
}

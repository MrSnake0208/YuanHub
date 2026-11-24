import { toValue } from 'vue'
import { dialog } from '../utils/dialog.js'

function hitsBackdrop(event) {
  const { target, currentTarget, clientX, clientY } = event
  if (target !== currentTarget) return false
  if (currentTarget.tagName === 'DIALOG') {
    const { left, right, top, bottom } = currentTarget.getBoundingClientRect()
    return currentTarget.open && (clientX < left || clientX > right || clientY < top || clientY > bottom)
  }
  // Touch can implicitly capture the pointer, so check where it actually landed.
  return !currentTarget.hasPointerCapture?.(event.pointerId) ||
    currentTarget.ownerDocument.elementFromPoint(clientX, clientY) === currentTarget
}

export function useBackdropClose(close, {
  dirty, busy,
  confirmDiscard = () => dialog.confirm({
    title: '放弃未保存修改？',
    message: '关闭后，本次未保存的修改将丢失。',
    type: 'danger',
    confirmText: '放弃修改',
    cancelText: '继续编辑',
  }),
} = {}) {
  let pressed = null
  let released = null
  let closing = false
  const blocked = () => closing || toValue(busy) || dialog._state?.visible
  const moved = (event) => Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) > 10

  return {
    pointerdownCapture(event) {
      pressed = null
      released = null
      if (event.isPrimary === false || event.button > 0 || blocked() || !hitsBackdrop(event)) return
      pressed = { mask: event.currentTarget, id: event.pointerId, x: event.clientX, y: event.clientY }
    },
    pointermoveCapture(event) {
      if (pressed && pressed.id === event.pointerId && moved(event)) pressed = null
    },
    pointerupCapture(event) {
      released = pressed?.mask === event.currentTarget && pressed.id === event.pointerId &&
        !moved(event) && !blocked() && hitsBackdrop(event) ? pressed.mask : null
      pressed = null
    },
    pointercancelCapture() {
      pressed = null
      released = null
    },
    async click(event) {
      const mask = released
      released = null
      if (mask !== event.currentTarget || event.detail === 0 || blocked() || !hitsBackdrop(event)) return
      closing = true
      try {
        if (toValue(dirty) && (!await confirmDiscard() || !mask.isConnected || toValue(busy) || dialog._state?.visible)) return
        await close()
      } finally {
        closing = false
      }
    },
  }
}

import { modalFocusState } from '../composables/useModalFocus.js'

export async function copyText(text, canRetry = () => true) {
  try {
    if (typeof navigator.clipboard?.writeText === 'function') {
      await navigator.clipboard.writeText(text)
      return true
    }
  } catch {
    // The browser may deny Clipboard API access even when it is available.
  }

  // 等待剪贴板权限期间，令牌展示可能已撤销，此时不能再把明文放入 DOM。
  if (!canRetry()) return false
  const focused = document.activeElement
  const parent = focused?.closest('dialog[open]') || modalFocusState.panel || document.body
  const textarea = document.createElement('textarea')
  textarea.value = text
  textarea.readOnly = true
  textarea.tabIndex = -1
  Object.assign(textarea.style, { position: 'fixed', top: '0', left: '0', opacity: '0', fontSize: '16px', pointerEvents: 'none' })
  try {
    parent.appendChild(textarea)
    textarea.focus({ preventScroll: true })
    textarea.select()
    try {
      if (document.execCommand('copy')) return true
    } catch {
      // Some browsers throw instead of returning false when copy is denied.
    }
    throw new Error('浏览器没有允许复制，请检查剪贴板权限后重试')
  } finally {
    textarea.remove()
    focused?.focus({ preventScroll: true })
  }
}

import { nextTick, ref, watch } from 'vue'

// 账号卡片与分享底栏共用。Escape 先收起操作菜单，不穿透到外层弹窗。
export function useAccountActions() {
  const menu = ref(null), trigger = ref(null), expanded = ref(false), above = ref(false)
  function dismiss() { expanded.value = false }
  function closeMenu() {
    dismiss()
    trigger.value?.focus({ preventScroll: true })
  }
  function outside(event) {
    if (!menu.value?.contains(event.target)) dismiss()
  }
  function escape(event) {
    if (event.key !== 'Escape') return
    event.preventDefault()
    event.stopPropagation()
    closeMenu()
  }
  async function toggleMenu() {
    if (expanded.value) return closeMenu()
    const rect = trigger.value.getBoundingClientRect()
    above.value = window.innerHeight - rect.bottom < 160 && rect.top > 160
    expanded.value = true
    await nextTick()
    menu.value?.querySelector('.menu-item:enabled')?.focus({ preventScroll: true })
  }
  function move(event) {
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
    event.preventDefault()
    const items = [...menu.value.querySelectorAll('.menu-item:enabled')]
    const index = items.indexOf(event.target)
    const step = event.key === 'ArrowDown' ? 1 : -1
    items[event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : (index + step + items.length) % items.length]?.focus()
  }
  watch(expanded, (open, _, onCleanup) => {
    if (!open) return
    window.addEventListener('keydown', escape, true)
    document.addEventListener('pointerdown', outside, true)
    document.addEventListener('focusin', outside, true)
    onCleanup(() => {
      window.removeEventListener('keydown', escape, true)
      document.removeEventListener('pointerdown', outside, true)
      document.removeEventListener('focusin', outside, true)
    })
  })
  return { menu, trigger, expanded, above, toggleMenu, closeMenu, dismiss, move }
}

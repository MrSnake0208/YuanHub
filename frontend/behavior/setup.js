import { beforeEach, afterEach, vi } from 'vitest'
import { enableAutoUnmount } from '@vue/test-utils'

enableAutoUnmount(afterEach)
// jsdom does not implement the native dialog presentation methods. Keep the
// open/close event semantics, without pretending to test geometry or CSS layout.
Object.defineProperties(HTMLDialogElement.prototype, {
  showModal: { configurable: true, value() { this.setAttribute('open', '') } },
  close: { configurable: true, value() { this.removeAttribute('open'); this.dispatchEvent(new Event('close')) } }
})
// jsdom 不实现布局滚动与过渡动画查询；行为测试只验证调用时机与顺序，几何和动画仍由浏览器验收。
if (!('scrollingElement' in document)) {
  Object.defineProperty(document, 'scrollingElement', { configurable: true, get: () => document.documentElement })
}
Object.defineProperties(Element.prototype, {
  scrollIntoView: { configurable: true, writable: true, value() {} },
  getAnimations: { configurable: true, writable: true, value: () => [] }
})
beforeEach(() => {
  localStorage.clear()
  sessionStorage.clear()
  // jsdom has no ResizeObserver; geometry remains a browser-level check.
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  vi.stubGlobal('fetch', vi.fn(() => Promise.reject(new Error('Unexpected network request: mock the API boundary in behavior tests'))))
})
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); document.body.innerHTML = '' })

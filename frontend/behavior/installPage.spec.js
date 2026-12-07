import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { deferred } from '../test-support/factories.js'

let listeners, documentListeners
beforeEach(() => {
  vi.resetModules()
  listeners = vi.spyOn(window, 'addEventListener')
  documentListeners = vi.spyOn(document, 'addEventListener')
})
afterEach(() => {
  for (const [type, listener] of listeners.mock.calls) window.removeEventListener(type, listener)
  for (const [type, listener] of documentListeners.mock.calls) document.removeEventListener(type, listener)
})
async function render({ ios = false, standalone = false } = {}) {
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(ios ? 'iPhone Safari' : 'Android Chrome Mobile')
  const display = { matches: standalone, addEventListener: vi.fn() }
  vi.stubGlobal('matchMedia', query => query === '(display-mode: standalone)' ? display : { matches: true, addEventListener: vi.fn() })
  const install = await import('../src/utils/pwaInstall.js')
  const { default: component } = await import('../src/pages/install/index.vue')
  const wrapper = mount(component, { attachTo: document.body, global: { stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: { template: '<a><slot /></a>' } } } })
  function offer(outcome = 'accepted', prompt = vi.fn(async () => {})) {
    const event = Object.assign(new Event('beforeinstallprompt'), { prompt, userChoice: Promise.resolve({ outcome }) })
    window.dispatchEvent(event)
    return event
  }
  return { wrapper, install, offer, display }
}

it('阅读安装说明和返回网页版不会调用系统安装', async () => {
  const { wrapper, install, offer } = await render()
  const event = offer()
  await flushPromises()
  expect(wrapper.text()).toContain('安装方法')
  expect(wrapper.text()).toContain('直接使用网页版')
  await wrapper.get('a').trigger('click')
  expect(install.pwaInstallState.installed).toBe(false)
  expect(event.prompt).not.toHaveBeenCalled()
  expect(fetch).not.toHaveBeenCalled()
  wrapper.unmount()
})

it.each([390, 1440])('安装页在%s起步跨断点保留安装入口且不触发系统提示', async width => {
  const originalWidth = window.innerWidth
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  const { wrapper, install } = await render()
  try {
    const prompt = vi.fn()
    window.dispatchEvent(Object.assign(new Event('beforeinstallprompt'), { prompt, userChoice: new Promise(() => {}) })); await flushPromises()
    const button = wrapper.get('.install-now').element
    button.focus()
    const phase = install.pwaInstallState.phase
    for (const nextWidth of [640, 641, 767, 768, 1080, 1081, width]) {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: nextWidth })
      window.dispatchEvent(new Event('resize')); await flushPromises()
      expect(wrapper.get('.install-now').element).toBe(button)
      expect(document.activeElement).toBe(button)
      expect(install.pwaInstallState.phase).toBe(phase)
      expect(wrapper.findAll('.install-now')).toHaveLength(1)
    }
    expect(prompt).not.toHaveBeenCalled()
    expect(install.pwaInstallState.installed).toBe(false)
  } finally {
    wrapper.unmount()
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: originalWidth })
  }
})

it.each(['accepted', 'dismissed', 'failed', 'unavailable'])('%s 使用真实结果而不伪造安装', async outcome => {
  const { wrapper, install, offer } = await render()
  if (outcome !== 'unavailable') offer(outcome, vi.fn(async () => { if (outcome === 'failed') throw new Error('native failed') }))
  if (outcome !== 'unavailable') await wrapper.get('.install-now').trigger('click')
  else await install.requestPwaInstall()
  await flushPromises()
  expect(install.pwaInstallState.installed).toBe(false)
  expect(wrapper.find('.installed-banner').exists()).toBe(false)
  expect(wrapper.get('.shortcut-permission-help').element.open).toBe(outcome === 'failed')
  if (outcome === 'accepted') expect(wrapper.get('.install-feedback').text()).toContain('正在等待系统完成安装')
  if (outcome === 'dismissed') {
    expect(wrapper.get('.install-feedback').text()).toContain('本次安装已取消')
    offer()
    await flushPromises()
    expect(wrapper.find('.install-now').exists()).toBe(true)
  }
  wrapper.unmount()
})

it('accepted 后 appinstalled 才完成，普通窗口不宣称从桌面运行', async () => {
  const { wrapper, install, offer, display } = await render()
  offer()
  await wrapper.get('.install-now').trigger('click'); await flushPromises()
  expect(install.pwaInstallState.installed).toBe(false)
  window.dispatchEvent(new Event('appinstalled')); await flushPromises()
  expect(wrapper.get('.installed-banner').text()).toContain('系统已确认 YuanHub 安装完成')
  expect(wrapper.text()).not.toContain('你现在正从桌面版 YuanHub 运行')
  display.matches = true
  window.dispatchEvent(new Event('pageshow')); await flushPromises()
  expect(wrapper.get('.installed-banner').text()).toContain('你现在正从桌面版 YuanHub 运行')
  wrapper.unmount()
})

it('原生提示未结束时禁止重复调用，接受后显示等待安装', async () => {
  const { wrapper, install, offer } = await render()
  const pending = deferred()
  const event = offer('accepted', vi.fn(() => pending.promise))
  await wrapper.get('.install-now').trigger('click')
  expect(wrapper.get('.install-now').attributes('disabled')).toBeDefined()
  await wrapper.get('.install-now').trigger('click')
  expect(event.prompt).toHaveBeenCalledTimes(1)
  pending.resolve(); await flushPromises()
  expect(install.pwaInstallState.phase).toBe('waiting-for-install')
  expect(event.prompt).toHaveBeenCalledTimes(1)
  expect(wrapper.get('.install-feedback').text()).toContain('正在等待系统完成安装')
  wrapper.unmount()
})

it('iOS 显示 Safari 分享路径，只有独立运行后才确认', async () => {
  const { wrapper, display } = await render({ ios: true })
  expect(wrapper.text()).toContain('打开 Safari 的“分享”菜单')
  expect(wrapper.text()).not.toContain('立即添加到桌面')
  window.dispatchEvent(new Event('focus')); await flushPromises()
  expect(wrapper.find('.installed-banner').exists()).toBe(false)
  display.matches = true
  document.dispatchEvent(new Event('visibilitychange')); await flushPromises()
  expect(wrapper.get('.installed-banner').text()).toContain('你现在正从桌面版 YuanHub 运行')
  wrapper.unmount()
})

it('已经从桌面打开时显示独立运行状态，不显示安装按钮', async () => {
  const { wrapper } = await render({ ios: true, standalone: true })
  expect(wrapper.get('.installed-banner').text()).toContain('你现在正从桌面版 YuanHub 运行')
  expect(wrapper.find('.install-now').exists()).toBe(false)
  expect(fetch).not.toHaveBeenCalled()
  wrapper.unmount()
})

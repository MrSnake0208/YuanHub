import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { nextTick } from 'vue'
import { compileScript, parse } from 'vue/compiler-sfc'

let runnerImport
beforeAll(async () => {
  // 加载 Vite 时让 esbuild 使用与 Node TextEncoder 相同的 Uint8Array。
  vi.stubGlobal('Uint8Array', new TextEncoder().encode('').constructor)
  try { ({ runnerImport } = await import('vite')) } finally { vi.unstubAllGlobals() }
})

// 使用宣传站的 public 根，组件与安装事件共用本次加载的状态实例。
async function loadPromo() {
  const { module } = await runnerImport('/src/PromoInstallPrompt.vue', {
    root: 'promo-site',
    plugins: [{
      name: 'promo-install',
      transform(source, filename) {
        if (!filename.endsWith('/PromoInstallPrompt.vue')) return
        const { descriptor } = parse(source, { filename })
        const { content } = compileScript(descriptor, {
          id: 'promo-install', inlineTemplate: true, templateOptions: { transformAssetUrls: { includeAbsolute: true } }
        })
        return content + "\nexport { initPwaInstall } from './pwaInstall.js'"
      }
    }]
  })
  return module
}

let addListener, documentListener
beforeEach(() => {
  vi.useFakeTimers()
  addListener = vi.spyOn(window, 'addEventListener')
  documentListener = vi.spyOn(document, 'addEventListener')
})

afterEach(() => {
  // Each case imports a new real singleton; remove the old page's global listeners.
  for (const [type, listener] of addListener.mock.calls) {
    if (['beforeinstallprompt', 'appinstalled', 'storage', 'focus', 'pageshow', 'keydown'].includes(type)) window.removeEventListener(type, listener)
  }
  for (const [type, listener] of documentListener.mock.calls) if (type === 'visibilitychange') document.removeEventListener(type, listener)
})

async function browser({ ios = false, mobile = true, standalone = false, suppressed = false } = {}) {
  const media = new Map()
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(ios ? 'iPhone Safari' : 'Desktop Chromium')
  vi.stubGlobal('matchMedia', query => {
    if (!media.has(query)) media.set(query, {
      matches: query === '(display-mode: standalone)' ? standalone : mobile,
      listeners: new Set(),
      addEventListener(type, listener) { if (type === 'change') this.listeners.add(listener) },
      removeEventListener(type, listener) { if (type === 'change') this.listeners.delete(listener) },
      setMatches(matches) {
        this.matches = matches
        for (const listener of this.listeners) listener({ matches })
      }
    })
    return media.get(query)
  })
  if (suppressed) localStorage.setItem('yuanhub:pwa-install-auto-suppressed:v1', '1')
  const install = await loadPromo()
  install.initPwaInstall()
  function offer(outcome = 'accepted', prompt = vi.fn(async () => {})) {
    const event = Object.assign(new Event('beforeinstallprompt', { cancelable: true }), {
      prompt, userChoice: Promise.resolve({ outcome })
    })
    window.dispatchEvent(event)
    return event
  }
  return { install, offer, media }
}

async function reveal() {
  await vi.advanceTimersByTimeAsync(1800)
  await nextTick()
}

async function promo(context, open = false) {
  const host = mount(context.install.default, { props: {
    open,
    'onUpdate:open': value => host.setProps({ open: value })
  } })
  return { ...context, host }
}

it('宣传站停止自动推广后手动面板仍可打开，接受后普通窗口不冒充桌面运行', async () => {
  const context = await promo(await browser({ suppressed: true }))
  const event = context.offer()
  await reveal()
  expect(context.host.find('aside').exists()).toBe(false)
  await context.host.setProps({ open: true })
  expect(context.host.get('img').attributes('src')).toBe('/pwa/icon-192.png')
  expect(context.host.get('.promo-install-title').text()).toBe('先把 YuanHub 保存到桌面')
  await context.host.get('.promo-install-primary').trigger('click')
  await flushPromises()
  expect(event.prompt).toHaveBeenCalledTimes(1)
  expect(context.host.find('aside').exists()).toBe(false)
  await context.host.setProps({ open: true })
  expect(context.host.text()).not.toContain('当前已经以独立窗口运行')
  expect(context.host.get('.promo-install-primary').text()).toBe('查看添加方法')
})

it('宣传站自动邀请失败后保留恢复指南，收起指南不会关闭面板', async () => {
  const context = await promo(await browser())
  context.offer('dismissed', vi.fn(async () => { throw new Error('permission denied') }))
  await reveal()
  await context.host.get('.promo-install-primary').trigger('click')
  await flushPromises()
  expect(context.host.find('aside').exists()).toBe(true)
  expect(context.host.get('.promo-install-permission').text()).toContain('权限/其他权限')
  await context.host.get('.promo-install-primary').trigger('click')
  expect(context.host.find('.promo-install-guide').exists()).toBe(false)
  expect(context.host.find('aside').exists()).toBe(true)
})

it('宣传站 iOS 手动打开显示分享教程；真实 standalone 才显示独立窗口文案', async () => {
  const context = await promo(await browser({ ios: true }))
  await reveal()
  expect(context.host.find('aside').exists()).toBe(false)
  await context.host.setProps({ open: true })
  expect(context.host.get('.promo-install-guide').text()).toContain('“分享”菜单')
  expect(context.host.text()).not.toContain('立即添加')
  context.media.get('(display-mode: standalone)').setMatches(true)
  await nextTick()
  expect(context.host.get('.promo-install-title').text()).toBe('YuanHub 已从桌面打开')
  expect(context.host.find('.promo-install-guide').exists()).toBe(false)
})

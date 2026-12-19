import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter } from 'vue-router'
import VersionUpdateBanner from '../src/components/VersionUpdateBanner.vue'
import { getFrontendDeployMeta } from '../src/api/system.js'
import { MIN_VERSION_CHECK_GAP_MS } from '../src/utils/versionCheck.js'

vi.mock('../src/api/system.js', () => ({ getFrontendDeployMeta: vi.fn() }))
vi.mock('../src/config/buildInfo.js', () => ({
  productVersion: '0.0.1-beta.4',
  FALLBACK_PRODUCT_VERSION: '0.0.0-dev'
}))

function setVisibility(state) {
  Object.defineProperty(document, 'visibilityState', { configurable: true, value: state })
}

let router
async function mountBanner() {
  router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: { render: () => null } }]
  })
  await router.push('/')
  const wrapper = mount(VersionUpdateBanner, { global: { plugins: [router] } })
  await flushPromises()
  return wrapper
}

async function navigate(path, elapsed = MIN_VERSION_CHECK_GAP_MS) {
  await vi.advanceTimersByTimeAsync(elapsed)
  await router.push(path)
  await flushPromises()
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'Date'] })
  vi.stubEnv('VITE_ENABLE_VERSION_CHECK', 'true')
  getFrontendDeployMeta.mockReset()
  setVisibility('visible')
})

afterEach(() => {
  vi.unstubAllEnvs()
})

describe('VersionUpdateBanner 全局更新提示', () => {
  it('服务器版本与当前构建一致时不显示横幅', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.4' })
    const wrapper = await mountBanner()
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
    expect(wrapper.find('.version-update').exists()).toBe(false)
  })

  it('版本不同时只显示一个横幅，包含文案、版本对比与刷新按钮', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.5' })
    const wrapper = await mountBanner()

    const banners = wrapper.findAll('.version-update')
    expect(banners).toHaveLength(1)
    const banner = banners[0]
    expect(banner.attributes('role')).toBe('status')
    expect(banner.attributes('aria-live')).toBe('polite')
    expect(banner.text()).toContain('YuanHub 已发布新版本')
    expect(banner.text()).toContain('请刷新页面')
    expect(banner.text()).toContain('0.0.1-beta.4 → 0.0.1-beta.5')
    expect(wrapper.get('.version-update__action').text()).toBe('立即刷新')
  })

  it('缺少 version 时不提示，之后接口恢复正常再提示', async () => {
    getFrontendDeployMeta.mockResolvedValue({ commit: 'abc1234' })
    const wrapper = await mountBanner()
    expect(wrapper.find('.version-update').exists()).toBe(false)

    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.6' })
    await navigate('/today')
    const banner = wrapper.get('.version-update')
    expect(banner.text()).toContain('0.0.1-beta.4 → 0.0.1-beta.6')
    expect(wrapper.findAll('.version-update')).toHaveLength(1)
  })

  it('版本接口失败时静默：不显示横幅、不抛错，业务其他部分不受影响', async () => {
    getFrontendDeployMeta.mockRejectedValue(new Error('503 deploy-meta 暂不可用'))
    const wrapper = await mountBanner()
    expect(wrapper.find('.version-update').exists()).toBe(false)
    await navigate('/today')
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(2)
  })

  it('点击“立即刷新”只调用 location.reload，不清除本地数据', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.5' })
    const reload = vi.fn()
    vi.stubGlobal('location', { reload })
    localStorage.setItem('yuanhub:test-key', 'keep-me')
    const wrapper = await mountBanner()

    await wrapper.get('.version-update__action').trigger('click')
    expect(reload).toHaveBeenCalledTimes(1)
    expect(localStorage.getItem('yuanhub:test-key')).toBe('keep-me')
  })

  it('停留页面不轮询，成功切页按最小间隔检查', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.4' })
    await mountBanner()
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(MIN_VERSION_CHECK_GAP_MS * 6)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
    await navigate('/today', 0)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(2)
    await navigate('/cart', MIN_VERSION_CHECK_GAP_MS - 1)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(2)
    await navigate('/operator', 1)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(3)
  })

  it('恢复可见和未成功的导航都不触发检查', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.4' })
    await mountBanner()
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(MIN_VERSION_CHECK_GAP_MS)
    setVisibility('hidden')
    document.dispatchEvent(new Event('visibilitychange'))
    setVisibility('visible')
    document.dispatchEvent(new Event('visibilitychange'))
    await flushPromises()
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
    await navigate('/', 0)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
    await navigate('/today', 0)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(2)
  })

  it('检测到新版本后切页不再请求', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.5' })
    const wrapper = await mountBanner()
    expect(wrapper.find('.version-update').exists()).toBe(true)
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)

    await navigate('/today')
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(1)
  })

  it('组件卸载后移除路由监听，不再请求', async () => {
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.4' })
    const wrapper = await mountBanner()
    const before = getFrontendDeployMeta.mock.calls.length

    wrapper.unmount()
    await navigate('/today')
    expect(getFrontendDeployMeta).toHaveBeenCalledTimes(before)
  })

  it('显式关闭版本检测时不发请求也不显示横幅', async () => {
    vi.stubEnv('VITE_ENABLE_VERSION_CHECK', 'false')
    getFrontendDeployMeta.mockResolvedValue({ version: '0.0.1-beta.5' })
    const wrapper = await mountBanner()
    expect(getFrontendDeployMeta).not.toHaveBeenCalled()
    expect(wrapper.find('.version-update').exists()).toBe(false)
  })
})

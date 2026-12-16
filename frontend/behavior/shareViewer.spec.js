import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { defineComponent } from 'vue'
import { flushPromises, mount } from '@vue/test-utils'
import * as userApi from '../src/api/user.js'
import { auth } from '../src/store/auth.js'
import { loadInstanceFeatures } from '../src/config/instanceFeatures.js'
import { viewOperatorShare, viewStarShare } from '../src/api/shareView.js'
import { useShareViewer } from '../src/composables/useShareViewer.js'
import { deferred } from '../test-support/factories.js'
import { parseShareLink } from '../src/utils/shareLink.js'

const code = '550e8400-e29b-41d4-a716-446655440000'
const accessToken = 'fixture.' + btoa(JSON.stringify({ exp: Date.now() + 3_600_000 })) + '.fixture'
const response = data => ({ ok: true, status: 200, json: async () => ({ status_code: 200, data }) })
async function configure(enabled) {
  fetch.mockResolvedValueOnce(response({
    revision: 'fixture', schema_version: 1,
    features: { onlineShare: 'full', shareOperatorBox: enabled, shareStarBag: true, publicMediaUpload: false, externalAnalysis: false, crossUserVisibility: false }
  }))
  await loadInstanceFeatures()
}
function render(view = 'operator') {
  return mount(defineComponent({
    setup: () => useShareViewer(view, () => code, view === 'operator' ? viewOperatorShare : viewStarShare),
    template: '<div>{{ share?.game }} {{ status }} {{ loadError }}</div>'
  }))
}
beforeEach(async () => {
  await configure(true)
  fetch.mockClear()
})
afterEach(async () => {
  auth.accessToken = ''
  auth.userInfo = null
  fetch.mockReset().mockResolvedValueOnce(response(null))
  await loadInstanceFeatures()
})

it('只接受本站完整链接，拒绝认证信息、端口和路径归一化', () => {
  const path = '/operator/share#code=' + code
  expect(parseShareLink(location.origin + path)).toEqual({ view: 'operator', token: code })
  for (const origin of ['//127.0.0.1', 'http://user@127.0.0.1', 'http://127.0.0.1:80', 'http://127.0.0.1/x/..', 'http://127.0.0.1.evil.test']) {
    expect(parseShareLink(origin + path)).toBeNull()
  }
})

it('正文只发送码，只有登录 BOX 带本站头，不携带 Cookie 或重放', async () => {
  fetch.mockResolvedValue(response({ game: '如鸢' }))
  await viewOperatorShare(code, undefined, accessToken)
  await viewStarShare(code)
  await viewOperatorShare(code)
  for (const [index, [url, options]] of fetch.mock.calls.entries()) {
    expect(url).toBe('/v1/' + (index === 1 ? 'star' : 'operator') + '/share/view')
    expect(options).toMatchObject({
      method: 'POST', body: JSON.stringify({ code }), cache: 'no-store', credentials: 'omit',
      redirect: 'error', referrerPolicy: 'no-referrer'
    })
    expect(options.headers.Authorization).toBe(index === 0 ? 'Bearer ' + accessToken : undefined)
  }
  fetch.mockResolvedValueOnce({ ok: false, status: 401, json: async () => ({}) })
  await expect(viewOperatorShare(code, undefined, accessToken)).rejects.toMatchObject({ status: 401 })
  await expect(viewOperatorShare('bad')).rejects.toMatchObject({ code: 'share_not_found' })
  expect(fetch).toHaveBeenCalledTimes(4)
})

it('身份切换和同用户重新登录整份重读，迟到的增强结果丢弃', async () => {
  auth.userInfo = { id: 'viewer' }
  auth.accessToken = accessToken
  const late = deferred()
  fetch.mockReturnValueOnce(late.promise).mockResolvedValueOnce(response({ game: 'guest' })).mockResolvedValueOnce(response({ game: 'new' }))
  const wrapper = render()
  expect(fetch.mock.calls[0][1].headers.Authorization).toBe('Bearer ' + accessToken)
  auth.accessToken = ''
  auth.userInfo = null
  await flushPromises()
  expect(fetch.mock.calls[0][1].signal.aborted).toBe(true)
  expect(fetch.mock.calls[1][1].headers.Authorization).toBeUndefined()
  late.resolve(response({ game: 'late' }))
  await flushPromises()
  expect(wrapper.text()).toContain('guest')
  auth.userInfo = { id: 'viewer' }
  auth.accessToken = accessToken
  expect(wrapper.vm.share).toBeNull()
  await flushPromises()
  expect(wrapper.text()).toContain('new')
  expect(fetch).toHaveBeenCalledTimes(3)
  wrapper.unmount()
})

it('本站毫秒时间到期立即撤掉自动计算值，只按游客重新读取一次', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] })
  auth.userInfo = { id: 'viewer' }
  auth.accessToken = 'fixture.' + btoa(JSON.stringify({ exp: Date.now() + 5000 })) + '.fixture'
  const guest = deferred()
  fetch.mockResolvedValueOnce(response({ game: 'enhanced' })).mockReturnValueOnce(guest.promise)
  const wrapper = render()
  await flushPromises()
  expect(wrapper.text()).toContain('enhanced')
  await vi.advanceTimersByTimeAsync(5000)
  expect(wrapper.vm.share).toBeNull()
  expect(fetch).toHaveBeenCalledTimes(2)
  expect(fetch.mock.calls[1][1].headers.Authorization).toBeUndefined()
  guest.resolve(response({ game: 'guest' }))
  await flushPromises()
  expect(wrapper.text()).toContain('guest')
  wrapper.unmount()
})

it('隐藏清空，恢复重读，开关关闭立即撤下，禁用后不能提交', async () => {
  fetch.mockResolvedValue(response({ game: 'visible' }))
  const wrapper = render()
  await flushPromises()
  expect(wrapper.text()).toContain('visible')
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true)
  document.dispatchEvent(new Event('visibilitychange'))
  expect(wrapper.vm.share).toBeNull()
  hidden.mockReturnValue(false)
  document.dispatchEvent(new Event('visibilitychange'))
  await flushPromises()
  expect(fetch).toHaveBeenCalledTimes(2)
  await configure(false)
  expect(wrapper.vm.share).toBeNull()
  await expect(viewOperatorShare(code)).rejects.toMatchObject({ code: 'feature_disabled' })
  expect(fetch).toHaveBeenCalledTimes(3)
  wrapper.unmount()
})

it('预渲染和隐藏时不读分享，站点配置过期后保留展示且不轮询', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'Date'] })
  await configure(true)
  fetch.mockClear().mockResolvedValue(response({ game: 'visible' }))
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true)
  const wrapper = render('star')
  expect(fetch).not.toHaveBeenCalled()
  hidden.mockReturnValue(false)
  document.dispatchEvent(new Event('visibilitychange'))
  document.dispatchEvent(new Event('prerenderingchange'))
  await flushPromises()
  expect(wrapper.text()).toContain('visible')
  await vi.advanceTimersByTimeAsync(300001)
  expect(wrapper.vm.share.game).toBe('visible')
  expect(fetch).toHaveBeenCalledTimes(1)
  wrapper.unmount()
})


it('登出等待撤销时立即清屏且不携旧凭证重读', async () => {
  const pending = deferred()
  vi.spyOn(userApi, 'endSession').mockReturnValueOnce(pending.promise)
  auth.userInfo = { id: 'viewer' }
  auth.accessToken = accessToken
  auth.refreshToken = 'fixture'
  fetch.mockResolvedValue(response({ game: 'visible' }))
  const wrapper = render()
  await flushPromises()
  expect(wrapper.vm.share.game).toBe('visible')
  const logout = auth.logout(location.href)
  expect(wrapper.vm.share).toBeNull()
  await flushPromises()
  expect(fetch).toHaveBeenCalledTimes(1)
  pending.resolve()
  await logout
  await flushPromises()
  expect(fetch).toHaveBeenCalledTimes(2)
  expect(fetch.mock.calls[1][1].headers.Authorization).toBeUndefined()
  wrapper.unmount()
})

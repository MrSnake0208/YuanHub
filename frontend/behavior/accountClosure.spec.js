import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { deferred } from '../test-support/factories.js'
import router, { authGuard } from '@/router/index.js'
import { routes } from '@/router/routes.js'
import { auth, init, setTokens } from '@/store/auth.js'
import { request } from '@/api/request.js'
import Closure from '@/pages/user/closure.vue'
import Login from '@/pages/user/login.vue'

const path = '/account/closure'
const tokens = id => ({ token: 'access-' + id, refresh_token: 'refresh-' + id, user_info: { id } })
const open = { state: 'open', email_masked: 'p***@example.com', accounts: [], share_count: 0, connection_count: 0 }
const cooling = { ...open, state: 'cooling', deadline: new Date(Date.now() + 3600000).toISOString() }
const reply = data => Response.json({ status_code: 200, data })
const closing = () => Response.json({ error: { code: 'account_closing' } }, { status: 403 })
let navigation

beforeEach(async () => {
  await auth.logout(null, false)
  await init()
  navigation = createRouter({
    history: createMemoryHistory(),
    routes: routes.map(route => ({
      ...route, component: ({ login: Login, 'account-closure': Closure })[route.name] || { template: '<div />' }
    }))
  })
  navigation.beforeEach(authGuard)
  vi.spyOn(router, 'replace').mockImplementation(target => navigation.replace(target))
})

async function page(target = path) {
  await navigation.push(target)
  const wrapper = mount(RouterView, {
    global: { plugins: [navigation], directives: { reveal: {} }, stubs: { DocumentLinks: true, BetaNotice: true, SiteFiling: true } }
  })
  await flushPromises()
  return wrapper
}

async function verification() {
  setTokens(tokens('a'))
  fetch.mockResolvedValueOnce(reply(open))
  const wrapper = await page()
  expect(wrapper.text()).toContain('账号和全部设置')
  expect(wrapper.text()).not.toContain('立即失效')
  await wrapper.get('.is-danger-line').trigger('click')
  await wrapper.get('#closure-password').setValue('fixture-password')
  await wrapper.get('#closure-code').setValue('AB1234')
  return wrapper
}

it('冷静期登录忽略回跳，不取管理权限，公开页也回到注销页，撤销后恢复访问', async () => {
  const wrapper = await page('/login?redirect=/cart')
  fetch.mockResolvedValueOnce(reply({ ...tokens('a'), closure_deadline: cooling.deadline }))
    .mockResolvedValueOnce(reply(cooling))
  await wrapper.get('#login-email').setValue('player@example.com')
  await wrapper.get('#login-password').setValue('fixture-password')
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(navigation.currentRoute.value.path).toBe(path)
  expect(fetch.mock.calls.map(([url]) => url)).toEqual(['/user/login', '/user/closure'])
  await navigation.push('/cart')
  expect(navigation.currentRoute.value.path).toBe(path)
  fetch.mockResolvedValueOnce(reply({ state: 'open' }))
  await wrapper.get('.is-solid').trigger('click')
  await flushPromises()
  expect(fetch.mock.calls.at(-1)[1].method).toBe('DELETE')
  expect(auth.isClosing).toBe(false)
  expect(navigation.currentRoute.value.path).toBe('/user/profile')
  expect(navigation.options.history.state.closureCancelled).toBe(true)
  expect(JSON.parse(localStorage.getItem('yh_auth')).closureDeadline).toBeUndefined()
})

it('并发 403 account_closing 只跳转一次，不刷新权限也不重放', async () => {
  setTokens(tokens('a'))
  await navigation.push('/user/profile')
  fetch.mockImplementation(async () => closing())
  const results = await Promise.allSettled(['/user/a', '/user/b'].map(url => request(url, { auth: true })))
  await flushPromises()
  expect(results.map(result => result.reason?.code)).toEqual(['account_closing', 'account_closing'])
  expect(fetch).toHaveBeenCalledTimes(2)
  expect(router.replace).toHaveBeenCalledExactlyOnceWith(path)
  expect(navigation.currentRoute.value.path).toBe(path)
})

it('申请只提交一次，保留已提交页，清掉登录和快照且不发远端登出', async () => {
  const wrapper = await verification()
  const pending = deferred()
  fetch.mockReturnValueOnce(pending.promise)
  expect(localStorage.getItem('yh:read-session:')).toBeTruthy()
  await wrapper.get('form').trigger('submit')
  await wrapper.get('form').trigger('submit')
  expect(wrapper.get('.is-danger').element.disabled).toBe(true)
  pending.resolve(reply(cooling))
  await flushPromises()
  expect(fetch.mock.calls.map(([url, options]) => [url, options.method])).toEqual([['/user/closure', 'GET'], ['/user/closure', 'POST']])
  expect(auth.isLoggedIn).toBe(false)
  expect(auth.userInfo).toBeNull()
  expect(localStorage.getItem('yh_auth')).toBeNull()
  expect(localStorage.getItem('yh:read-session:')).toBeNull()
  expect(navigation.currentRoute.value.path).toBe(path)
  expect(wrapper.text()).toContain('注销已提交')
})

it('验证码业务 401 留在原字段，提交断网后只查一次，旧会话被拒绝时提示重新登录', async () => {
  const wrapper = await verification()
  fetch.mockResolvedValueOnce(Response.json({ status_code: 401, message: '验证码错误或已过期' }))
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(wrapper.get('#code-error').text()).toContain('验证码错误')
  expect(auth.isLoggedIn).toBe(true)
  fetch.mockRejectedValueOnce(new TypeError('offline')).mockResolvedValueOnce(Response.json({}, { status: 401 }))
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(fetch.mock.calls.map(([, options]) => options.method)).toEqual(['GET', 'POST', 'POST', 'GET'])
  expect(wrapper.text()).toContain('请重新登录查看结果')
  expect(auth.isLoggedIn).toBe(false)
})

it('刷新未带截止时间、换账号和旧请求迟到都不会锁住当前账号', async () => {
  setTokens({ ...tokens('a'), closure_deadline: cooling.deadline })
  fetch.mockResolvedValueOnce(reply(tokens('a')))
  expect(await auth.refresh()).toBe(true)
  expect(auth.isClosing).toBe(false)
  const late = deferred()
  fetch.mockReturnValueOnce(late.promise)
  const old = request('/user/old', { auth: true }).catch(error => error)
  await flushPromises()
  setTokens({ ...tokens('a'), closure_deadline: cooling.deadline })
  setTokens(tokens('b'))
  late.resolve(closing())
  await old
  expect(auth.userInfo.id).toBe('b')
  expect(auth.isClosing).toBe(false)
  await navigation.push('/user/profile')
  expect(navigation.currentRoute.value.path).toBe('/user/profile')
})

it('提交期间切换账号后丢弃旧结果，不能注销新会话或复用原表单', async () => {
  const wrapper = await verification()
  const pending = deferred()
  fetch.mockReturnValueOnce(pending.promise)
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  fetch.mockResolvedValueOnce(reply({ ...open, email_masked: 'b***@example.com' }))
  setTokens(tokens('b'))
  await flushPromises()
  pending.resolve(reply(cooling))
  await flushPromises()
  expect(auth.accessToken).toBe('access-b')
  expect(auth.isClosing).toBe(false)
  expect(wrapper.text()).toContain('b***@example.com')
  expect(wrapper.find('#closure-password').exists()).toBe(false)
})

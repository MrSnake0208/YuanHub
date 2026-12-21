import { beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises, RouterLinkStub } from '@vue/test-utils'
import Register from '../src/pages/user/register.vue'
import AccountChoices from '../src/components/account/AccountChoices.vue'
import { accountChoices, clearChoices, refreshChoices } from '../src/store/accountChoices.js'
import { auth } from '../src/store/auth.js'
import { parseShareLink } from '../src/utils/shareLink.js'
import { request } from '../src/api/request.js'
import { getDocuments } from '../src/api/consent.js'
import { dialog } from '../src/utils/dialog.js'

const push = vi.hoisted(() => vi.fn())
vi.mock('vue-router', () => ({ useRoute: () => ({ query: {} }), useRouter: () => ({ push }) }))
vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ userInfo: { id: 'alice' }, accessToken: 'session', refresh: vi.fn(), refreshAdminAccess: vi.fn() }) }
})
vi.mock('../src/store/beta.js', () => ({ beta: { setIdentity: vi.fn(), requireAccess: vi.fn(async () => true) } }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn(async () => true) } }))
const mountChoices = () => mount(AccountChoices, { global: { stubs: { Teleport: true } } })
const register = () => mount(Register, { global: { stubs: { AuthLayout: { template: '<div><slot/></div>' }, RouterLink: RouterLinkStub, BetaNotice: true } } })
const terms = { kind: 'S', id: 'v1', summary: '本次服务约定' }
const privacy = { kind: 'P', id: 'p2', summary: '说明本单用途' }
const docs = { enabled: true, contact: 'support@example.com', terms, privacy, required_at: '2026-01-01T00:00:00Z' }
const state = { enabled: true, restricted: true, review: ['tools'], version: '"original"', accepted: false, adult: false }
const notice = { challenge: 'challenge', terms: terms.id, privacy: privacy.id }
const receipt = { receipt: 'proof', terms: terms.id, privacy: privacy.id }
const start = { notice, flow: 'flow', lookup: 'lookup' }
const ok = data => Promise.resolve({ ok: true, status: 200, json: async () => ({ status_code: 200, data }) })
const error = (status, code) => Promise.resolve({ ok: false, status, json: async () => ({ error: { code } }) })
const button = (wrapper, title) => wrapper.findAll('button').find(item => item.text().includes(title))
const response = data => fetch.mockImplementationOnce(() => ok(data))

beforeEach(() => {
  vi.clearAllMocks()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  clearChoices()
  auth.userInfo = { id: 'alice' }
  auth.accessToken = 'session'
  auth.refreshToken = 'refresh'
  auth.sessionGeneration = 1
})
async function fill(wrapper) {
  await wrapper.get('#register-username').setValue('tester')
  await wrapper.get('#register-password').setValue('fixture-password')
  await wrapper.get('#register-confirm').setValue('fixture-password')
  await wrapper.get('#register-code').setValue('ABC123')
}
async function getCode({ uncheckedFirst = false } = {}) {
  response(docs)
  const wrapper = register()
  await flushPromises()
  await wrapper.get('#register-email').setValue('owner@example.com')
  expect(wrapper.get('.code-btn').element.disabled).toBe(false)
  expect(wrapper.findAll('input[type=checkbox]')).toHaveLength(1)
  expect(wrapper.get('#registration-terms').element.checked).toBe(false)
  expect(wrapper.get('.agree-label a[href$="/P/versions/p2"]').attributes('target')).toBe('_blank')
  response(start)
  response(receipt)
  if (uncheckedFirst) {
    await wrapper.get('.code-btn').trigger('click')
    await flushPromises()
    expect(fetch.mock.calls.map(([url]) => url)).toEqual(['/v1/public/documents'])
    expect(wrapper.get('#registration-terms').attributes('aria-invalid')).toBe('true')
    expect(wrapper.get('#registration-terms').element.checked).toBe(false)
    await wrapper.get('#registration-terms').setValue(true)
    fetch.mockImplementationOnce(() => error(422, 'registration_precondition_missing'))
    response({})
    await wrapper.get('.code-btn').trigger('click')
    await flushPromises()
    expect(wrapper.get('[type="submit"]').element.disabled).toBe(true)
    response(docs)
    await wrapper.get('.uncertain-alert button').trigger('click')
    await flushPromises()
    response({ ...start, flow: 'retry-flow' })
    response(receipt)
    expect(wrapper.get('#registration-terms').element.checked).toBe(false)
    expect(wrapper.get('.code-btn').element.disabled).toBe(false)
  }
  await wrapper.get('#registration-terms').setValue(true)
  response({})
  await wrapper.get('.code-btn').trigger('click')
  await flushPromises()
  return wrapper
}

it('未勾选时发码不代用户声明成年，注册提交时同时确认年龄和协议，凭据只在请求体中', async () => {
  const wrapper = await getCode({ uncheckedFirst: true })
  expect(fetch.mock.calls.map(([url]) => url)).toEqual([
    '/v1/public/documents', '/user/registration/start', '/user/registration/display',
    '/user/sendRegistrationToken', '/user/registration/cancel', '/v1/public/documents',
    '/user/registration/start', '/user/registration/display', '/user/sendRegistrationToken'
  ])
  const send = JSON.parse(fetch.mock.calls[3][1].body)
  expect(send.confirmation).toMatchObject({ generation: 0, flow: 'flow', adult: true, notice: receipt })
  expect(send.confirmation).not.toHaveProperty('accept_terms')
  const retry = JSON.parse(fetch.mock.calls[8][1].body)
  expect(retry.confirmation).toMatchObject({ generation: 0, flow: 'retry-flow', adult: true, notice: receipt })
  expect(retry.confirmation).not.toHaveProperty('accept_terms')
  await fill(wrapper)
  await wrapper.get('#registration-terms').setValue(false)
  expect(wrapper.get('[type="submit"]').element.disabled).toBe(false)
  await wrapper.get('form').trigger('submit')
  expect(wrapper.get('#registration-terms').attributes('aria-invalid')).toBe('true')
  expect(fetch).toHaveBeenCalledTimes(9)
  await wrapper.get('#registration-terms').setValue(true)
  response({ id: 'created' })
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  const [url, config] = fetch.mock.calls[9]
  expect(url).toBe('/user/register')
  expect(JSON.parse(config.body).confirmation).toMatchObject({ generation: 1, flow: 'retry-flow', notice: receipt, adult: true, accept_terms: true })
  for (const [, opts] of fetch.mock.calls) {
    expect(opts).toMatchObject({ cache: 'no-store', redirect: 'error', credentials: 'omit' })
    expect(opts.headers?.Authorization).toBeUndefined()
  }
  expect(push).toHaveBeenCalledOnce()
  wrapper.unmount()
})

it('更换邮箱取消旧流程并清除发码代次和勾选', async () => {
  const wrapper = await getCode()
  await fill(wrapper)
  response({})
  await wrapper.get('#register-email').setValue('other@example.com')
  expect(wrapper.get('#register-code').element.value).toBe('')
  expect(wrapper.get('#registration-terms').element.checked).toBe(false)
  expect(fetch.mock.calls.at(-1)[0]).toBe('/user/registration/cancel')
  wrapper.unmount()
})

it('注册请求丢失响应后只核对本次回执，禁止自动重放注册', async () => {
  const wrapper = await getCode()
  await fill(wrapper)
  fetch.mockRejectedValueOnce(new Error('offline'))
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  response({ status: 'completed' })
  await button(wrapper, '核对本次注册结果').trigger('click')
  await flushPromises()
  expect(fetch.mock.calls.filter(([url]) => url === '/user/register')).toHaveLength(1)
  expect(JSON.parse(fetch.mock.calls.at(-1)[1].body)).toEqual({ lookup: 'lookup' })
  expect(push).toHaveBeenCalledOnce()
  wrapper.unmount()
})

it('只解析本站和已声明旧站的分享码，不访问旧站或任意外部链接', () => {
  const code = 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa'
  const previous = 'https://old.example.com'
  const link = '/operator/share/' + code + '?view=star'
  expect(parseShareLink(previous + link)).toBeNull()
  vi.stubEnv('VITE_LEGACY_SHARE_ORIGIN', previous)
  try {
    expect(parseShareLink(previous + link)).toEqual({ view: 'star', token: code })
    expect(parseShareLink(previous + '/operator/share#code=' + code)).toEqual({ view: 'operator', token: code })
    for (const origin of [previous + '.example.test', previous + ':443', 'https://user@old.example.com', 'https://other.example.com']) {
      expect(parseShareLink(origin + link)).toBeNull()
    }
    expect(fetch).not.toHaveBeenCalled()
  } finally { vi.unstubAllEnvs() }
})

it('联系站务只为邮箱生成邮件链接，群号显示为文本', async () => {
  accountChoices.value = { owner: 'alice', docs, state }
  const wrapper = mountChoices()
  expect(wrapper.get('a[href^="mailto:"]').attributes('href')).toBe('mailto:support@example.com')
  for (const contact of ['qq-group:123456789', 'qq-group:123456789?subject=x']) {
    accountChoices.value = { owner: 'alice', docs: { ...docs, contact }, state }
    await flushPromises()
    expect(wrapper.find('a[href^="mailto:"]').exists()).toBe(false)
    const links = wrapper.get('.choice-links')
    const valid = contact === 'qq-group:123456789'
    expect(links.text().includes('123456789')).toBe(valid)
    expect(links.findAll('.link-slash')).toHaveLength(valid ? 2 : 1)
  }
  wrapper.unmount()
})

it('原账号继续使用时没有补勾、倒计时或重新确认按钮', async () => {
  accountChoices.value = { owner: 'alice', docs, state: { ...state, continuing: true, restricted: false, review: [] } }
  const wrapper = mountChoices()
  expect(wrapper.find('input[type=checkbox]').exists()).toBe(false)
  expect(wrapper.find('.choice-action-bar').exists()).toBe(false)
  expect(wrapper.find('.more-btn').exists()).toBe(false)
  expect(fetch).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('仅用途更新时只记录主动查看的说明，不要求再确认、不提交接受或年龄', async () => {
  const previous = { ...state, continuing: true, restricted: false, needs_age: false }
  accountChoices.value = { owner: 'alice', docs, state: previous }
  const wrapper = mountChoices()
  expect(wrapper.find('.check-group').exists()).toBe(false)
  expect(fetch).not.toHaveBeenCalled()
  response(notice)
  response(receipt)
  response({ ...previous, notice_version: privacy.id, review: [], version: '"shown"' })
  await button(wrapper, '查看用途更新').trigger('click')
  await flushPromises()
  expect(wrapper.get('[role="dialog"]').text()).toContain(privacy.summary)
  expect(wrapper.find('input').exists()).toBe(false)
  expect(fetch).toHaveBeenCalledTimes(2)
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(fetch.mock.calls.map(([url]) => url)).toEqual(['/user/notice/start', '/user/notice/display', '/user/choices/decisions'])
  expect(JSON.parse(fetch.mock.calls.at(-1)[1].body)).toEqual({
    action: 'notice_displayed', notice: receipt, request_id: expect.any(String)
  })
  expect(wrapper.find('form').exists()).toBe(false)
  expect(wrapper.find('input').exists()).toBe(false)
  expect(accountChoices.value.state.accepted).toBe(false)
  wrapper.unmount()
})

it('查看说明返回时保留未提交的勾选，版本变化后清空且不自动提交', async () => {
  response(docs)
  response(state)
  await refreshChoices(auth)
  const wrapper = mountChoices()
  response(notice)
  response(receipt)
  await button(wrapper, '重新确认协议').trigger('click')
  await flushPromises()
  await wrapper.get('input').setValue(true)
  response({ ...docs })
  response({ ...state })
  await refreshChoices(auth)
  await flushPromises()
  expect(wrapper.get('input').element.checked).toBe(true)
  response({ ...docs, privacy: { ...privacy, id: 'p3' } })
  response({ ...state, version: '"changed"' })
  await refreshChoices(auth)
  await flushPromises()
  expect(wrapper.find('form').exists()).toBe(false)
  expect(fetch.mock.calls.some(([url]) => url.endsWith('/decisions'))).toBe(false)
  wrapper.unmount()
})

it('旧会话的确认结果和待提交选择不能覆盖新账号', async () => {
  accountChoices.value = { owner: 'alice', docs, state }
  const wrapper = mountChoices()
  response(notice)
  response(receipt)
  await button(wrapper, '重新确认协议').trigger('click')
  await flushPromises()
  for (const input of wrapper.findAll('input[type=checkbox]')) await input.setValue(true)
  let finish
  fetch.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  await wrapper.get('form').trigger('submit')
  expect(fetch.mock.calls[2][1].headers['If-Match']).toBe(state.version)
  auth.userInfo = { id: 'bob' }
  accountChoices.value = { owner: 'bob', docs, state }
  finish(ok({ ...state, restricted: false, accepted: true, version: '"new"' }))
  await flushPromises()
  expect(accountChoices.value.owner).toBe('bob')
  expect(accountChoices.value.state.restricted).toBe(true)
  expect(wrapper.find('form').exists()).toBe(false)
  wrapper.unmount()
})

it('撤回需要明确确认且不要求重复展示，冲突后不自动提交', async () => {
  response(docs)
  response({ ...state, accepted: true, adult: true, restricted: false })
  await refreshChoices(auth)
  const wrapper = mountChoices()
  dialog.confirm.mockResolvedValueOnce(false)
  await wrapper.get('.more-btn').trigger('click')
  await button(wrapper, '撤回用户协议').trigger('click')
  await flushPromises()
  expect(fetch).toHaveBeenCalledTimes(2)
  fetch.mockImplementationOnce(() => error(409, 'choice_changed'))
  await wrapper.get('.more-btn').trigger('click')
  await button(wrapper, '撤回用户协议').trigger('click')
  await flushPromises()
  expect(fetch).toHaveBeenCalledTimes(3)
  expect(JSON.parse(fetch.mock.calls.at(-1)[1].body)).toMatchObject({ action: 'withdraw' })
  expect(wrapper.get('[role="alert"] button').element.disabled).toBe(false)
  wrapper.unmount()
})

it('并行挂载只取一次公开说明，下一次查询仍核对当前版本', async () => {
  response(docs)
  await Promise.all([getDocuments(), getDocuments()])
  expect(fetch).toHaveBeenCalledOnce()
  response({ ...docs, privacy: { ...privacy, id: 'revision' } })
  expect((await getDocuments()).privacy.id).toBe('revision')
  expect(fetch).toHaveBeenCalledTimes(2)
})

it.each(['/user/open-api/tokens', '/user/operator-match/connections', '/user/integration-tokens'])(
  '同一会话的只读列表 %s 可以静默续期一次，仍禁止缓存', async path => {
    fetch.mockImplementationOnce(() => error(401, 'login_required'))
    response([{ id: 'mine' }])
    auth.refresh.mockImplementationOnce(async () => { auth.accessToken = 'updated'; return true })
    const result = await request(path, { auth: true, expectedUserId: 'alice' })
    expect(result).toEqual([{ id: 'mine' }])
    expect(auth.refresh).toHaveBeenCalledOnce()
    expect(fetch).toHaveBeenCalledTimes(2)
    expect(fetch.mock.calls[1][1]).toMatchObject({ cache: 'no-store', headers: { Authorization: 'Bearer updated' } })
  }
)

it('列表请求续期时同账号重新登录也不能沿用前一会话', async () => {
  fetch.mockImplementationOnce(() => error(401, 'login_required'))
  auth.refresh.mockImplementationOnce(async () => { auth.sessionGeneration++; auth.accessToken = 'other-session'; return true })
  await expect(request('/user/open-api/tokens', { auth: true, expectedUserId: 'alice' }))
    .rejects.toMatchObject({ code: 'request_identity_changed' })
  expect(fetch).toHaveBeenCalledOnce()
})

it.each(['/user/open-api/tokens/id/secret', '/user/operator-match/connections/id/secret'])(
  '取密钥 %s 不因登录过期自动重复', async path => {
    fetch.mockImplementationOnce(() => error(401, 'login_required'))
    await expect(request(path, { auth: true, expectedUserId: 'alice' })).rejects.toMatchObject({ status: 401 })
    expect(auth.refresh).not.toHaveBeenCalled()
    expect(fetch).toHaveBeenCalledOnce()
  }
)

it.each([
  ['POST', '/user/open-api/token'], ['PATCH', '/user/open-api/tokens/a/scopes'], ['DELETE', '/user/operator-match/connections/id'],
  ['PUT', '/v1/operator/training-run?account_id=a'], ['POST', '/v1/operator/training-run/batches/id/resolve?account_id=a']
])('%s %s 登录失效不刷新重放', async (method, path) => {
  fetch.mockImplementationOnce(() => error(401, 'login_required'))
  await expect(request(path, { method, auth: true, body: {} })).rejects.toMatchObject({ status: 401 })
  expect(fetch).toHaveBeenCalledOnce()
  expect(auth.refresh).not.toHaveBeenCalled()
})

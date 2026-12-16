import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { auth } from '../src/store/auth.js'
import ShareRevocation from '../src/components/account/ShareRevocation.vue'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ userInfo: { id: 'owner' }, accessToken: 'login' }) }
})

const ok = data => ({ ok: true, status: 200, json: async () => ({ status_code: 200, data }) })
const choice = { name: '甲', game: '如鸢', selection: 'S'.repeat(43) }
const prompt = { name: '甲', game: '如鸢', request: 'R'.repeat(43), confirmation: 'C'.repeat(43), valid_seconds: 100 }
let wrapper

beforeEach(async () => {
  auth.accessToken = 'login'
  window.scrollTo = vi.fn()
  wrapper = mount(ShareRevocation, { attachTo: document.body, global: { stubs: { teleport: true } } })
  await wrapper.get('button').trigger('click')
})
afterEach(() => { wrapper.unmount() })

async function verify() {
  await wrapper.get('input').setValue('test-password')
  await wrapper.get('form').trigger('submit')
  await flushPromises()
}

async function prepare() {
  fetch.mockResolvedValueOnce(ok([choice, { ...choice, game: '代号鸢', selection: 'B'.repeat(43) }]))
  await verify()
  expect(fetch).toHaveBeenCalledTimes(1)
  expect(wrapper.findAll('.choice')).toHaveLength(2)
  fetch.mockResolvedValueOnce(ok(prompt))
  await wrapper.get('.choice').trigger('click')
  await flushPromises()
  expect(document.activeElement.textContent).toBe('取消')
}

test('selected profile is the only target and a lost response can only query the receipt', async () => {
  await prepare()
  fetch.mockRejectedValueOnce(new Error())
  await wrapper.get('.danger').trigger('click')
  await flushPromises()
  expect(wrapper.find('.danger').exists()).toBe(false)
  expect(fetch.mock.calls[2][1]).toMatchObject({
    headers: { 'If-Match': '"' + prompt.confirmation + '"', Authorization: 'Bearer login' },
    body: JSON.stringify({ intent: 'revoke_all' }), cache: 'no-store', redirect: 'error',
  })
  for (const status of ['processing', 'unknown', 'completed']) {
    fetch.mockResolvedValueOnce(ok({ status }))
    await wrapper.get('.primary').trigger('click')
    await flushPromises()
    expect(fetch.mock.calls.at(-1)[0]).toBe('/user/share-revocation/receipt')
    expect(fetch.mock.calls.at(-1)[1].body).toBe(JSON.stringify({ request: prompt.request }))
    expect(wrapper.find('.danger').exists()).toBe(false)
  }
  expect(wrapper.text()).toContain('本次撤销已完成')
  expect(wrapper.find('[role=dialog]').exists()).toBe(false)
})

test('retry requires an explicit unsubmitted receipt and reuses the original precondition', async () => {
  await prepare()
  fetch.mockRejectedValueOnce(new Error())
  await wrapper.get('.danger').trigger('click')
  await flushPromises()
  fetch.mockResolvedValueOnce(ok({ status: 'not_submitted' }))
  await wrapper.get('.primary').trigger('click')
  await flushPromises()
  expect(wrapper.get('.danger').text()).toBe('重试撤销')
  expect(fetch).toHaveBeenCalledTimes(4)
  fetch.mockResolvedValueOnce(ok({ status: 'completed' }))
  await wrapper.get('.danger').trigger('click')
  await flushPromises()
  expect(fetch.mock.calls.at(-1)[1].headers).toEqual(fetch.mock.calls[2][1].headers)
})

test('session rotation discards a late profile list and password', async () => {
  let resolve
  fetch.mockReturnValueOnce(new Promise(done => { resolve = done }))
  await verify()
  auth.accessToken = 'new'
  resolve(ok([choice]))
  await flushPromises()
  expect(wrapper.find('[role=dialog]').exists()).toBe(false)
  expect(wrapper.text()).not.toContain(choice.name)
  expect(wrapper.text()).toContain('重新登录')
})

test('another tab ending the session clears a prepared action', async () => {
  await prepare()
  window.dispatchEvent(new StorageEvent('storage', { key: 'yh_auth' }))
  await flushPromises()
  expect(wrapper.find('[role=dialog]').exists()).toBe(false)
  expect(wrapper.text()).not.toContain(choice.name)
  expect(fetch).toHaveBeenCalledTimes(2)
})

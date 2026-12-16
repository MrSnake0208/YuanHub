import { beforeEach, expect, test, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import { instanceAllows, loadInstanceFeatures, refreshInstanceFeatures, shareMode } from '../src/config/instanceFeatures.js'
import { request } from '../src/api/request.js'
import { dialog } from '../src/utils/dialog.js'
import Reader from '../src/components/IntegrationReaderConnection.vue'

vi.mock('../src/store/auth.js', () => ({
  auth: { accessToken: 'login', userInfo: { id: 'admin' }, refreshAdminAccess: vi.fn() }
}))

const analysis = 'externalAnalysis'
const upload = 'publicMediaUpload'
const ok = data => ({ ok: true, status: 200, json: async () => ({ status_code: 200, data }) })
const tools = { thirdPartyConnections: true, operatorMatch: true, syncDownload: true, dataSync: true, taskExecution: true }
const config = (features = { ...tools, [analysis]: true, [upload]: true, onlineShare: 'full', shareOperatorBox: true, shareStarBag: true, crossUserVisibility: true }, schema = 1) =>
  ok({ schema_version: schema, revision: 'p-live', features })

function deferred() {
  let resolve
  const promise = new Promise(done => { resolve = done })
  fetch.mockReturnValueOnce(promise)
  return resolve
}

beforeEach(async () => {
  fetch.mockResolvedValueOnce(config({}))
  await loadInstanceFeatures()
  fetch.mockClear()
})

test('anonymous configuration filters invalid keys and keeps its snapshot on a bad schema', async () => {
  localStorage.setItem('instanceFeatures', JSON.stringify({ [analysis]: true }))
  expect(instanceAllows(analysis)).toBe(false)
  fetch.mockResolvedValueOnce(config({ [analysis]: 'true', [upload]: true, operatorReserve: true }))
  await refreshInstanceFeatures()
  expect(fetch).toHaveBeenCalledWith('/v1/public/config', expect.objectContaining({
    credentials: 'omit', cache: 'no-store', redirect: 'error'
  }))
  expect(fetch.mock.calls[0][1].headers).toBeUndefined()
  expect(instanceAllows(analysis)).toBe(false)
  expect(instanceAllows(upload)).toBe(true)
  expect(instanceAllows('operatorReserve')).toBe(false)
  fetch.mockResolvedValueOnce(config({ [analysis]: true }))
  await refreshInstanceFeatures()
  expect(instanceAllows(upload)).toBe(false)
  expect(instanceAllows(analysis)).toBe(true)
  fetch.mockResolvedValueOnce(config(undefined, 2))
  await loadInstanceFeatures()
  expect(instanceAllows(analysis)).toBe(true)
})

test('sharing requires an explicit supported mode and its own view, independent of user search', async () => {
  for (const mode of [undefined, true, 'public', 'disabled', 'structured', 'full']) {
    fetch.mockResolvedValueOnce(config({ onlineShare: mode, shareOperatorBox: true, shareStarBag: false, crossUserVisibility: false }))
    await loadInstanceFeatures()
    const enabled = mode === 'structured' || mode === 'full'
    expect(shareMode()).toBe(enabled ? mode : 'disabled')
    expect(instanceAllows('shareOperatorBox')).toBe(enabled)
    expect(instanceAllows('shareStarBag')).toBe(false)
    expect(instanceAllows('crossUserVisibility')).toBe(false)
  }
})

test('tools require an explicit live public parent and separate actions, diagnostics stay private', async () => {
  for (const parent of [true, false, undefined]) {
    fetch.mockResolvedValueOnce(config({ ...tools, thirdPartyConnections: parent, syncDownload: false, diagnosticsIntake: true }))
    await loadInstanceFeatures()
    expect(instanceAllows('thirdPartyConnections')).toBe(parent === true)
    for (const key of ['dataSync', 'operatorMatch', 'taskExecution']) expect(instanceAllows(key)).toBe(parent === true)
    expect(instanceAllows('syncDownload')).toBe(false)
    expect(instanceAllows('diagnosticsIntake')).toBe(false)
  }
})

test('an older failure cannot lower the failure sequence or reopen an earlier success', async () => {
  const first = deferred()
  const second = deferred()
  const third = deferred()
  const a = loadInstanceFeatures()
  const b = loadInstanceFeatures()
  const c = loadInstanceFeatures()
  third({ ok: false })
  await c
  first({ ok: false })
  await a
  second(config())
  await b
  expect(instanceAllows(analysis)).toBe(false)
  fetch.mockResolvedValueOnce(config())
  await refreshInstanceFeatures()
  expect(instanceAllows(analysis)).toBe(true)
})

test('a disabled response immediately blocks only its key until a newer request succeeds', async () => {
  fetch.mockResolvedValueOnce(config())
  await loadInstanceFeatures()
  const old = deferred()
  const inFlight = loadInstanceFeatures()
  fetch.mockResolvedValueOnce({
    ok: false, status: 404, json: async () => ({ error: { code: 'feature_disabled', feature: analysis } })
  })
  const refresh = deferred()
  await expect(request('/user/integration-tokens', { method: 'POST', auth: true })).rejects.toMatchObject({ code: 'feature_disabled' })
  expect((await import('../src/store/auth.js')).auth.refreshAdminAccess).not.toHaveBeenCalled()
  expect(instanceAllows(analysis)).toBe(false)
  expect(instanceAllows(upload)).toBe(true)
  old(config())
  await inFlight
  expect(instanceAllows(analysis)).toBe(false)
  refresh(config())
  await flushPromises()
  expect(instanceAllows(analysis)).toBe(true)
})

async function openReader() {
  const wrapper = mount(Reader, { props: { userId: 'admin', scope: 'feedback:read' } })
  fetch.mockResolvedValueOnce(ok([]))
  wrapper.element.open = true
  await wrapper.trigger('toggle')
  await flushPromises()
  return wrapper
}

const issued = { token_id: 'issued-000001', token: 'once', name: 'AI', created_at: '2026-01-01T00:00:00Z' }

test('expiry keeps actions available without polling and clears plaintext independently', async () => {
  vi.useFakeTimers()
  fetch.mockResolvedValueOnce(config())
  await loadInstanceFeatures()
  const wrapper = await openReader()
  fetch.mockResolvedValueOnce(ok(issued))
  await wrapper.get('.actions button').trigger('click')
  await flushPromises()
  expect(wrapper.get('input').element.value).toBe('once')
  fetch.mockClear()
  vi.advanceTimersByTime(300000)
  await nextTick()
  expect(wrapper.find('input').exists()).toBe(false)
  expect(wrapper.find('.actions').exists()).toBe(true)
  expect(fetch).not.toHaveBeenCalled()
  expect(wrapper.get('li').text()).toContain('000001')
  vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(true)
  fetch.mockResolvedValueOnce(ok(null))
  await wrapper.get('li button').trigger('click')
  await flushPromises()
  expect(wrapper.find('li').exists()).toBe(false)
  fetch.mockResolvedValueOnce(config())
  await refreshInstanceFeatures()
  expect(wrapper.find('input').exists()).toBe(false)
  expect(wrapper.find('.actions').exists()).toBe(true)
})

test('a late issuance across a failed refresh and recovery can be revoked but never reveals its secret', async () => {
  fetch.mockResolvedValueOnce(config())
  await loadInstanceFeatures()
  const wrapper = await openReader()
  const issue = deferred()
  await wrapper.get('.actions button').trigger('click')
  await flushPromises()
  fetch.mockRejectedValueOnce(new Error('offline'))
  await loadInstanceFeatures()
  expect(instanceAllows(analysis)).toBe(true)
  fetch.mockResolvedValueOnce(config())
  await refreshInstanceFeatures()
  issue(ok(issued))
  await flushPromises()
  expect(wrapper.find('input').exists()).toBe(false)
  expect(wrapper.get('li').text()).toContain('000001')
})

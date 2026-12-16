import { expect, it, vi } from 'vitest'
import * as api from '../src/api/accountShare.js'
import { viewStarShare } from '../src/api/shareView.js'

vi.mock('../src/store/auth.js', () => ({ auth: { accessToken: 'login' } }))
const version = '"' + 'v'.repeat(43) + '.' + 's'.repeat(43) + '"'
const path = '/v1/accounts/share/v2'

it('管理请求固定当前会话和版本，预览与提交分开且星石读取走匿名 POST 模块', async () => {
  fetch.mockResolvedValue({ ok: true, json: async () => ({ status_code: 200, data: {} }) })
  await api.getAccountShare('a/b')
  await api.setAccountShareScope('a/b', 'star', true, version, true)
  await api.setAccountShareScope('a/b', 'operator_tags', false, version, false)
  await api.confirmAccountShareView('a/b', 'operator', 31, version)
  await api.previewAccountShareContent('a/b', version)
  await api.confirmAccountShareContent('a/b', 'preview', version)
  await api.regenerateAccountShare('a/b', version)
  await api.revokeAccountShare('a/b', version)
  expect(api.viewStarShare).toBe(viewStarShare)
  expect(fetch.mock.calls.map(([url, config]) => {
    expect(config).toMatchObject({ redirect: 'error', cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' })
    expect(config.headers.Authorization).toBe('Bearer login')
    expect(config.headers['If-Match']).toBe(config.method === 'GET' ? undefined : version)
    expect(url.endsWith('?account_id=a%2Fb')).toBe(true)
    return [url.split('?')[0], config.method, config.body && JSON.parse(config.body)]
  })).toEqual([
    [path, 'GET', undefined],
    [path, 'PATCH', { scope: 'star', enabled: true, acknowledged: true }],
    [path, 'PATCH', { scope: 'operator_tags', enabled: false, acknowledged: false }],
    [path + '/confirm-view', 'POST', { view: 'operator', closed_at: 31 }],
    [path + '/preview-content', 'POST', undefined],
    [path + '/confirm-content', 'POST', { preview: 'preview' }],
    [path + '/regenerate', 'POST', undefined],
    [path, 'DELETE', undefined],
  ])
})

it('版本缺失、通配或会话失效均不重放', async () => {
  for (const invalid of [undefined, '*', 'W/' + version]) {
    await expect(api.revokeAccountShare('a', invalid)).rejects.toMatchObject({ status: 409 })
  }
  expect(fetch).not.toHaveBeenCalled()
  fetch.mockResolvedValue({ ok: false, status: 401, json: async () => ({}) })
  await expect(api.revokeAccountShare('a', version)).rejects.toMatchObject({ status: 401 })
  expect(fetch).toHaveBeenCalledTimes(1)
})

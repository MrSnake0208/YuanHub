import { auth } from '../store/auth.js'
import { accountClosing } from '../store/authSession.js'
import { isShareVersion } from '../utils/shareLink.js'
import { markDisabled } from '../config/instanceFeatures.js'
import { createTimeoutSignal, DEFAULT_REQUEST_TIMEOUT_MS } from '../utils/requestTimeout.js'
import { API_BASE } from './base.js'

export { viewStarShare } from './shareView.js'

// 私有设置和版本凭证不经通用读缓存、自动刷新或请求重放。
async function settings(accountId, method, version, body, suffix = '') {
  const token = auth.accessToken
  if (!token || auth.endingSession) throw Object.assign(new Error(), { status: 401 })
  const headers = { Authorization: 'Bearer ' + token }
  if (method !== 'GET') {
    if (!isShareVersion(version)) throw Object.assign(new Error(), { status: 409 })
    headers['If-Match'] = version
  }
  if (body) headers['Content-Type'] = 'application/json'
  const timeout = createTimeoutSignal(DEFAULT_REQUEST_TIMEOUT_MS)
  try {
    const path = '/v1/accounts/share/v2' + suffix + '?account_id=' + encodeURIComponent(accountId)
    const response = await fetch(API_BASE + path, {
      method, headers, body: JSON.stringify(body), signal: timeout.signal, credentials: 'omit',
      cache: 'no-store', redirect: 'error', referrerPolicy: 'no-referrer',
    })
    const result = await response.json().catch(() => null)
    if (auth.accessToken !== token || auth.endingSession) throw Object.assign(new Error(), { status: 401 })
    if (!response.ok || result?.status_code !== 200 || !result.data) {
      const error = result?.error
      accountClosing(response.status, error?.code, token)
      if (error?.code === 'feature_disabled') void markDisabled(error.feature)
      throw Object.assign(new Error(), { status: response.ok ? result?.status_code : response.status, code: error?.code })
    }
    return result.data
  } finally {
    timeout.cancel()
  }
}

export const getAccountShare = id => settings(id, 'GET')
export const setAccountShareScope = (id, scope, enabled, version, acknowledged) =>
  settings(id, 'PATCH', version, { scope, enabled, acknowledged })
export const confirmAccountShareView = (id, view, closedAt, version) =>
  settings(id, 'POST', version, { view, closed_at: closedAt }, '/confirm-view')
export const previewAccountShareContent = (id, version) => settings(id, 'POST', version, undefined, '/preview-content')
export const confirmAccountShareContent = (id, preview, version) =>
  settings(id, 'POST', version, { preview }, '/confirm-content')
export const regenerateAccountShare = (id, version) => settings(id, 'POST', version, undefined, '/regenerate')
export const revokeAccountShare = (id, version) => settings(id, 'DELETE', version)

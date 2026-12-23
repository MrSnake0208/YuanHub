import { API_BASE } from './base.js'
import { accountClosing } from '../store/authSession.js'
import { createTimeoutSignal, DEFAULT_REQUEST_TIMEOUT_MS } from '../utils/requestTimeout.js'

// Notices, registration and decisions have distinct identities. Never refresh or replay a decision.
async function send(path, body, token = '', version) {
  const headers = {}
  if (body !== undefined) headers['Content-Type'] = 'application/json'
  if (token) headers.Authorization = 'Bearer ' + token
  if (version) headers['If-Match'] = version
  const timeout = createTimeoutSignal(DEFAULT_REQUEST_TIMEOUT_MS)
  try {
    const response = await fetch(API_BASE + path, {
      method: body === undefined ? 'GET' : 'POST', headers, body: JSON.stringify(body),
      signal: timeout.signal, cache: 'no-store', credentials: 'omit', redirect: 'error', referrerPolicy: 'no-referrer'
    })
    const result = await response.json().catch(() => null)
    if (!response.ok || result?.status_code !== 200) {
      const error = result?.error
      accountClosing(response.status, error?.code, token)
      throw Object.assign(new Error(error?.message || result?.message || '暂时无法核对，请稍后重试。'),
        { status: response.ok ? result?.status_code : response.status, code: error?.code })
    }
    return result.data
  } finally { timeout.cancel() }
}

export const actionKey = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), n => n.toString(16).padStart(2, '0')).join('')
export const documentLink = (kind, id) => API_BASE + '/documents/' + kind + (id ? '/versions/' + encodeURIComponent(id) : '')
// 页脚、个人资料和注册页可能同时挂载。只合并正在进行中的匿名查询，不保留已完成的结果。
let pendingDocuments
export function getDocuments() {
  pendingDocuments ??= fetchDocuments().finally(() => { pendingDocuments = undefined })
  return pendingDocuments
}
async function fetchDocuments() {
  const docs = await send('/v1/public/documents')
  if (docs?.enabled === false) return docs
  if (docs?.enabled !== true || docs.privacy?.kind !== 'P' || docs.terms?.kind !== 'S' ||
      !docs.terms.id || !docs.privacy.id || !docs.privacy.summary || !docs.terms.summary) throw new Error('暂时无法确认当前版本。')
  return docs
}

export const beginRegistration = () => send('/user/registration/start', {})
export const displayRegistration = (flow, notice) => send('/user/registration/display', { flow, notice })
export const cancelRegistration = flow => send('/user/registration/cancel', { flow })
export const registrationResult = lookup => send('/user/registration/result', { lookup })
export const getChoices = token => send('/user/choices', undefined, token)
export const startNotice = (token, upcoming) => send('/user/notice/start', { upcoming }, token)
export const displayNotice = (token, notice) => send('/user/notice/display', notice, token)
export const decide = (token, version, body) => send('/user/choices/decisions', { ...body, request_id: actionKey() }, token, version)
export function verifyNotice(docs, notice, upcoming = false) {
  if (!notice || !notice.challenge || notice.privacy !== docs.privacy.id ||
      notice.terms !== (upcoming ? docs.upcoming : docs.terms)?.id) throw new Error('说明已更新，请刷新后重新核对。')
}

import { API_BASE } from './base.js'
import { instanceAllows, markDisabled } from '../config/instanceFeatures.js'
import { isShareCode } from '../utils/shareLink.js'
import { DEFAULT_REQUEST_TIMEOUT_MS, requestTimeoutError } from '../utils/requestTimeout.js'

// 公开只读不走通用登录续期、重放、缓存、请求合并及写入失效逻辑。
async function readView(view, code, signal, accessToken) {
  const feature = view === 'operator' ? 'shareOperatorBox' : 'shareStarBag'
  if (!instanceAllows(feature)) throw Object.assign(new Error(), { code: 'feature_disabled' })
  if (!isShareCode(code)) throw Object.assign(new Error(), { code: 'share_not_found' })
  const headers = { 'Content-Type': 'application/json' }
  if (view === 'operator' && accessToken) headers.Authorization = 'Bearer ' + accessToken
  const controller = new AbortController()
  const abort = () => controller.abort()
  if (signal?.aborted) abort()
  signal?.addEventListener('abort', abort, { once: true })
  const timer = setTimeout(abort, DEFAULT_REQUEST_TIMEOUT_MS)
  try {
    const response = await fetch(API_BASE + '/v1/' + view + '/share/view', {
      method: 'POST', headers, body: JSON.stringify({ code }), credentials: 'omit',
      cache: 'no-store', redirect: 'error', referrerPolicy: 'no-referrer',
      signal: controller.signal
    })
    const result = await response.json().catch(() => null)
    if (controller.signal.aborted) throw new Error()
    if (!response.ok || result?.status_code !== 200 || !result.data) {
      const error = result?.error
      if (error?.code === 'feature_disabled') void markDisabled(error.feature === 'onlineShare' ? 'onlineShare' : feature)
      throw Object.assign(new Error(), { code: error?.code, status: response.ok ? result?.status_code : response.status })
    }
    return result.data
  } catch (error) {
    if (controller.signal.aborted && !signal?.aborted) throw requestTimeoutError(DEFAULT_REQUEST_TIMEOUT_MS)
    throw error
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', abort)
  }
}

export const viewOperatorShare = (code, signal, accessToken) => readView('operator', code, signal, accessToken)
export const viewStarShare = (code, signal) => readView('star', code, signal)

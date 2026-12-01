import { request } from './request.js'
import { auth } from '@/store/auth.js'
import { createTimeoutSignal, UPLOAD_REQUEST_TIMEOUT_MS } from '@/utils/requestTimeout.js'

const root = '/v1/operator/panel-contribution'

function contributionRequest(path, options) {
  return request(root + path, {
    auth: true,
    expectedUserId: String(auth.userInfo?.id || ''),
    cache: 'no-store',
    ...options
  })
}

export const getContributionWindow = () => contributionRequest('/window')
export const getContribution = () => contributionRequest('')
export const listContributionSubmissions = (page = 0) => contributionRequest('/submissions?page=' + page)
export const withdrawContribution = id => contributionRequest('/submissions/' + encodeURIComponent(id) + '/withdraw', { method: 'POST' })
export const listContributionReviews = (page = 0) => contributionRequest('/admin/reviews?page=' + page)
export const updateContributionConfig = body => contributionRequest('/admin/config', { method: 'PUT', body })
export const updateContributionProgress = body => contributionRequest('/admin/progress', { method: 'PUT', body })
export const reviewContribution = (id, body) => contributionRequest('/admin/reviews/' + encodeURIComponent(id), { method: 'PUT', body })
export const recalculateContributionReference = (id, body) => contributionRequest('/reviews/' + encodeURIComponent(id) + '/reference', { method: 'POST', body })

const imagePath = (id, index) => '/submissions/' + encodeURIComponent(id) + '/images/' + index

export const getContributionImageUrl = (id, index, expectedUserId = String(auth.userInfo?.id || '')) =>
  contributionRequest(imagePath(id, index) + '/url', { expectedUserId })

export async function getContributionImage(id, index) {
  const expectedUserId = String(auth.userInfo?.id || '')
  const signed = await getContributionImageUrl(id, index, expectedUserId)
  if (signed?.url) return signed.url
  const result = await contributionRequest(imagePath(id, index), { responseType: 'blob', expectedUserId })
  return result.blob
}

export async function uploadContributionImages(payload, files, expectedUserId) {
  const { request_id, game, operator_id, target_id, image_kinds } = payload
  const uploads = await contributionRequest('/submissions/uploads', {
    method: 'POST',
    expectedUserId,
    body: {
      request_id, game, operator_id, target_id,
      files: files.map((file, index) => ({ kind: image_kinds[index], mime: file.type, size: file.size }))
    }
  })
  if (uploads?.length !== files.length) throw new Error('上传凭证不完整')
  const results = await Promise.allSettled(uploads.map(async ({ asset_id, kind, put_url, headers }, index) => {
    const body = files[index]
    const requestHeaders = new Headers(headers)
    if (kind !== image_kinds[index] || requestHeaders.get('Content-Type') !== body.type ||
        requestHeaders.get('Content-Length') !== String(body.size)) throw new Error('上传凭证与截图不匹配')
    // 浏览器根据 Blob 字节数设置签名所需的 Content-Length。
    requestHeaders.delete('Content-Length')
    const timeout = createTimeoutSignal(UPLOAD_REQUEST_TIMEOUT_MS)
    try {
      const response = await fetch(put_url, {
        method: 'PUT', headers: requestHeaders, body, credentials: 'omit', redirect: 'error', signal: timeout.signal
      })
      if (!response.ok) throw new Error('截图上传失败')
      return { asset_id, kind }
    } finally {
      timeout.cancel()
    }
  }))
  if (results.some(result => result.status === 'rejected')) throw new Error('截图上传失败')
  return results.map(result => result.value)
}

export const submitContributionDirect = (payload, uploaded_assets, expectedUserId) =>
  contributionRequest('/submissions/direct', {
    method: 'POST', body: { ...payload, uploaded_assets }, expectedUserId, timeoutMs: UPLOAD_REQUEST_TIMEOUT_MS
  })

export function submitContribution(payload, images) {
  const body = new FormData()
  body.append('submission', new Blob([JSON.stringify(payload)], { type: 'application/json' }))
  images.forEach(file => body.append('images', file))
  return contributionRequest('/submissions', { method: 'POST', body, multipart: true })
}

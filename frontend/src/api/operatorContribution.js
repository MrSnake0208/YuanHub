import { request } from './request.js'
import { auth } from '@/store/auth.js'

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
export const listContributionReviews = (page = 0) => contributionRequest('/admin/reviews?page=' + page)
export const updateContributionConfig = body => contributionRequest('/admin/config', { method: 'PUT', body })
export const updateContributionProgress = body => contributionRequest('/admin/progress', { method: 'PUT', body })
export const reviewContribution = (id, body) => contributionRequest('/admin/reviews/' + encodeURIComponent(id), { method: 'PUT', body })
export const recalculateContributionReference = (id, body) => contributionRequest('/reviews/' + encodeURIComponent(id) + '/reference', { method: 'POST', body })

export async function getContributionImage(id, index) {
  const result = await contributionRequest('/submissions/' + encodeURIComponent(id) + '/images/' + index, { responseType: 'blob' })
  return result.blob
}

export function submitContribution(payload, images) {
  const body = new FormData()
  body.append('submission', new Blob([JSON.stringify(payload)], { type: 'application/json' }))
  images.forEach(file => body.append('images', file))
  return contributionRequest('/submissions', { method: 'POST', body, multipart: true })
}

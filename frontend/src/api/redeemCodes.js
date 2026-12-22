import { request } from './request.js'

const PLAYER_PATH = '/v1/redeem-codes'
const ADMIN_PATH = '/v1/admin/redeem-codes'
const signed = expectedUserId => ({ auth: true, expectedUserId })

export function listRedeemCodes(game, { accountId, userId, eventId, signal, onRevalidated } = {}) {
  const params = new URLSearchParams({ game })
  if (accountId) params.set('account_id', accountId)
  if (eventId) params.set('event_id', eventId)
  return request(PLAYER_PATH + '?' + params, {
    ...(accountId ? signed(userId) : {}), ...(onRevalidated ? { onRevalidated } : { signal, cache: 'no-store' })
  })
}

export function setRedeemCodeRedeemed(id, accountId, redeemed, userId) {
  const params = new URLSearchParams({ account_id: accountId })
  return request(PLAYER_PATH + '/' + encodeURIComponent(id) + '/redemption?' + params, {
    ...signed(userId), method: redeemed ? 'PUT' : 'DELETE'
  })
}

export const listAdminRedeemCodes = userId => request(ADMIN_PATH, { ...signed(userId), cache: 'no-store' })
export const createRedeemCode = (body, userId) => request(ADMIN_PATH, { ...signed(userId), method: 'POST', body })
export const updateRedeemCode = (id, body, userId) =>
  request(ADMIN_PATH + '/' + encodeURIComponent(id), { ...signed(userId), method: 'PUT', body })
export const setRedeemCodeEnabled = (id, body, userId) =>
  request(ADMIN_PATH + '/' + encodeURIComponent(id) + '/enabled', { ...signed(userId), method: 'PUT', body })
export const previewRedeemCodeBatch = (body, userId) => request(ADMIN_PATH + '/batch/preview', { ...signed(userId), method: 'POST', body })
export const createRedeemCodeBatch = (body, userId) => request(ADMIN_PATH + '/batch', { ...signed(userId), method: 'POST', body })

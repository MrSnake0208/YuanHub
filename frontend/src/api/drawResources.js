import { request } from './request.js'

const PATH = '/v1/inventory/draw-resources'

export function getDrawResources(accountId, userId, agentIds) {
  const params = new URLSearchParams({ account_id: accountId })
  if (agentIds?.length) params.set('agent_ids', agentIds.join(','))
  return request(PATH + '?' + params, {
    auth: true, expectedUserId: userId, headers: { 'Cache-Control': 'no-cache' }
  })
}

export function recordDrawResources(body, userId) {
  return request(PATH, { method: 'POST', auth: true, expectedUserId: userId, body })
}

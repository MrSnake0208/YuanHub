import { request } from './request.js'

const base = '/v1/battle-presets'
const options = (userId, extra = {}) => ({ auth: true, expectedUserId: userId, headers: { 'Cache-Control': 'no-cache' }, ...extra })
const scoped = (path, accountId) => `${path}?account_id=${encodeURIComponent(accountId)}`
const item = (id, accountId) => scoped(`${base}/${encodeURIComponent(id)}`, accountId)

export const listBattlePresets = (userId, accountId) => request(scoped(base, accountId), options(userId, { fresh: true }))
export const createBattlePreset = (userId, accountId, body) => request(scoped(base, accountId), options(userId, { method: 'POST', body }))
export const updateBattlePreset = (userId, accountId, id, body) => request(item(id, accountId), options(userId, { method: 'PUT', body }))
export const deleteBattlePreset = (userId, accountId, id) => request(item(id, accountId), options(userId, { method: 'DELETE' }))

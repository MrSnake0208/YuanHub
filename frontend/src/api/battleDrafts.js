import { request } from './request.js'

// 配队与操作图云草稿：按站点用户 + 游戏账号隔离。
const options = (userId, extra = {}) => ({ auth: true, expectedUserId: userId, headers: { 'Cache-Control': 'no-cache' }, ...extra })
const scoped = (path, accountId) => `${path}?account_id=${encodeURIComponent(accountId)}`
export function battleDraftApi(base) {
  const item = (id, accountId) => scoped(`${base}/${encodeURIComponent(id)}`, accountId)
  return {
    listBattleDrafts: (userId, accountId) => request(scoped(base, accountId), options(userId)),
    getBattleDraft: (userId, accountId, id) => request(item(id, accountId), options(userId)),
    createBattleDraft: (userId, accountId, draft) => request(scoped(base, accountId), options(userId, { method: 'POST', body: { draft } })),
    saveBattleDraft: (userId, accountId, id, revision, draft) => request(item(id, accountId), options(userId, { method: 'PUT', body: { revision, draft } })),
    deleteBattleDraft: (userId, accountId, id) => request(item(id, accountId), options(userId, { method: 'DELETE' })),
  }
}
export const { listBattleDrafts, getBattleDraft, createBattleDraft, saveBattleDraft, deleteBattleDraft } = battleDraftApi('/v1/battle-drafts')

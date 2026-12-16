// 统一子账号（库存 × 密探共用）接口封装 —— 对照 BackEndV3-Share 子账号统一迁移
// 后端迁移后，账号 CRUD 只保留这一套 /v1/accounts：
// - 一个子账号 = 一个游戏账号，库存、密探、特别关注全部共用同一批账号；
// - Token 不再分「库存/密探」两个账套，token 绑定这个共享子账号，
//   能访问哪些数据完全由 scopes 决定（可同时包含 inventory:* 与 operator:*）。
// - 旧地址 /v1/inventory/accounts、/v1/operator/accounts 已删除（返回 404）。
//
// 约定同 src/api/ledger.js：函数入参一律 camelCase，内部转 snake_case。
// 新版响应：
//   { "id": "acc_...", "name": "...", "game": "代号鸢|如鸢", "created_at": "...", "updated_at": "..." }
// 前端兼容尚未返回 game 的旧后端，直到账号版本迁移完成。
// id 就是 account_id，业务接口继续用该值传 account_id，无需任何迁移。
import { request } from './request.js'
import { peekCachedRead } from './readCache.js'
import { auth } from '../store/auth.js'
import { accountIdentityVersion, accountListChange } from '../store/accountList.js'

const PATH = '/v1/accounts'

export function findLoadedAccountName(accountId) {
  const userId = auth.userInfo?.id
  if (!userId || !accountId) return ''
  const change = accountListChange.value
  const accounts = peekCachedRead(PATH, userId, { allowStale: true }) ?? (change?.ownerId === userId ? change.accounts : [])
  const name = Array.isArray(accounts) ? accounts.find(account => account?.id === accountId)?.name : undefined
  return typeof name === 'string' ? name.trim() : ''
}

// 账号列表（需登录）——按创建时间升序
// 返回 [{ id, name, game, operator_panel_auto_fill, created_at, updated_at }]
export async function listAccounts(expectedUserId = auth.userInfo?.id, onRevalidated) {
  const change = accountListChange.value
  const identityVersion = accountIdentityVersion
  const result = await request(PATH, { auth: true, expectedUserId, onRevalidated })
  if (identityVersion !== accountIdentityVersion || expectedUserId !== auth.userInfo?.id) throw new Error('登录身份已变化，请重新加载账号。')
  // A GET started before CRUD must not resurrect a deleted account or lose a new one.
  const latest = accountListChange.value
  return latest && latest !== change && latest.ownerId === expectedUserId ? latest.accounts : result
}

// 创建账号（POST，需登录）——body { name, game }
export function createAccount(name, game) {
  const body = { name }
  if (game) body.game = game
  return request(PATH, {
    method: 'POST',
    auth: true,
    betaPrompt: true,
    expectedUserId: auth.userInfo?.id,
    body: body
  })
}

// 局部修改（PATCH，需登录）——body { name?, game?, operator_panel_auto_fill? }
export function checkAccountGame(accountId, patch) {
  return request(PATH + '/' + encodeURIComponent(accountId) + '/game-check', {
    method: 'POST', auth: true, betaPrompt: true, cache: 'no-store',
    expectedUserId: auth.userInfo?.id, body: patch
  })
}

export function updateAccount(accountId, patch, version) {
  const changing = version !== undefined
  return request(PATH + '/' + encodeURIComponent(accountId) + (changing ? '/game' : ''), {
    method: 'PATCH',
    ...(changing ? { cache: 'no-store', headers: { 'If-Match': version } } : {}),
    auth: true,
    betaPrompt: true,
    expectedUserId: auth.userInfo?.id,
    body: patch
  })
}

export function renameAccount(accountId, name) {
  return updateAccount(accountId, { name })
}

export function updateAccountGame(accountId, game, version) {
  return updateAccount(accountId, { game }, version)
}

// 删除账号（DELETE，需登录）——整账号级联删除：
// 该账号的库存数据、密探数据、特别关注与全部 API Token 一并清除，不可恢复。
export function deleteAccount(accountId) {
  return request(PATH + '/' + encodeURIComponent(accountId), {
    method: 'DELETE',
    auth: true,
    betaPrompt: true,
    expectedUserId: auth.userInfo?.id,
  })
}

export function getTodaySummary(accountId, { fresh, onRevalidated } = {}) {
  return request(PATH + '/' + encodeURIComponent(accountId) + '/today-summary', {
    auth: true, expectedUserId: auth.userInfo?.id, fresh, onRevalidated
  })
}

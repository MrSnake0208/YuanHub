import { invalidateCatalogs, readCatalog, recruitmentCatalogKeys } from './catalogCache.js'
// 密探（operator）接口封装 —— 对照 docs/api-contract.md
// 后端为 Spring Boot，全局 Jackson SNAKE_CASE：
// - Current API 请求/响应为 snake_case（account_id、full_baseline_at、
//   snapshot_scope、effective_at、snapshot_effect 等）；
// - v2 交换正文保留 camelCase；v3/v4/v5 为 snake_case，record 自带 account_id。
// - Current huaji 独立记录 owned/stage/awakened；PATCH 缺失子字段不修改。
//
// 约定同 src/api/inventory.js：函数入参一律 camelCase，内部转 snake_case；
// 导出接口与库存一致直接返回完整交换文档（无 ApiResult 包装），故用 raw。
import { request } from './request.js'
import { captureAuthSession } from '../store/authSession.js'
import { sha256 } from '../utils/sha256.js'

const PATH = '/v1/operator'

export function getOperatorReserveWorkspace(accountId, onRevalidated) {
  return request(PATH + '/reserve-workspace?' + new URLSearchParams({ account_id: accountId }), { auth: true, onRevalidated })
}

export function putOperatorReserveWorkspace(accountId, body) {
  return request(PATH + '/reserve-workspace?' + new URLSearchParams({ account_id: accountId }), {
    method: 'PUT', auth: true, expectedUserId: captureAuthSession()?.userId, body
  })
}

export function previewOperatorPanel(body) {
  return request(PATH + '/panel/preview', { method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId, body })
}

export function getGarrisonOptions({ accountId, userId, targets }) {
  return request(PATH + '/panel/garrison-options', {
    method: 'POST', auth: true, expectedUserId: userId, body: {
      account_id: accountId,
      targets: targets.map(({ operatorId, stat, threshold }) => ({ operator_id: operatorId, stat, threshold })),
    },
  })
}

export async function getCurrentOperatorPanels(accountId, operatorIds) {
  const expectedUserId = captureAuthSession()?.userId
  const batches = []
  for (let start = 0; start < operatorIds.length; start += 100) {
    batches.push(request(PATH + '/panel/current', {
      method: 'POST', auth: true, expectedUserId, body: { account_id: accountId, operator_ids: operatorIds.slice(start, start + 100) }
    }))
  }
  const panels = await Promise.all(batches)
  return Object.assign({}, ...panels)
}

export function getOperatorOrganization(accountId, onRevalidated) {
  return request(PATH + '/organization?' + new URLSearchParams({ account_id: accountId }), { auth: true, onRevalidated })
}

export function putOperatorOrganization(accountId, body) {
  return request(PATH + '/organization?' + new URLSearchParams({ account_id: accountId }), {
    method: 'PUT', auth: true, expectedUserId: captureAuthSession()?.userId, body
  })
}

// —— 统一子账号（库存 × 密探共用） ——
// 账号 CRUD 已统一到 /v1/accounts（见 src/api/accounts.js）。
// 这里以 Operator* 别名导出（兼容既有调用方），实现上与库存页共用同一批子账号。
export {
  listAccounts as listOperatorAccounts,
  createAccount as createOperatorAccount,
  updateAccountGame as updateOperatorAccountGame,
  renameAccount as renameOperatorAccount,
  deleteAccount as deleteOperatorAccount
} from './accounts.js'

// —— 密探公开目录 ——

// 密探图鉴（公开，无需登录）
// 返回 { format, version, catalog_version, operators: [{ id, name, alias,
//   rarity, prof, sub_prof?, games, discs, star_stones?, special_oddity_name,
//   oddity_schema: { attack, hp, special }, incomplete_fields }] }
export function getOperatorCatalog({ fresh = false, waitForFresh = false } = {}) {
  if (fresh) return request(PATH + '/catalog', { cache: 'reload' })
  return readCatalog('operator', PATH + '/catalog', 'operators', { waitForFresh })
}

// 仅移除公共图鉴已删除的 ID；后端保留导入历史并记录清理事件。
export function removeOrphanOperatorCurrent({ accountId, operatorId } = {}) {
  const params = new URLSearchParams({ account_id: accountId })
  return request(PATH + '/current/' + encodeURIComponent(operatorId) + '?' + params, {
    method: 'DELETE',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
  })
}

// —— 密探分享 ——

function sharePath(accountId, suffix = '') {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const query = params.toString()
  return PATH + '/share' + suffix + (query ? '?' + query : '')
}

export function getOperatorShare(accountId) {
  return request(sharePath(accountId), { auth: true })
}

export function createOperatorShare(accountId) {
  return request(sharePath(accountId), { method: 'PUT', auth: true, expectedUserId: captureAuthSession()?.userId })
}

export function regenerateOperatorShare(accountId) {
  return request(sharePath(accountId, '/regenerate'), { method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId })
}

export function revokeOperatorShare(accountId) {
  return request(sharePath(accountId), { method: 'DELETE', auth: true, expectedUserId: captureAuthSession()?.userId })
}

export { viewOperatorShare } from './shareView.js'

// —— 个人密探数据 ——

// 导入（POST，需登录）——body 为完整交换文档 v2（snake_case 原样透传）
// 响应 { accepted, duplicates, superseded, warnings: [] }
export function importOperator(doc) {
  return request(PATH + '/import', {
    method: 'POST',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: doc
  })
}

// v3/v4/v5 导入预览（只校验和计算差异，不写 current / 库存）。
// body 为 { document, account_mapping, confirm_review }。
export function previewOperatorImport(body) {
  return request(PATH + '/import/preview', {
    method: 'POST',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: body
  })
}

export function listOperatorScanReviews(accountId) {
  return request(PATH + '/scan-reviews?' + new URLSearchParams({ account_id: accountId }), { auth: true })
}

export function closeOperatorScanReview({ accountId, recordId, operatorId }) {
  return request(PATH + '/scan-reviews?' + new URLSearchParams({
    account_id: accountId, record_id: recordId, operator_id: operatorId
  }), { method: 'DELETE', auth: true, expectedUserId: captureAuthSession()?.userId })
}

// 当前养成（GET，需登录）——accountId 必填；game?：如鸢/代号鸢/不传=全部
// 返回 [{ user_id, account_id, game, full_baseline_at,
//   entries: { "<char_id>": { elite, star_level, level, disc_loadouts, discs,
//     star_stones, combat_stats, revision, updated_at, listed_baseline_at } }, updated_at }]
export function getOperatorCurrent({ accountId, game } = {}, { fresh, onRevalidated, select } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (game != null && game !== '') params.set('game', game)
  const qs = params.toString()
  return request(PATH + '/current' + (qs ? '?' + qs : ''), { auth: true, fresh, onRevalidated, select })
}

// 当前养成局部校正（PATCH，需登录）——只提交请求中出现的字段；
// 支持 level、elite、star_level、disc_loadouts、star_stones、combat_stats；
// combat_stats.display_mode 记忆攻/生上次保存时的 auto/manual 选择；
// 目标 entry 不存在时由后端以 expected_revision=0 创建；
// expected_revision 必填，冲突时 request() 会保留 409/code 供调用方处理。
export async function patchOperatorCurrent({ accountId, operatorId, game, patch } = {}) {
  const expectedUserId = captureAuthSession()?.userId
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (game != null && game !== '') params.set('game', game)
  const qs = params.toString()
  let body = patch
  if (patch?.combat_stats && typeof patch.combat_stats === 'object' && !Array.isArray(patch.combat_stats)) {
    const stats = { ...patch.combat_stats }
    if (stats.observed_inputs && typeof stats.observed_inputs === 'object' && !Array.isArray(stats.observed_inputs)) {
      stats.observed_inputs = { ...stats.observed_inputs }
    }
    // 服务端签名最多 256 字符；仅压缩请求副本，保留本地完整指纹用于草稿变化比较。
    for (const [node, key] of [
      [stats, 'combat_input_signature'],
      [stats.observed_inputs, 'oddities_signature'],
      [stats.observed_inputs, 'equipped_star_stones_signature']
    ]) {
      if (typeof node?.[key] !== 'string' || node[key].length <= 256) continue
      node[key] = 'sha256:' + await sha256(node[key])
    }
    body = { ...patch, combat_stats: stats }
  }
  return request(PATH + '/current/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'PATCH',
    auth: true,
    expectedUserId,
    body
  })
}

// —— 主观养成标注（状态 / 备注） ——

export function getOperatorAnnotations(accountId, onRevalidated) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/annotations' + (qs ? '?' + qs : ''), { auth: true, onRevalidated })
}

export function putOperatorAnnotation({ accountId, operatorId, annotation } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/annotations/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'PUT',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: annotation
  })
}

// —— 云端养成目标 ——

export function getOperatorGrowthTargets(accountId, onRevalidated) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/growth-targets' + (qs ? '?' + qs : ''), { auth: true, onRevalidated })
}

export function putOperatorGrowthTarget({ accountId, operatorId, target } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/growth-targets/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'PUT',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: target
  })
}

export function deleteOperatorGrowthTarget({ accountId, operatorId, expectedRevision } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  params.set('expected_revision', String(Number(expectedRevision) || 0))
  const qs = params.toString()
  return request(PATH + '/growth-targets/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'DELETE',
    auth: true,
    expectedUserId: captureAuthSession()?.userId
  })
}

// —— 心纸统计独立目标（与养成规划目标互相独立） ——

export function operatorHeartPickups(accountId, game, body) {
  const query = new URLSearchParams({ account_id: accountId, game })
  return request(PATH + '/heart-pickups?' + query, {
    method: body ? 'PUT' : 'GET', auth: true, expectedUserId: captureAuthSession()?.userId,
    fresh: true, body
  })
}

export function getOperatorHeartTargets(accountId, onRevalidated) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/heart-targets' + (qs ? '?' + qs : ''), { auth: true, onRevalidated })
}

export function putOperatorHeartTarget({ accountId, operatorId, target } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/heart-targets/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'PUT',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: target
  })
}

export function deleteOperatorHeartTarget({ accountId, operatorId, expectedRevision } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  params.set('expected_revision', String(Number(expectedRevision) || 0))
  const qs = params.toString()
  return request(PATH + '/heart-targets/' + encodeURIComponent(operatorId) + (qs ? '?' + qs : ''), {
    method: 'DELETE',
    auth: true,
    expectedUserId: captureAuthSession()?.userId
  })
}

// —— 服务端权威快捷提升 ——

export function previewOperatorUpgrade({ accountId, game, operatorId, dimension, target, expectedOperatorRevision, skipBreakthroughMaterials } = {}) {
  const body = {
    account_id: accountId,
    game: game,
    operator_id: operatorId,
    dimension: dimension,
    target: target,
    expected_operator_revision: Number(expectedOperatorRevision) || 0
  }
  if (skipBreakthroughMaterials) body.skip_breakthrough_materials = true
  return request(PATH + '/upgrades/preview', {
    method: 'POST',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    body: body
  })
}

export function executeOperatorUpgrade({ accountId, game, operatorId, dimension, target, expectedOperatorRevision, expectedInventoryRevision, previewToken, idempotencyKey, skipBreakthroughMaterials } = {}) {
  const body = {
    account_id: accountId,
    game: game,
    operator_id: operatorId,
    dimension: dimension,
    target: target,
    expected_operator_revision: Number(expectedOperatorRevision) || 0,
    expected_inventory_revision: Number(expectedInventoryRevision) || 0,
    preview_token: previewToken
  }
  if (skipBreakthroughMaterials) body.skip_breakthrough_materials = true
  return request(PATH + '/upgrades/execute', {
    method: 'POST',
    auth: true,
    expectedUserId: captureAuthSession()?.userId,
    headers: { 'Idempotency-Key': idempotencyKey },
    body: body
  })
}

// 导入记录列表（GET，需登录）——{ accountId, game?, cursor?, limit? }
// 返回 { items: [{ account_id, record_id, record_type, game, snapshot_scope,
//   effective_at, received_at, snapshot_effect, entries }], next_cursor }
export function listOperatorRecords({ accountId, game, cursor, limit } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (game != null && game !== '') params.set('game', game)
  if (cursor != null && cursor !== '') params.set('cursor', cursor)
  if (limit != null) params.set('limit', String(limit))
  const qs = params.toString()
  return request(PATH + '/records' + (qs ? '?' + qs : ''), { auth: true })
}

// 删除单条记录（DELETE，需登录）——删除后后端重放剩余记录重建养成状态
export function deleteOperatorRecord(recordId, accountId) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  const qs = params.toString()
  return request(PATH + '/records/' + encodeURIComponent(recordId) + (qs ? '?' + qs : ''), {
    method: 'DELETE',
    auth: true,
    expectedUserId: captureAuthSession()?.userId
  })
}

// 导出（GET，需登录）——{ accountId?, scope?, version? }
// 二选一：account_id（单账号）或 scope=all（全部账号）。
// version 默认 2；version=3 保留旧标量；version=4 记录独立huaji和来源；version=5 同时保留等级突破及采集快照。
// 直接返回交换文档（无 ApiResult 包装），故用 raw。
export function exportOperator({ accountId, scope, version } = {}) {
  const params = new URLSearchParams()
  if (accountId != null && accountId !== '') params.set('account_id', accountId)
  if (scope != null && scope !== '') params.set('scope', scope)
  if (version != null) params.set('version', String(version))
  const qs = params.toString()
  return request(PATH + '/export' + (qs ? '?' + qs : ''), { auth: true, raw: true })
}

// —— 密探公共图鉴管理（仅管理员，/v1/admin/operator-catalog） ——
// 管理的是「公共图鉴背后的全局字典」（有哪些密探、长什么样），
// 与个人子账号的养成档案严格分离。
const ADMIN_PATH = '/v1/admin/operator-catalog'

// 管理员全量列表（含内部字段 star_stones / catalog_version / created_at）
// 返回 [{ id, name, alias, rarity, prof, sub_prof, games, discs, star_stones,
//   sp_of, special_oddity_name, oddity_schema, incomplete_fields,
//   catalog_version, created_at }]
export function listAdminOperatorCatalog() {
  return request(ADMIN_PATH, { auth: true })
}

async function writeOperatorCatalog(path, options) {
  const result = await request(path, { ...options, expectedUserId: captureAuthSession()?.userId })
  invalidateCatalogs('operator', 'inventory', ...recruitmentCatalogKeys)
  return result
}

// 新增密探目录（body 字段：subProf / starStones / spOf /
// specialOddityName 用 camelCase；
// discs 条目用 ot_name，与后端 OperatorCatalogWriteRequest 契约一致）
export function createAdminOperatorCatalog(entry) {
  return writeOperatorCatalog(ADMIN_PATH, { method: 'POST', auth: true, body: entry })
}

// 更新密探目录（path id 与 body id 必须一致）
export function updateAdminOperatorCatalog(operatorId, entry) {
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId), {
    method: 'PUT',
    auth: true,
    body: entry
  })
}

// 删除密探目录
export function deleteAdminOperatorCatalog(operatorId) {
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId), {
    method: 'DELETE',
    auth: true
  })
}

// 上传/替换密探头像（multipart，仅管理员）——上传即存、即时生效。
// file 为 File/Blob；成功后返回更新后的目录条目（含 avatar 相对路径）。
export function uploadAdminOperatorAvatar(operatorId, file) {
  const form = new FormData()
  form.append('file', file)
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/avatar', {
    method: 'PUT',
    auth: true,
    multipart: true,
    body: form
  })
}

// 删除密探头像（仅管理员）——移除磁盘文件并置空字典字段
export function deleteAdminOperatorAvatar(operatorId) {
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/avatar', {
    method: 'DELETE',
    auth: true
  })
}

export function uploadXinzhi(operatorId, file) {
  const form = new FormData()
  form.append('file', file)
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/xinzhi', {
    method: 'PUT', auth: true, multipart: true, body: form
  })
}

export function deleteXinzhi(operatorId) {
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/xinzhi', {
    method: 'DELETE', auth: true
  })
}

export async function previewOperatorPortrait(file) {
  const form = new FormData()
  form.append('file', file)
  const { blob } = await request(ADMIN_PATH + '/portrait/preview', {
    method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId,
    multipart: true, body: form, responseType: 'blob', timeoutMs: 30000
  })
  return blob
}

export function uploadOperatorPortrait(operatorId, file) {
  const form = new FormData()
  form.append('file', file, 'portrait.png')
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/portrait', {
    method: 'PUT', auth: true, multipart: true, body: form
  })
}

export function deleteOperatorPortrait(operatorId) {
  return writeOperatorCatalog(ADMIN_PATH + '/' + encodeURIComponent(operatorId) + '/portrait', {
    method: 'DELETE', auth: true
  })
}

export function previewOperatorUpgradeUndo(accountId, transactionId) {
  return request(PATH + '/upgrades/' + encodeURIComponent(transactionId) + '/undo-preview', {
    method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId, body: { account_id: accountId }
  })
}

export function undoOperatorUpgrade(accountId, transactionId) {
  return request(PATH + '/upgrades/' + encodeURIComponent(transactionId) + '/undo', {
    method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId, body: { account_id: accountId }
  })
}

export function getBattlePanelCatalog() {
  return request(PATH + '/panel/battle/catalog', { auth: true })
}

export function previewBattlePanel(input) {
  return request(PATH + '/panel/battle/preview', { method: 'POST', auth: true, expectedUserId: captureAuthSession()?.userId, body: input })
}

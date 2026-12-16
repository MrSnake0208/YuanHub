// 反馈工单接口封装（对照 BackEndV3-Share 契约）
import { request } from './request.js'
import { instanceAllows } from '../config/instanceFeatures.js'
import { feedbackDiagnostics } from '../config/buildInfo.js'
import { isFeedbackType } from '../utils/feedbackPublic.js'

// 创建反馈。type 是反馈类型，category 是后端提供的反馈板块。
// 只在本单主动勾选时附送设备与版本信息。
export async function createFeedback(payload) {
  const rawType = String(payload.type || 'OTHER').trim().toUpperCase()
  const rawCategory = String(payload.category || '').trim().toUpperCase()
  const rawArea = String(payload.area || '').trim().toUpperCase()
  const legacyType = rawType === 'FEEDBACK' && isFeedbackType(rawCategory) ? rawCategory : rawType
  if (!isFeedbackType(legacyType) && legacyType !== 'FEEDBACK') throw new Error('请选择有效的反馈类型')
  const category = rawType === 'FEEDBACK'
    ? (rawArea || (isFeedbackType(rawCategory) ? '' : rawCategory) || 'OTHER')
    : (rawCategory === rawType && rawArea ? rawArea : rawCategory || rawArea || 'OTHER')
  const title = payload.title ? String(payload.title).trim() : ''
  const body = {
    type: legacyType,
    category,
    content: payload.content,
    media_ids: payload.mediaIds || [],
    public_consent: payload.publicConsent === true && instanceAllows('crossUserVisibility'),
    client_info_consent: payload.clientInfoConsent === true
  }
  if (body.client_info_consent) body.diagnostics = feedbackDiagnostics()
  // 标题仍兼容旧请求；私人表单不发送标题。
  if (title) body.title = title
  const data = await request('/v1/reports', { method: 'POST', auth: true, body })
  return normalizeFeedback(data)
}

function normalizeDiagnostics(value) {
  if (!value || typeof value !== 'object') return null
  const productVersion = value.productVersion ?? value.product_version ?? ''
  const frontendCommit = value.frontendCommit ?? value.frontend_commit ?? ''
  const buildTime = value.buildTime ?? value.build_time ?? ''
  if (!productVersion && !frontendCommit && !buildTime) return null
  return {
    productVersion: String(productVersion || ''),
    frontendCommit: String(frontendCommit || ''),
    buildTime: String(buildTime || '')
  }
}

export function normalizeFeedbackMessage(message) {
  if (!message || typeof message !== 'object') return message
  const canonicalSenderKind = message.senderKind ?? message.sender_kind
  const senderKind = canonicalSenderKind == null ? '' : String(canonicalSenderKind).toUpperCase()
  return {
    ...message,
    senderKind,
    author: normalizeUser(message.author),
    isAdmin: canonicalSenderKind != null
      ? senderKind === 'ADMIN'
      : Boolean(message.isAdmin ?? message.is_admin ?? false),
    createdAt: message.createdAt ?? message.created_at ?? null,
    images: Array.isArray(message.images) ? message.images.map(image => ({
      ...image, url: '', privateStorage: (image.privateStorage ?? image.private_storage) === true
    })) : [],
    files: Array.isArray(message.files)
      ? message.files.map(file => ({
          ...file,
          id: file.id || '',
          name: file.name || '',
          mime: file.mime || 'application/octet-stream',
          size: Number(file.size || 0),
          downloadUrl: file.downloadUrl ?? file.download_url ?? ''
        }))
      : []
  }
}

function normalizeUser(user) {
  if (!user || typeof user !== 'object') return null
  return {
    ...user,
    id: user.id || user.userId || user.user_id || '',
    userName: user.userName ?? user.user_name ?? ''
  }
}

export function normalizeFeedback(report) {
  if (!report || typeof report !== 'object') return report
  const rawType = String(report.type || '').trim().toUpperCase()
  const rawCategory = String(report.category || '').trim().toUpperCase()
  const rawArea = String(report.area || '').trim().toUpperCase()
  const legacyCategory = rawType === 'FEEDBACK' && isFeedbackType(rawCategory)
  // 后端返回已归一的 area；旧响应仍优先使用 area。
  const category = rawArea || (legacyCategory ? 'OTHER' : rawCategory) || 'OTHER'
  const type = legacyCategory ? rawCategory : rawType
  const rawQuota = report.quota && typeof report.quota === 'object' ? report.quota : null
  const reporter = normalizeUser(report.reporter)
  const handler = normalizeUser(report.handler)
  const rawLastMessage = report.lastMessage ?? report.last_message
  const lastMessage = rawLastMessage && typeof rawLastMessage === 'object'
    ? normalizeFeedbackMessage(rawLastMessage)
    : null
  const lastMessageId = report.lastMessageId
    ?? report.last_message_id
    ?? lastMessage?.id
    ?? ''
  const lastMessageCreatedAt = report.lastMessageCreatedAt
    ?? report.last_message_created_at
    ?? lastMessage?.createdAt
    ?? null
  const lastMessageSender = report.lastMessageSender
    ?? report.last_message_sender
    ?? lastMessage?.senderKind
    ?? ''
  const updatedAt = report.updatedAt ?? report.updated_at ?? null
  const lastReporterMessageIndex = report.lastReporterMessageIndex
    ?? report.last_reporter_message_index
    ?? null
  const diagnosticReport = report.diagnosticReport ?? report.diagnostic_report
  return {
    ...report,
    type,
    category,
    // area remains a read-only alias for older page consumers.
    area: category,
    // 旧工单没有 diagnostics 时保持 null，页面需要兼容。
    diagnostics: normalizeDiagnostics(report.diagnostics ?? report.diagnostics_data),
    source: report.source ?? null,
    diagnosticReport: diagnosticReport ? {
      ...diagnosticReport,
      issueCodes: diagnosticReport.issueCodes ?? diagnosticReport.issue_codes ?? [],
      operatorIds: diagnosticReport.operatorIds ?? diagnosticReport.operator_ids ?? [],
      resourceVersion: diagnosticReport.resourceVersion ?? diagnosticReport.resource_version,
      uiScript: diagnosticReport.uiScript ?? diagnosticReport.ui_script,
      issues: (diagnosticReport.issues ?? []).map(issue => ({
        ...issue,
        errorType: issue.errorType ?? issue.error_type,
        operatorIds: issue.operatorIds ?? issue.operator_ids ?? [],
        candidateOperatorIds: issue.candidateOperatorIds ?? issue.candidate_operator_ids ?? [],
        ocrSamples: issue.ocrSamples ?? issue.ocr_samples ?? []
      }))
    } : null,
    status: String(report.status || '').toUpperCase(),
    hasAdminReply: report.hasAdminReply ?? report.has_admin_reply ?? false,
    lastMessageSender: lastMessageSender == null ? '' : String(lastMessageSender).toUpperCase(),
    lastMessageId,
    lastMessageCreatedAt: lastMessageCreatedAt ?? updatedAt,
    lastMessageIndex: report.lastMessageIndex ?? report.last_message_index ?? null,
    lastReporterMessageId: report.lastReporterMessageId ?? report.last_reporter_message_id ?? null,
    lastReporterMessageCreatedAt: report.lastReporterMessageCreatedAt
      ?? report.last_reporter_message_created_at
      ?? null,
    lastReporterMessageIndex: lastReporterMessageIndex == null || !Number.isFinite(Number(lastReporterMessageIndex))
      ? null
      : Number(lastReporterMessageIndex),
    // 公开共创字段：后端全局 SNAKE_CASE，这里同时兼容 camelCase。
    title: report.title ?? null,
    publicConsent: (report.publicConsent ?? report.public_consent) === true,
    visibility: String(report.visibility || 'PRIVATE').toUpperCase(),
    publicTitle: report.publicTitle ?? report.public_title ?? null,
    publicSummary: report.publicSummary ?? report.public_summary ?? null,
    publicStatus: report.publicStatus ?? report.public_status ?? null,
    supportCount: Number(report.supportCount ?? report.support_count ?? 0),
    mergedIntoId: report.mergedIntoId ?? report.merged_into_id ?? null,
    mergedCount: Number(report.mergedCount ?? report.merged_count ?? 0),
    mergedSourceIds: report.mergedSourceIds ?? report.merged_source_ids ?? [],
    workArea: report.workArea ?? report.work_area ?? category,
    product: report.product ?? null,
    teamUnread: Boolean(report.teamUnread ?? report.team_unread),
    needsReply: Boolean(report.needsReply ?? report.needs_reply),
    ...(report.parking && { parking: { ...report.parking, byName: report.parking.byName ?? report.parking.by_name } }),
    firstUnreadMessageId: report.firstUnreadMessageId ?? report.first_unread_message_id ?? null,
    imageCount: report.imageCount ?? report.image_count ?? null,
    fileCount: report.fileCount ?? report.file_count ?? null,
    messageCount: report.messageCount ?? report.message_count ?? null,
    publishedAt: report.publishedAt ?? report.published_at ?? null,
    publicUpdatedAt: report.publicUpdatedAt ?? report.public_updated_at ?? null,
    completedAt: report.completedAt ?? report.completed_at ?? null,
    targetVersionId: report.targetVersionId ?? report.target_version_id ?? null,
    targetVersionLabel: report.targetVersionLabel ?? report.target_version_label ?? null,
    completedVersionId: report.completedVersionId ?? report.completed_version_id ?? null,
    completedVersionLabel: report.completedVersionLabel ?? report.completed_version_label ?? null,
    createdAt: report.createdAt ?? report.created_at ?? null,
    handledAt: report.handledAt ?? report.handled_at ?? null,
    updatedAt,
    mediaIds: report.mediaIds ?? report.media_ids ?? [],
    reporter,
    reporterName: report.reporterName ?? report.reporter_name ?? reporter?.userName ?? '',
    reporterUserId: report.reporterUserId ?? report.reporter_user_id ?? reporter?.id ?? '',
    handler,
    quota: rawQuota
      ? {
          ...rawQuota,
          pendingCount: rawQuota.pendingCount ?? rawQuota.pending_count ?? 0,
          pendingLimit: rawQuota.pendingLimit ?? rawQuota.pending_limit ?? 0,
          canAppend: rawQuota.canAppend ?? rawQuota.can_append ?? false
        }
      : null,
    viewerIsReporter: report.viewerIsReporter ?? report.viewer_is_reporter ?? false,
    viewerCanManage: report.viewerCanManage ?? report.viewer_can_manage ?? false,
    lastMessage: lastMessage || undefined,
    messages: Array.isArray(report.messages) ? report.messages.map(normalizeFeedbackMessage) : []
  }
}

// 获取反馈列表
export async function listFeedback(params = {}) {
  const qs = new URLSearchParams()
  if (params.page != null) qs.set('page', String(params.page))
  if (params.pageSize != null) qs.set('pageSize', String(params.pageSize))
  if (params.status) qs.set('status', params.status)
  if (params.type) qs.set('type', params.type)
  if (params.category) qs.set('category', params.category)
  else if (params.area) qs.set('area', params.area)
  if (params.product && (params.mine === true || params.workflowQueue)) qs.set('product', params.product)
  if (!params.workflowQueue && params.mine != null) qs.set('mine', String(params.mine))
  if (params.reporterUserId) qs.set('reporterUserId', params.reporterUserId)
  if (params.q) qs.set('q', params.q)
  if (params.sortBy) qs.set('sortBy', params.sortBy)
  if (params.sortOrder) qs.set('sortOrder', params.sortOrder)
  if (params.workflowQueue) qs.set('queue', params.workflowQueue)
  if (params.workArea) qs.set('workArea', params.workArea)
  for (const key of ['source', 'feature', 'outcome', 'issueCode', 'operatorId', 'resourceVersion', 'reason']) {
    if (params[key]) qs.set(key, params[key])
  }
  if (params.diagnosticCounts) qs.set('diagnosticCounts', 'true')
  const query = qs.toString()
  const base = params.workflowQueue ? '/v1/admin/feedback/queue' : '/v1/reports'
  const data = await request(`${base}${query ? '?' + query : ''}`, { auth: true })
  const items = Array.isArray(data)
    ? data
    : Array.isArray(data && data.reports)
      ? data.reports
      : Array.isArray(data && data.items)
        ? data.items
        : []
  return {
    items: items.map(normalizeFeedback),
    diagnosticCounts: data?.diagnosticCounts ?? data?.diagnostic_counts ?? {},
    nextCursor: data && (data.nextCursor ?? data.next_cursor) || null,
    total: data && data.total != null ? data.total : items.length,
    page: data && data.page != null ? data.page : Number(params.page || 1),
    pageSize: data && (data.pageSize ?? data.page_size) != null
      ? (data.pageSize ?? data.page_size)
      : items.length
  }
}

export function listMyFeedback(params = {}) {
  return listFeedback({ ...params, mine: true })
}

export async function getMyFeedbackUnreadProducts(userId) {
  const data = await request('/v1/reports/unread-products', { auth: true, expectedUserId: userId, cache: 'no-store', dedupe: false })
  return data.products
}

export function listManagedFeedback(params = {}) {
  return listFeedback({ ...params, mine: false })
}

export function listWorkflowFeedback(params = {}) {
  const { queue = 'PENDING', ...filters } = params
  return listFeedback({ ...filters, workflowQueue: queue })
}

export async function getManagedFeedbackUnread(userId) {
  const path = '/v1/admin/feedback/queue/unread-summary'
  let data
  try {
    data = await request(path, { auth: true, expectedUserId: userId })
  } catch (error) {
    // 旧后端没有这个路由，沿用已授权队列的分页读取。
    if (error?.status === 404 && !error.code && [path, path.slice(1)].some(p => error.message === '请求资源 ' + p + ' 不存在')) return null
    throw error
  }
  if (!Array.isArray(data)) throw new Error('管理反馈未读摘要格式不正确')
  return data.map(item => {
    const lastReporterMessageId = item?.last_reporter_message_id ?? item?.lastReporterMessageId ?? null
    if (typeof item?.id !== 'string' || !item.id || (lastReporterMessageId !== null && typeof lastReporterMessageId !== 'string')) {
      throw new Error('管理反馈未读摘要缺少工单或消息编号')
    }
    return { id: item.id, lastReporterMessageId, product: item.product }
  })
}

// Counts share the queue's authorization and filters; never infer them from one page.
export async function getFeedbackQueueCounts(queues, params = {}) {
  const entries = await Promise.all(queues.map(async queue => [
    queue, (await listWorkflowFeedback({ ...params, queue, page: 1, pageSize: 1 })).total
  ]))
  return Object.fromEntries(entries)
}

// 获取单个反馈详情
export function getFeedbackAccess() {
  return request('/v1/reports/access', { auth: true })
}

export function listFeedbackAccessGrants() {
  return request('/v1/admin/feedback-access', { auth: true })
}

export function createFeedbackCategory(label) {
  return request('/v1/admin/feedback-categories', { method: 'POST', auth: true, body: { label } })
}

export function renameFeedbackCategory(key, label) {
  return request('/v1/admin/feedback-categories/' + encodeURIComponent(key), {
    method: 'PUT', auth: true, body: { label }
  })
}

export function reorderFeedbackCategories(keys, expectedKeys) {
  return request('/v1/admin/feedback-categories/order', {
    method: 'PUT', auth: true, body: { keys, expected_keys: expectedKeys }
  })
}

export function setFeedbackCategoryHidden(key, hidden) {
  return request('/v1/admin/feedback-categories/' + encodeURIComponent(key) + '/visibility', {
    method: 'PUT', auth: true, body: { hidden }
  })
}

export function updateFeedbackAccessGrant(userId, grant) {
  return request('/v1/admin/feedback-access/' + encodeURIComponent(userId), {
    method: 'PUT',
    auth: true,
    body: {
      ...(grant.notificationAreas ? { notification_areas: grant.notificationAreas } : {
        receive_categories: grant.receiveCategories || grant.receiveAreas || []
      }),
      ...(grant.scopeAreas ? { scope_areas: grant.scopeAreas } : {
        manage_categories: grant.manageCategories || grant.manageAreas || [],
        feedback_roles: grant.feedbackRoles || [],
        owner_areas: grant.ownerAreas
      }),
      expected_revision: grant.expectedRevision,
      operator_areas: grant.operatorAreas || [],
    }
  })
}

export function deleteFeedbackAccessGrant(userId, expectedRevision) {
  const query = expectedRevision ? '?expected_revision=' + encodeURIComponent(expectedRevision) : ''
  return request('/v1/admin/feedback-access/' + encodeURIComponent(userId) + query, {
    method: 'DELETE',
    auth: true
  })
}

export async function getFeedback(id) {
  const data = await request(`/v1/reports/${encodeURIComponent(id)}`, { auth: true })
  return normalizeFeedback(data)
}

export async function getManagedFeedback(id) {
  const { reporter_email, reporterEmail, ...detail } = await request(
    `/v1/admin/feedback/${encodeURIComponent(id)}`, { auth: true, cache: 'no-store' }
  )
  const report = normalizeFeedback(detail)
  return { ...report, parking: report.parking ?? null }
}

export function revealReporterContact(id, purpose, password, expectedUserId, signal) {
  return request(`/v1/admin/feedback/${encodeURIComponent(id)}/reporter-contact`, {
    method: 'POST', auth: true, cache: 'no-store', expectedUserId, signal, body: { purpose, password }
  })
}

export function downloadFeedbackAttachment(reportId, mediaId) {
  return request(
    `/v1/reports/${encodeURIComponent(reportId)}/attachments/${encodeURIComponent(mediaId)}`,
    { auth: true, responseType: 'blob' }
  )
}

async function appendFeedbackMessage(id, body, actorMode) {
  const data = await request(`/v1/reports/${encodeURIComponent(id)}/messages`, {
    method: 'POST',
    auth: true,
    body: {
      content: body.content,
      media_ids: body.mediaIds || [],
      actor_mode: actorMode
    }
  })
  return normalizeFeedback(data)
}

export function appendMyFeedbackMessage(id, body) {
  return appendFeedbackMessage(id, body, 'REPORTER')
}

export function appendManagedFeedbackMessage(id, body) {
  return appendFeedbackMessage(id, body, 'ADMIN')
}

async function updateFeedbackStatus(id, status, actorMode, reason, completePublicFeedback = true) {
  const data = await request(`/v1/reports/${encodeURIComponent(id)}/status`, {
    method: 'PATCH',
    auth: true,
    body: {
      status: String(status).toUpperCase(),
      actor_mode: actorMode,
      reason: reason || null,
      ...(actorMode === 'ADMIN' ? { complete_public_feedback: completePublicFeedback === true && instanceAllows('crossUserVisibility') } : {})
    }
  })
  return normalizeFeedback(data)
}

export function updateMyFeedbackStatus(id, status) {
  return updateFeedbackStatus(id, status, 'REPORTER')
}

export function updateManagedFeedbackStatus(id, status, reason, completePublicFeedback = true) {
  return updateFeedbackStatus(id, status, 'ADMIN', reason, completePublicFeedback)
}

async function workflowAction(id, action, body) {
  const data = await request(`/v1/admin/feedback/${encodeURIComponent(id)}/${action}`, {
    method: 'POST', auth: true, body
  })
  return normalizeFeedback(data)
}

export const changeFeedbackWorkArea = (id, workArea, note) => workflowAction(id, 'work-area', { work_area: workArea, note })
export const parkFeedback = (id, reason, reply) => workflowAction(id, 'park', { reason, reply })
export const unparkFeedback = async id => ({ ...await workflowAction(id, 'unpark'), parking: null })
export const markManagedFeedbackRead = (id, messageId) => workflowAction(id, 'read', { message_id: messageId })
export const listFeedbackWorkflowEvents = async id => (await request(`/v1/admin/feedback/${encodeURIComponent(id)}/events`, { auth: true }))
  .map(event => ({
    ...event,
    actorUserId: event.actorUserId ?? event.actor_user_id ?? '',
    createdAt: event.createdAt ?? event.created_at ?? null
  }))
export async function unpublishFeedback(id) {
  const data = await request(`/v1/admin/feedback/${encodeURIComponent(id)}/unpublish`, {
    method: 'PATCH', auth: true
  })
  return normalizeFeedback(data)
}

export async function mergeFeedback(id, targetFeedbackId) {
  const data = await request(`/v1/admin/feedback/${encodeURIComponent(id)}/merge`, {
    method: 'POST',
    auth: true,
    body: { target_feedback_id: targetFeedbackId }
  })
  return normalizeFeedback(data)
}

// 修改反馈类型。
export async function updateFeedbackType(id, type) {
  const normalized = String(type || '').trim().toUpperCase()
  if (!isFeedbackType(normalized)) throw new Error('请选择有效的反馈类型')
  const data = await request(`/v1/admin/feedback/${encodeURIComponent(id)}/type`, {
    method: 'PATCH',
    auth: true,
    body: { type: normalized }
  })
  return normalizeFeedback(data)
}

// 获取反馈管理可关联的版本：目标版本可包含草稿，完成版本需由调用方筛 published=true。
export async function listFeedbackVersionOptions() {
  const data = await request('/v1/admin/feedback/version-options', { auth: true })
  const items = Array.isArray(data) ? data : []
  return items
    .map(item => ({
      id: String(item?.id || ''),
      versionLabel: String(item?.versionLabel ?? item?.version_label ?? ''),
      published: Boolean(item?.published)
    }))
    .filter(item => item.id && item.versionLabel)
}

// 关联/清除目标版本与完成版本;传 null 或空字符串表示清除。
export async function updateFeedbackVersions(id, payload = {}) {
  const data = await request(`/v1/admin/feedback/${encodeURIComponent(id)}/versions`, {
    method: 'PATCH',
    auth: true,
    body: {
      target_version_id: payload.targetVersionId || null,
      completed_version_id: payload.completedVersionId || null
    }
  })
  return normalizeFeedback(data)
}

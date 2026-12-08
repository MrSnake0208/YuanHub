import { request } from './request.js'
import { normalizeAdminAccess } from '../utils/authPermissions.js'

function pick(value, camelKey, snakeKey, fallback = '') {
  if (!value || typeof value !== 'object') return fallback
  return value[camelKey] ?? value[snakeKey] ?? fallback
}

export async function getCurrentAdminAccess() {
  return normalizeAdminAccess(await request('/v1/admin/access/me', { auth: true }))
}

export function normalizeAdminRoleUser(value) {
  return {
    userId: pick(value, 'userId', 'user_id'),
    userName: pick(value, 'userName', 'user_name'),
    activated: value && value.activated === true,
    roles: Array.isArray(value && value.roles) ? value.roles.slice() : [],
    grantedBy: pick(value, 'grantedBy', 'granted_by'),
    grantedAt: pick(value, 'grantedAt', 'granted_at'),
    updatedBy: pick(value, 'updatedBy', 'updated_by'),
    updatedAt: pick(value, 'updatedAt', 'updated_at')
  }
}

export async function listAdminRoleUsers() {
  const data = await request('/v1/admin/roles/users', { auth: true })
  return Array.isArray(data) ? data.map(normalizeAdminRoleUser) : []
}

export async function replaceAdminRoles(userId, roles) {
  const data = await request('/v1/admin/roles/users/' + encodeURIComponent(userId), {
    method: 'PUT',
    auth: true,
    body: { roles: Array.isArray(roles) ? roles.slice() : [] }
  })
  return normalizeAdminRoleUser(data)
}

function normalizeAuditSnapshot(value) {
  if (!value || typeof value !== 'object') return null
  const receiveAreas = value.notificationAreas ?? value.notification_areas ?? value.receiveAreas ?? value.receive_areas
  const manageAreas = value.manageAreas || value.manage_areas
  const feedbackCategoryOrder = value.feedbackCategoryOrder || value.feedback_category_order
  return {
    roles: Array.isArray(value.roles) ? value.roles.slice() : [],
    receiveAreas: Array.isArray(receiveAreas) ? receiveAreas.slice() : [],
    ownerAreas: value.ownerAreas ?? value.owner_areas ?? [],
    operatorAreas: value.operatorAreas ?? value.operator_areas ?? [],
    manageAreas: Array.isArray(manageAreas) ? manageAreas.slice() : [],
    feedbackSpaceLabel: value.feedbackSpaceLabel ?? value.feedback_space_label ?? null,
    feedbackSpaceActive: value.feedbackSpaceActive ?? value.feedback_space_active ?? null,
    feedbackCategoryLabel: value.feedbackCategoryLabel || value.feedback_category_label || null,
    feedbackCategoryHidden: value.feedbackCategoryHidden ?? value.feedback_category_hidden ?? null,
    feedbackCategoryOrder: Array.isArray(feedbackCategoryOrder) ? feedbackCategoryOrder.slice() : [],
    helpArticleId: value.helpArticleId ?? value.help_article_id ?? null,
    helpVersion: value.helpVersion ?? value.help_version ?? null,
    helpSourceVersion: value.helpSourceVersion ?? value.help_source_version ?? null,
    helpCategoryName: value.helpCategoryName ?? value.help_category_name ?? null,
    helpCategoryOrder: value.helpCategoryOrder ?? value.help_category_order ?? null,
    helpMediaId: value.helpMediaId ?? value.help_media_id ?? null,
    ledger: value.ledger || null,
    recruitmentAccess: value.recruitmentAccess || value.recruitment_access || null,
    ...(value.beta && typeof value.beta === 'object' && !Array.isArray(value.beta)
      ? { beta: Object.fromEntries(Object.entries(value.beta).filter(([key]) => ['access_mode', 'capacity', 'admissions_paused', 'config_version', 'reason'].includes(key))) }
      : {})
  }
}

export function normalizeAdminAuditLog(value) {
  return {
    id: pick(value, 'id', 'id'),
    actorUserId: pick(value, 'actorUserId', 'actor_user_id'),
    action: pick(value, 'action', 'action'),
    targetUserId: pick(value, 'targetUserId', 'target_user_id', null),
    targetResource: pick(value, 'targetResource', 'target_resource', null),
    before: normalizeAuditSnapshot(value && value.before),
    after: normalizeAuditSnapshot(value && value.after),
    occurredAt: pick(value, 'occurredAt', 'occurred_at'),
    requestId: pick(value, 'requestId', 'request_id', null)
  }
}

export async function listAdminAuditLogs({ page = 1, size = 20 } = {}) {
  const params = new URLSearchParams({ page: String(page), size: String(size) })
  const value = await request('/v1/admin/audit-logs?' + params.toString(), { auth: true })
  const items = Array.isArray(value && value.data) ? value.data.map(normalizeAdminAuditLog) : []
  return {
    hasNext: value && (value.hasNext ?? value.has_next) === true,
    page: Number(value && value.page) || page,
    total: Number(value && value.total) || 0,
    data: items
  }
}

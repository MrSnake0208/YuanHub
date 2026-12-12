// 站内通知接口封装
import { request } from './request.js'

const NOTIFICATION_STATE_EVENT = 'yuanHub:notification-state-change'

function firstDefined(value, ...keys) {
  for (const key of keys) {
    if (value && value[key] !== undefined && value[key] !== null) return value[key]
  }
  return undefined
}

function normalizeCount(value) {
  const count = Number(value)
  return Number.isFinite(count) && count >= 0 ? Math.floor(count) : 0
}

export function normalizeNotification(notification) {
  if (!notification || typeof notification !== 'object') return null
  const events = Array.isArray(notification.events) ? notification.events.map(event => ({
    ...event,
    createdAt: firstDefined(event, 'createdAt', 'created_at')
  })) : []
  const manage = ['FEEDBACK_ASSIGNED', 'FEEDBACK_MESSAGE_FROM_REPORTER', 'FEEDBACK_DEV_HANDOFF', 'FEEDBACK_DEV_RETURN'].includes(notification.kind)
  return {
    ...notification,
    side: notification.side || (manage ? 'manage' : 'personal'),
    canViewTicket: firstDefined(notification, 'canViewTicket', 'can_view_ticket'),
    eventCount: normalizeCount(firstDefined(notification, 'eventCount', 'event_count')) || 1,
    events,
    feedbackSummary: firstDefined(notification, 'feedbackSummary', 'feedback_summary'),
    feedbackStatus: firstDefined(notification, 'feedbackStatus', 'feedback_status'),
    categoryLabel: firstDefined(notification, 'categoryLabel', 'category_label'),
    reporterName: firstDefined(notification, 'reporterName', 'reporter_name'),
    id: firstDefined(notification, 'id') || '',
    kind: firstDefined(notification, 'kind') || '',
    title: firstDefined(notification, 'title') || '',
    body: firstDefined(notification, 'body') || '',
    refType: firstDefined(notification, 'refType', 'ref_type') || '',
    refId: firstDefined(notification, 'refId', 'ref_id') || '',
    readAt: firstDefined(notification, 'readAt', 'read_at') || null,
    createdAt: firstDefined(notification, 'createdAt', 'created_at') || null
  }
}

export function normalizeNotificationList(data) {
  const source = Array.isArray(data)
    ? data
    : Array.isArray(data?.notifications)
      ? data.notifications
      : Array.isArray(data?.items)
        ? data.items
        : []
  const value = data && typeof data === 'object' ? data : {}
  const rawTotal = firstDefined(value, 'total')
  const sides = firstDefined(value, 'unreadBySide', 'unread_by_side')
  return {
    allTotal: normalizeCount(firstDefined(value, 'allTotal', 'all_total', 'total')),
    unreadBySide: { manage: normalizeCount(sides?.manage), personal: normalizeCount(sides?.personal) },
    notifications: source.map(normalizeNotification).filter(Boolean),
    total: rawTotal == null ? source.length : normalizeCount(rawTotal),
    unreadCount: normalizeCount(firstDefined(value, 'unreadCount', 'unread_count')),
    page: normalizeCount(firstDefined(value, 'page')) || 1,
    pageSize: normalizeCount(firstDefined(value, 'pageSize', 'page_size')) || source.length,
    hasNext: Boolean(firstDefined(value, 'hasNext', 'has_next'))
  }
}

export function normalizeUnreadNotificationCount(data) {
  const value = data && typeof data === 'object' ? data : {}
  return { count: normalizeCount(firstDefined(value, 'count', 'unreadCount', 'unread_count')) }
}

function notifyStateChange() {
  if (typeof window === 'undefined' || typeof window.dispatchEvent !== 'function') return
  try {
    window.dispatchEvent(new CustomEvent(NOTIFICATION_STATE_EVENT))
  } catch (_) {
    // The server remains authoritative when event dispatch is unavailable.
  }
}

// 获取通知列表
export async function listNotifications(params = {}) {
  const qs = new URLSearchParams()
  if (params.page != null) qs.set('page', String(params.page))
  if (params.pageSize != null) qs.set('pageSize', String(params.pageSize))
  if (params.unreadOnly != null) qs.set('unreadOnly', String(params.unreadOnly))
  if (params.side && params.side !== 'all') qs.set('side', params.side)
  const query = qs.toString()
  return normalizeNotificationList(await request(`/v1/notifications${query ? '?' + query : ''}`, { auth: true }))
}

// 获取未读通知数
export async function getUnreadNotificationCount() {
  return normalizeUnreadNotificationCount(await request('/v1/notifications/unread-count', { auth: true }))
}

// 标记单条通知已读
export async function markNotificationRead(id, { notify = true } = {}) {
  const result = await request(`/v1/notifications/${encodeURIComponent(id)}/read`, {
    method: 'PATCH',
    auth: true,
    body: {}
  })
  const notification = normalizeNotification(result)
  if (notify) notifyStateChange()
  return notification
}

// 标记全部已读
export async function markAllNotificationsRead() {
  const result = await request('/v1/notifications/read-all', {
    method: 'PATCH',
    auth: true,
    body: {}
  })
  notifyStateChange()
  return {
    updated: normalizeCount(firstDefined(result, 'updated'))
  }
}

// 获取所有未读通知，供反馈列表按 refId 建立逐工单标识。
export async function listUnreadNotifications(params = {}) {
  const pageSize = Number(params.pageSize) > 0 ? Math.floor(Number(params.pageSize)) : 100
  const notifications = []
  let page = 1
  let total = null

  while (page <= 100) {
    const result = await listNotifications({ page, pageSize, unreadOnly: true })
    notifications.push(...result.notifications)
    total = result.total
    if (!result.notifications.length || (total != null && notifications.length >= total)) break
    if (result.notifications.length < result.pageSize) break
    page += 1
  }

  return notifications
}

export function getUnreadFeedbackNotificationRefs(notifications) {
  if (!Array.isArray(notifications)) return []
  const seen = new Set()
  return notifications.reduce((refs, item) => {
    const notification = normalizeNotification(item)
    if (!notification || notification.side === 'manage' || notification.readAt || notification.refType !== 'FEEDBACK' || !notification.refId) return refs
    const refId = String(notification.refId)
    if (seen.has(refId)) return refs
    seen.add(refId)
    refs.push(refId)
    return refs
  }, [])
}

// 个人详情只读提交人侧，管理提醒由管理详情按消息边界清除。
export async function markFeedbackNotificationsRead(refId, notifications) {
  const normalizedRefId = refId == null ? '' : String(refId)
  if (!normalizedRefId) return []
  const source = Array.isArray(notifications)
    ? notifications
    : await listUnreadNotifications()
  const seenIds = new Set()
  const matches = source
    .map(normalizeNotification)
    .filter(item => {
      if (!item || item.side === 'manage' || item.readAt || item.refType !== 'FEEDBACK' || String(item.refId) !== normalizedRefId || !item.id || seenIds.has(item.id)) {
        return false
      }
      seenIds.add(item.id)
      return true
    })
  const marked = []
  for (const item of matches) {
    if (!item.id) continue
    marked.push(await markNotificationRead(item.id, { notify: false }))
  }
  if (marked.length) notifyStateChange()
  return marked
}

export { NOTIFICATION_STATE_EVENT }

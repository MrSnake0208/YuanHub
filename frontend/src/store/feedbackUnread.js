import { computed, reactive, watch } from 'vue'
import { getManagedFeedbackUnread, listWorkflowFeedback, markManagedFeedbackRead } from '../api/feedback.js'
import { auth } from './auth.js'
import { feedbackProductForCategory } from '../utils/feedbackCategories.js'
import { canManageAnyFeedback } from '../utils/authPermissions.js'

const PAGE_SIZE = 100
const MAX_PAGES = 100
const FRESH_TTL = 15000

export const feedbackUnreadState = reactive({
  count: 0,
  ids: [],
  products: new Set(),
  loading: false,
  loaded: false
})

const canReadManagedFeedback = computed(() => Boolean(
  auth.accessToken &&
  auth.userInfo &&
  auth.adminAccessLoaded &&
  !auth.adminAccessLoading &&
  auth.adminAccess &&
  (auth.adminAccess.superAdmin || canManageAnyFeedback(auth.adminAccess))
))

const feedbackUnreadContext = computed(() => {
  const access = auth.adminAccess
  return [
    canReadManagedFeedback.value,
    currentUserId(),
    Boolean(access && access.superAdmin),
    access && Array.isArray(access.operatorAreas) ? access.operatorAreas.join(',') : ''
  ].join('|')
})

let requestId = 0
let requestPromise = null
let stopPermissionWatch = null
let subscriberCount = 0
let managedFeedbackSnapshot = []
let loadedAt = 0
let activeContext = ''

function currentUserId() {
  const user = auth.userInfo
  return user && (user.id || user.userId || user.user_id)
    ? String(user.id || user.userId || user.user_id)
    : ''
}

function clearFeedbackUnread() {
  managedFeedbackSnapshot = []
  feedbackUnreadState.count = 0
  feedbackUnreadState.ids = []
  feedbackUnreadState.products = new Set()
  feedbackUnreadState.loading = false
  feedbackUnreadState.loaded = true
}

async function legacyUnreadReports(current) {
  const reports = []
  let scanned = 0
  let page = 1
  let pageSize = PAGE_SIZE
  let total = null

  while (page <= MAX_PAGES) {
    const data = await listWorkflowFeedback({
      queue: 'ALL',
      page,
      pageSize,
      sortBy: 'updatedAt',
      sortOrder: 'desc'
    })
    if (!current()) return []
    const items = Array.isArray(data.items) ? data.items : []
    reports.push(...items.filter(report => report.teamUnread))
    scanned += items.length
    total = Number.isFinite(Number(data.total)) ? Number(data.total) : null
    const returnedPageSize = Number(data.pageSize) > 0 ? Number(data.pageSize) : pageSize
    if (!items.length || (total != null && scanned >= total) || (total == null && items.length < returnedPageSize)) break
    page += 1
    pageSize = returnedPageSize
  }
  return reports
}

async function fetchFeedbackUnread() {
  const currentRequestId = ++requestId
  const requestContext = feedbackUnreadContext.value
  if (!canReadManagedFeedback.value) {
    clearFeedbackUnread()
    return
  }

  feedbackUnreadState.loading = true
  try {
    const current = () => currentRequestId === requestId && requestContext === feedbackUnreadContext.value && canReadManagedFeedback.value
    let reports = await getManagedFeedbackUnread(currentUserId())
    if (!current()) return
    if (reports === null) reports = await legacyUnreadReports(current)
    if (!current()) return
    managedFeedbackSnapshot = reports
    feedbackUnreadState.ids = reports.map(report => String(report.id))
    feedbackUnreadState.products = new Set(reports.map(report =>
      report.product || (report.workArea && feedbackProductForCategory(report.workArea))
    ).filter(Boolean))
    feedbackUnreadState.count = feedbackUnreadState.ids.length
    feedbackUnreadState.loaded = true
    loadedAt = Date.now()
  } catch (error) {
    if (currentRequestId === requestId && [401, 403].includes(error?.status)) clearFeedbackUnread()
  } finally {
    if (currentRequestId === requestId) feedbackUnreadState.loading = false
  }
}

export function refreshFeedbackUnread({ force = false } = {}) {
  if (!canReadManagedFeedback.value) {
    clearFeedbackUnread()
    return Promise.resolve()
  }
  if (requestPromise) return requestPromise
  if (!force && feedbackUnreadState.loaded && Date.now() - loadedAt < FRESH_TTL) {
    return Promise.resolve()
  }
  const promise = fetchFeedbackUnread()
  const trackedPromise = promise.finally(function () {
    if (requestPromise === trackedPromise) requestPromise = null
  })
  requestPromise = trackedPromise
  return trackedPromise
}

export async function markAllManagedFeedbackRead() {
  const context = feedbackUnreadContext.value
  if (!canReadManagedFeedback.value) return 0
  if (!feedbackUnreadState.loaded || feedbackUnreadState.loading) await refreshFeedbackUnread()
  if (context !== feedbackUnreadContext.value || !canReadManagedFeedback.value || !managedFeedbackSnapshot.length) return 0

  const unreadIds = new Set(feedbackUnreadState.ids)
  const targets = managedFeedbackSnapshot.filter(report => {
    const reportId = report && (report.id ?? report.reportId ?? report.report_id)
    return reportId != null && report.lastReporterMessageId && unreadIds.has(String(reportId))
  })
  await Promise.all(targets.map(report => markManagedFeedbackRead(report.id, report.lastReporterMessageId)))
  await refreshFeedbackUnread({ force: true })
  return targets.length
}

export function refreshSubscribedFeedbackUnread() {
  if (subscriberCount > 0) return refreshFeedbackUnread()
}

function startFeedbackUnread() {
  if (stopPermissionWatch) return
  stopPermissionWatch = watch(feedbackUnreadContext, function (context) {
    if (context === activeContext) {
      if (canReadManagedFeedback.value) void refreshFeedbackUnread()
      return
    }

    // A new identity/scope must not deduplicate onto the previous user's request.
    activeContext = context
    requestId += 1
    requestPromise = null
    loadedAt = 0
    clearFeedbackUnread()
    if (canReadManagedFeedback.value) {
      feedbackUnreadState.loaded = false
      void refreshFeedbackUnread({ force: true })
    }
  }, { immediate: true })
}

function stopFeedbackUnread() {
  // 路由切换只释放 watch；共享 in-flight Promise 保持到自然完成，
  // 以便新的订阅者能继续复用同一请求。
  if (stopPermissionWatch) {
    stopPermissionWatch()
    stopPermissionWatch = null
  }
}

export function subscribeFeedbackUnread() {
  subscriberCount += 1
  if (subscriberCount === 1) startFeedbackUnread()
  else refreshFeedbackUnread()

  let active = true
  return function unsubscribeFeedbackUnread() {
    if (!active) return
    active = false
    subscriberCount = Math.max(0, subscriberCount - 1)
    if (subscriberCount === 0) stopFeedbackUnread()
  }
}

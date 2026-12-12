import { invalidateReads } from '../api/readCache.js'
import { reactive, watch } from 'vue'
import { auth } from './auth.js'
import { openNotificationEventStream } from '../api/notificationEvents.js'
import {
  notificationUnreadState,
  refreshNotificationUnreadDetails,
  refreshSubscribedNotificationUnread,
  setNotificationRealtimeManaged,
  subscribeNotificationUnread
} from './notificationUnread.js'
import { claimFeedbackNotification } from '../utils/notificationClaims.js'
import { canPlayNotificationSound, playNotificationSound, subscribeNotificationSound } from '../utils/notificationSound.js'

export const NOTIFICATION_RECEIVED_EVENT = 'yuanHub:notification-received'
export const notificationRealtimeState = reactive({ toasts: [], connected: false })
const detailRefreshers = new Set()
const dismissTimers = new Map()
let navigationSync = null

export function refreshSubscribedNotifications() {
  return navigationSync ? navigationSync() : refreshSubscribedNotificationUnread()
}

function identity() {
  const user = auth.userInfo
  return auth.accessToken ? String(user?.id || user?.userId || user?.user_id || '') : ''
}

export function subscribeFeedbackNotificationRefresh(handler) {
  detailRefreshers.add(handler)
  return () => detailRefreshers.delete(handler)
}

export function dismissFeedbackNotification(id) {
  clearTimeout(dismissTimers.get(id))
  dismissTimers.delete(id)
  notificationRealtimeState.toasts = notificationRealtimeState.toasts.filter(item => item.id !== id)
}

export function pauseFeedbackNotification(id) {
  clearTimeout(dismissTimers.get(id))
  dismissTimers.delete(id)
}

export function resumeFeedbackNotification(id) {
  pauseFeedbackNotification(id)
  dismissTimers.set(id, setTimeout(() => dismissFeedbackNotification(id), 5000))
}

function clearToasts() {
  for (const timer of dismissTimers.values()) clearTimeout(timer)
  dismissTimers.clear()
  notificationRealtimeState.toasts = []
}

// 合并时通知 ID 不变。跨标签认领同一条动态，浮条仍按卡片 ID 原位替换。
function revision(item) {
  return item.eventCount > 1 ? `${item.id}:${item.eventCount}` : item.id
}

// 一次刷新可能同时拿到回复和随后合并的状态变更。
function newMessage(item, previousCount) {
  if (item.readAt || item.refType !== 'FEEDBACK' || !item.refId || item.canViewTicket === false) return null
  if (['FEEDBACK_REPLY', 'FEEDBACK_MESSAGE_FROM_REPORTER'].includes(item.kind)) return item
  const index = item.events?.findIndex(event => event.kind === 'FEEDBACK_REPLY') ?? -1
  if (index < 0 || item.eventCount - index <= previousCount) return null
  return {
    ...item,
    eventCount: item.eventCount - index,
    kind: 'FEEDBACK_REPLY',
    title: '你的反馈有新回复',
    body: item.events[index].summary
  }
}

export function startNotificationRealtime() {
  setNotificationRealtimeManaged(true)
  const unsubscribeUnread = subscribeNotificationUnread({ details: true })
  const unsubscribeSound = subscribeNotificationSound()
  let session = null

  const stopWatch = watch(identity, userId => {
    session?.close()
    navigationSync = null
    clearToasts()
    notificationRealtimeState.connected = false
    if (!userId) { session = null; return }
    const current = { closed: false, stream: null, openCount: 0, seen: new Map(), unreadIds: new Set(), pending: new Map(), baseline: false, running: false, dirty: false }
    session = current
    const active = () => !current.closed && identity() === userId

    async function present({ refreshDetails = true } = {}) {
      if (document.visibilityState === 'hidden') return
      for (const [id, notification] of current.pending) {
        current.pending.delete(id)
        if (!active()) return
        if (!notificationUnreadState.unreadNotifications.some(item => item.id === id)) continue
        let refreshed = false
        for (const handler of refreshDetails ? detailRefreshers : []) {
          try { if (await handler(notification)) { refreshed = true; break } } catch (_) { /* Show the card if detail refresh fails. */ }
          if (!active()) return
        }
        if (refreshed) { current.dirty = true; continue }
        if (!active()) return
        const claim = await claimFeedbackNotification(userId, revision(notification), canPlayNotificationSound(), active)
        if (!active() || !claim.claimed || document.visibilityState === 'hidden') continue
        dismissFeedbackNotification(id)
        notificationRealtimeState.toasts.push(notification)
        while (notificationRealtimeState.toasts.length > 3) dismissFeedbackNotification(notificationRealtimeState.toasts[0].id)
        resumeFeedbackNotification(id)
        if (claim.sound) playNotificationSound()
      }
    }

    async function sync({ force = true } = {}) {
      if (!active()) return
      if (current.running) { if (force) current.dirty = true; return }
      current.running = true
      try {
        do {
          current.dirty = false
          const items = await refreshNotificationUnreadDetails({ force })
          if (!active() || !notificationUnreadState.detailsLoaded || notificationUnreadState.detailsError) return
          const added = items.filter(item => item.id && (item.eventCount || 1) > (current.seen.get(item.id) || 0))
          const unreadIds = new Set(items.map(item => item.id))
          const changed = added.length || unreadIds.size !== current.unreadIds.size || [...current.unreadIds].some(id => !unreadIds.has(id))
          current.unreadIds = unreadIds
          if (current.baseline && added.length) {
            for (const item of added) {
              const message = newMessage(item, current.seen.get(item.id) || 0)
              if (message) current.pending.set(item.id, message)
            }
          }
          for (const item of added) current.seen.set(item.id, item.eventCount || 1)
          if (current.baseline && changed) window.dispatchEvent(new CustomEvent(NOTIFICATION_RECEIVED_EVENT))
          current.baseline = true
          if (!current.stream) {
            current.stream = openNotificationEventStream({
              onOpen: () => {
                if (!active()) return
                const reconnected = current.openCount > 0
                current.openCount += 1
                notificationRealtimeState.connected = true
                if (reconnected) {
                  invalidateReads(userId)
                  void sync()
                }
              },
              onError: () => { if (active()) notificationRealtimeState.connected = false },
              onEvent: message => {
                if (!active() || message.event !== 'notification_created') return
                // The notification stream sends only an id, without a game account or domain.
                invalidateReads(userId)
                void sync()
              }
            })
          }
          await present()
          force = true
        } while (active() && current.dirty)
      } finally {
        current.running = false
      }
    }

    navigationSync = () => sync({ force: false })
    const visible = () => { if (document.visibilityState !== 'hidden') void present({ refreshDetails: false }) }
    document.addEventListener('visibilitychange', visible)
    current.close = () => {
      current.closed = true
      current.stream?.close()
      current.pending.clear()
      current.seen.clear()
      current.unreadIds.clear()
      document.removeEventListener('visibilitychange', visible)
    }
    void sync()
  }, { immediate: true, flush: 'sync' })

  return () => {
    stopWatch()
    session?.close()
    navigationSync = null
    unsubscribeSound()
    unsubscribeUnread()
    setNotificationRealtimeManaged(false)
    notificationRealtimeState.connected = false
    clearToasts()
  }
}

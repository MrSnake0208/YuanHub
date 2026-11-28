import { onBeforeUnmount, onMounted, watch } from 'vue'
import { calendarOrigin } from '../api/calendarOrigin.js'
import { hasLiveAccountEvents, subscribeAccountEvents } from '../store/accountEvents.js'
import { invalidateReads } from '../api/readCache.js'
import { auth } from '../store/auth.js'

export function calendarResumeDue(accountId, lastRead, crossedDay) {
  return crossedDay || Date.now() - lastRead >= (hasLiveAccountEvents(accountId) ? 60_000 : 1_000)
}

const resumed = new WeakMap()
// A foreground event reaches several readers of the same range in this tab.
function revalidate(event, domain, owner, account) {
  if (!owner) return
  if (event) {
    const keys = resumed.get(event) || new Set()
    const key = JSON.stringify([domain, owner, account])
    if (keys.has(key)) return
    keys.add(key)
    resumed.set(event, keys)
  }
  invalidateReads(owner, account, [domain])
}
export function revalidatePublicCalendar(event) {
  revalidate(event, 'calendar', auth.userInfo?.id, null)
}
export function revalidatePrivateCalendar(event, owner, account) {
  if (account) revalidate(event, 'private-calendar', owner, account)
}

export function useCalendarRefresh(eventName, localEvent, userId, accountId, context, retire, load, source) {
  let timer, unsubscribe, pendingKey
  function flushChanged() {
    if (pendingKey === undefined || document.visibilityState === 'hidden') return false
    const current = pendingKey === context()
    pendingKey = undefined
    clearTimeout(timer)
    if (current) void load()
    return current
  }
  function queue() {
    retire()
    clearTimeout(timer)
    pendingKey = context()
    if (document.visibilityState !== 'hidden') timer = setTimeout(flushChanged, 40)
  }
  function local(event) {
    if (source && event.detail?.source === source) return
    if (userId() && accountId() && event.detail?.userId === userId() && event.detail?.accountId === accountId()) queue()
  }
  watch(context, () => { clearTimeout(timer); pendingKey = undefined }, { flush: 'sync' })
  onMounted(() => {
    if (localEvent) window.addEventListener(localEvent, local)
    unsubscribe = subscribeAccountEvents(({ event, data }) => {
      if (!userId() || userId() !== String(auth.userInfo?.id ?? '') || !accountId() || data?.account_id !== accountId() || data.preview) return
      if ((event === eventName && data.origin !== calendarOrigin) || (event === 'account_stream_open' && data.reconnected)) queue()
    })
  })
  onBeforeUnmount(() => {
    clearTimeout(timer)
    unsubscribe?.()
    if (localEvent) window.removeEventListener(localEvent, local)
  })
  return flushChanged
}

import { computed, onMounted, onScopeDispose, shallowRef, watch } from 'vue'
import { getContributionWindow } from '@/api/operatorContribution.js'
import { auth } from './auth.js'
import { beta } from './beta.js'

const DAY = 86400000
const ZONE_OFFSET = 8 * 3600000
const dateFormat = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', month: 'long', day: 'numeric' })
const dateTimeFormat = new Intl.DateTimeFormat('zh-CN', { timeZone: 'Asia/Shanghai', month: 'long', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })

export const contributionDate = value => dateFormat.format(new Date(value))
export const contributionDateTime = value => dateTimeFormat.format(new Date(value))
export const contributionView = route => route.path.replace(/\/+$/, '') === '/operator' && Boolean(route.query.contribute)
export const contributionIdentity = computed(() => auth.accessToken && beta.canUseBetaFeatures ? String(auth.userInfo?.id || '') : '')

const clock = shallowRef(Date.now())
const windowRead = shallowRef(null)
let pending

watch(contributionIdentity, () => {
  pending = null
  windowRead.value = null
}, { flush: 'sync' })

export function setContributionWindow(payload, owner) {
  if (!owner || owner !== contributionIdentity.value) return
  windowRead.value = {
    owner,
    start: Date.parse(payload.starts_at),
    end: Date.parse(payload.ends_at),
    offset: Date.parse(payload.server_now) - Date.now()
  }
  clock.value = Date.now()
}

export const contributionWindow = computed(() => {
  const data = windowRead.value
  if (!data || data.owner !== contributionIdentity.value || !Number.isFinite(data.start) || !Number.isFinite(data.end)) return { phase: 'unconfigured' }
  const current = clock.value + data.offset
  const phase = current < data.start ? 'upcoming' : current >= data.end ? 'ended' : 'open'
  const day = ms => Math.floor((ms + ZONE_OFFSET) / DAY)
  const daysLeft = day(data.end - 1) - day(current) + 1
  return {
    phase,
    tag: daysLeft <= 1 ? '今天截止' : `剩 ${daysLeft} 天`,
    daysLeft,
    startsAt: data.start,
    endsAt: data.end
  }
})

export const contributionEndDate = computed(() => {
  const { endsAt } = contributionWindow.value
  return endsAt == null ? '' : contributionDate(endsAt)
})

export async function refreshContributionWindow() {
  clock.value = Date.now()
  const owner = contributionIdentity.value
  if (!owner) return
  if (pending?.owner === owner) return pending.promise
  const state = { owner }
  state.promise = getContributionWindow().then(payload => {
    if (pending === state) setContributionWindow(payload, owner)
  }).catch(() => {}).finally(() => {
    if (pending === state) pending = null
  })
  pending = state
  return state.promise
}

export function useContributionWindow(route) {
  const refresh = () => void refreshContributionWindow()
  watch([contributionIdentity, () => route.fullPath], refresh, { immediate: true })
  onMounted(() => window.addEventListener('focus', refresh))
  onScopeDispose(() => window.removeEventListener('focus', refresh))
}

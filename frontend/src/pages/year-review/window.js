import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { addCalendarDays, BUSINESS_TIMEZONE, dateInZone } from '@/utils/businessDay.js'
import { canPreviewFeature } from '@/utils/featureAccess.js'

export function reviewWindow(today = dateInZone(BUSINESS_TIMEZONE)) {
  const day = today.slice(5)
  return day >= '12-24' && day <= '12-31' ? Number(today.slice(0, 4)) : null
}

export function canAccessYearReview(session, requestedYear, today) {
  if (!session.accessToken || !session.userInfo?.id) return false
  const year = reviewWindow(today)
  if (isFeatureEnabled(FEATURE_KEYS.YEAR_REVIEW) && year !== null &&
      (requestedYear === undefined || requestedYear === String(year))) return true
  return canPreviewFeature(FEATURE_KEYS.YEAR_REVIEW, session)
}

export function useReviewWindow(session) {
  const today = ref(dateInZone(BUSINESS_TIMEZONE))
  let timer
  function refresh() {
    clearTimeout(timer)
    today.value = dateInZone(BUSINESS_TIMEZONE)
    const midnight = Date.parse(addCalendarDays(today.value, 1) + 'T00:00:00+08:00')
    timer = setTimeout(refresh, Math.max(1000, midnight - Date.now()))
  }
  onMounted(() => {
    refresh()
    window.addEventListener('pageshow', refresh)
  })
  onBeforeUnmount(() => {
    clearTimeout(timer)
    window.removeEventListener('pageshow', refresh)
  })
  return computed(() => canAccessYearReview(session, undefined, today.value) ? Number(today.value.slice(0, 4)) : null)
}

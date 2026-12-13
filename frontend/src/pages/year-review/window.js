import { onBeforeUnmount, onMounted, ref } from 'vue'
import { addCalendarDays, BUSINESS_TIMEZONE, dateInZone } from '@/utils/businessDay.js'

const opens = '12-15'
const closes = '01-31'

export function reviewWindow(today = dateInZone(BUSINESS_TIMEZONE)) {
  const year = Number(today.slice(0, 4))
  const day = today.slice(5)
  if (day >= opens) return year
  if (day <= closes) return year - 1
  return null
}

export function useReviewWindow({ preview = false } = {}) {
  const entryYear = today => reviewWindow(today) ?? (preview ? Number(today.slice(0, 4)) : null)
  const year = ref(entryYear(dateInZone(BUSINESS_TIMEZONE)))
  let timer
  function refresh() {
    clearTimeout(timer)
    const today = dateInZone(BUSINESS_TIMEZONE)
    year.value = entryYear(today)
    const midnight = Date.parse(addCalendarDays(today, 1) + 'T00:00:00+08:00')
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
  return year
}

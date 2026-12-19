import { BUSINESS_TIMEZONE } from '../../utils/businessDay.js'

const dateWeekday = new Intl.DateTimeFormat('zh-CN', { timeZone: 'UTC', weekday: 'short' })
const clock = new Intl.DateTimeFormat('zh-CN', { timeZone: BUSINESS_TIMEZONE, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })

export const formatCnDate = date => date ? `${Number(date.slice(5, 7))}月${Number(date.slice(8, 10))}日` : ''
export const shortDate = date => date ? `${Number(date.slice(5, 7))}/${Number(date.slice(8, 10))}` : ''
export const formatClock = value => clock.format(new Date(value))

export function dayInfo(date) {
  return { date, label: formatCnDate(date), short: shortDate(date), dow: dateWeekday.format(new Date(date + 'T00:00:00Z')) }
}

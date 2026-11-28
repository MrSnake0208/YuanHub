import { CALENDAR_PRIVATE_ITEMS_UPDATED } from '../data/calendarPrivateItems.js'
import { announceCalendarWrite, calendarWriteHeaders } from './calendarOrigin.js'
import { addCalendarDays } from '../data/activityCalendar.js'
import { request } from './request.js'
import { auth } from '../store/auth.js'

const PATH = '/v1/activity-calendar/private-items'
const options = userId => ({ auth: true, expectedUserId: userId ?? auth.userInfo?.id ?? '' })
const query = values => '?' + new URLSearchParams(Object.entries(values).filter(([, value]) => value != null && value !== '')).toString()
export const listCalendarPrivateItems = (filters, userId, onRevalidated, fresh = false) => request(PATH + query(filters), { ...options(userId), onRevalidated, fresh })
export const listTodayPrivateItems = (accountId, day, userId, onRevalidated, fresh) =>
  listCalendarPrivateItems({ account_id: accountId, from: day, to: addCalendarDays(day, 7) }, userId, onRevalidated, fresh)
export const getCalendarPrivateItem = (id, accountId, userId) => request(PATH + '/' + encodeURIComponent(id) + query({ account_id: accountId }), { ...options(userId), fresh: true })
export const createCalendarPrivateItem = (body, userId, source) =>
  announceCalendarWrite(request(PATH, { ...options(userId), headers: calendarWriteHeaders, method: 'POST', body }), CALENDAR_PRIVATE_ITEMS_UPDATED, options(userId).expectedUserId, body.account_id, source, body.expected_version)
export const updateCalendarPrivateItem = (id, body, userId, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id), { ...options(userId), headers: calendarWriteHeaders, method: 'PUT', body }), CALENDAR_PRIVATE_ITEMS_UPDATED, options(userId).expectedUserId, body.account_id, source, body.expected_version)
export const deleteCalendarPrivateItem = (id, accountId, version, userId, occurrenceDate, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id) + query({ account_id: accountId, expected_version: version, occurrence_date: occurrenceDate }), { ...options(userId), headers: calendarWriteHeaders, method: 'DELETE' }), CALENDAR_PRIVATE_ITEMS_UPDATED, options(userId).expectedUserId, accountId, source)

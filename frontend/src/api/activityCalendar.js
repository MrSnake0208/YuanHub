import { addCalendarDays } from '../data/activityCalendar.js'
import { request } from './request.js'
import { auth } from '../store/auth.js'

const PUBLIC_PATH = '/v1/activity-calendar'
const ADMIN_PATH = '/v1/admin/activity-calendar'

function query(filters = {}) {
  const params = new URLSearchParams()
  for (const key of ['game', 'from', 'to', 'category', 'enabled', 'search']) {
    const value = filters[key]
    if (value != null && value !== '') params.set(key, String(value))
  }
  return params.size ? '?' + params.toString() : ''
}

export function listActivityCalendar(filters, onRevalidated) { return request(PUBLIC_PATH + query(filters), { ...adminOptions(), onRevalidated }) }
export function listTodayActivities(game, day, onRevalidated) {
  return listActivityCalendar({ game, from: addCalendarDays(day, -1), to: addCalendarDays(day, 7) }, onRevalidated)
}
const adminOptions = () => ({ auth: true, expectedUserId: auth.userInfo?.id || '' })
export function listAdminActivityCalendar(filters) { return request(ADMIN_PATH + query(filters), adminOptions()) }
export function createActivityCalendar(body) { return request(ADMIN_PATH, { ...adminOptions(), method: 'POST', body }) }
export function previewActivityCalendarImport(json) { return request(ADMIN_PATH + '/import/preview', { ...adminOptions(), method: 'POST', body: { json } }) }
export function commitActivityCalendarImport(json, previewToken) { return request(ADMIN_PATH + '/import/commit', { ...adminOptions(), method: 'POST', body: { json, preview_token: previewToken } }) }
export function updateActivityCalendar(id, body) { return request(ADMIN_PATH + '/' + encodeURIComponent(id), { ...adminOptions(), method: 'PUT', body }) }

const suggestionQuery = filters => {
  const params = new URLSearchParams()
  for (const key of ['game', 'status', 'page', 'page_size']) {
    const value = filters?.[key]
    if (value != null && value !== '') params.set(key, String(value))
  }
  return params.size ? '?' + params.toString() : ''
}
export function submitActivityCalendarSuggestion(body) { return request(PUBLIC_PATH + '/suggestions', { ...adminOptions(), method: 'POST', body }) }
export function listMyActivityCalendarSuggestions(filters) { return request(PUBLIC_PATH + '/suggestions/mine' + suggestionQuery(filters), adminOptions()) }
export function getActivityCalendarSuggestion(id) { return request(PUBLIC_PATH + '/suggestions/' + encodeURIComponent(id), adminOptions()) }
export function listAdminActivityCalendarSuggestions(filters) { return request(ADMIN_PATH + '/suggestions' + suggestionQuery(filters), adminOptions()) }
export function acceptActivityCalendarSuggestion(id, body) { return request(ADMIN_PATH + '/suggestions/' + encodeURIComponent(id) + '/accept', { ...adminOptions(), method: 'POST', body }) }
export function rejectActivityCalendarSuggestion(id, body) { return request(ADMIN_PATH + '/suggestions/' + encodeURIComponent(id) + '/reject', { ...adminOptions(), method: 'POST', body }) }

export const exportActivityCalendar = () => request(ADMIN_PATH + '/export', adminOptions())
export const previewCalendarClassification = json => request(ADMIN_PATH + '/classification-import/preview', { ...adminOptions(), method: 'POST', body: { json } })
export const commitCalendarClassification = (json, previewToken) => request(ADMIN_PATH + '/classification-import/commit', { ...adminOptions(), method: 'POST', body: { json, preview_token: previewToken } })

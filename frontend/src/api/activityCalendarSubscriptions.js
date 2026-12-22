import { announceCalendarWrite, calendarWriteHeaders } from './calendarOrigin.js'
import { request } from './request.js'
import { auth } from '../store/auth.js'
const PATH = '/v1/activity-calendar/subscriptions'
const options = userId => ({ auth: true, expectedUserId: userId ?? auth.userInfo?.id ?? '' })
const query = values => '?' + new URLSearchParams(Object.entries(values).filter(([, value]) => value != null && value !== '')).toString()
export const listCalendarSubscriptions = (filters, userId, onRevalidated) => request(PATH + query(filters), { ...options(userId), ...(onRevalidated ? { onRevalidated } : { fresh: true }) })
export const calendarSubscriptionSummary = (accountId, userId) => request(PATH + '/summary' + query({ account_id: accountId }), { ...options(userId), fresh: true })
export const getCalendarSubscription = (id, accountId, userId) => request(PATH + '/' + encodeURIComponent(id) + query({ account_id: accountId }), { ...options(userId), fresh: true })
export const setCalendarSubscription = (id, body, userId, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id), { ...options(userId), headers: calendarWriteHeaders, method: 'PUT', body }), 'calendar-subscriptions-updated', options(userId).expectedUserId, body.account_id, source, body.expected_version)
export const saveCalendarProgress = (id, body, userId, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id) + '/progress', { ...options(userId), headers: calendarWriteHeaders, method: 'PUT', body }), 'calendar-subscriptions-updated', options(userId).expectedUserId, body.account_id, source, body.expected_version)
export const setCalendarCompletion = (id, body, userId, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id) + '/completion', { ...options(userId), headers: calendarWriteHeaders, method: 'PUT', body }), 'calendar-subscriptions-updated', options(userId).expectedUserId, body.account_id, source, body.expected_version)
export const setCalendarRewardProgress = (id, body, userId, source) =>
  announceCalendarWrite(request(PATH + '/' + encodeURIComponent(id) + '/rewards', { ...options(userId), headers: calendarWriteHeaders, method: 'PUT', body }), 'calendar-subscriptions-updated', options(userId).expectedUserId, body.account_id, source, body.expected_version)

import { request } from './request.js'

const path = id => '/v1/activity-calendar/rewards/' + encodeURIComponent(id)
const options = (expectedUserId, method = 'GET', body) => ({ auth: true, expectedUserId, method, body, fresh: true })

export const getCalendarRewards = (id, user) => request(path(id), options(user))
export const getCalendarRewardEditor = (id, user) => request(path(id) + '/edit', options(user))
export const getCalendarRewardCopyText = (id, source, user) =>
  request(path(id) + '/copy-sources/' + encodeURIComponent(source), options(user))
export const previewCalendarRewards = (id, body, user) => request(path(id) + '/preview', options(user, 'POST', body))
export const saveCalendarRewards = (id, body, user) => request(path(id), options(user, 'PUT', body))

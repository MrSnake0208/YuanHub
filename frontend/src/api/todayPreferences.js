import { request } from './request.js'

const path = mode => '/v1/today/preferences/' + encodeURIComponent(mode)
const options = userId => ({ auth: true, expectedUserId: userId })
export const getTodayPreferences = (mode, userId, fresh = false) => request(path(mode), { ...options(userId), fresh })
export const saveTodayPreferences = (mode, body, userId) => request(path(mode), { ...options(userId), method: 'PUT', body })

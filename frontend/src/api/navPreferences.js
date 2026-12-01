import { request } from './request.js'

const path = mode => '/v1/nav/preferences/' + encodeURIComponent(mode)
const options = userId => ({ auth: true, expectedUserId: userId, cache: 'no-store' })

export const getNavPreferences = (mode, userId) => request(path(mode), options(userId))
export const saveNavPreferences = (mode, body, userId) => request(path(mode), { ...options(userId), method: 'PUT', body })

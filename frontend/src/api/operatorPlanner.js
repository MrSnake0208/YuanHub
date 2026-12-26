import { request } from './request.js'
import { peekCachedRead } from './readCache.js'

function path(accountId, suffix) {
  return '/v1/operator/' + suffix + '?' + new URLSearchParams({ account_id: accountId })
}
export const peekTrainingWorkspace = (accountId, userId) => peekCachedRead(path(accountId, 'training-workspace'), userId, { allowStale: true })
export const getTrainingWorkspace = (accountId, { fresh, onRevalidated, joinPending } = {}) => request(path(accountId, 'training-workspace'), { auth: true, fresh, onRevalidated, joinPending })
export const putTrainingWorkspace = (accountId, body) => request(path(accountId, 'training-workspace'), { auth: true, method: 'PUT', body })
export const getStaminaSchedule = (accountId, planId, { fresh } = {}) => request(path(accountId, 'training-plans/' + encodeURIComponent(planId) + '/stamina-schedule'), { auth: true, fresh })
export const putStaminaSchedule = (accountId, planId, body) => request(path(accountId, 'training-plans/' + encodeURIComponent(planId) + '/stamina-schedule'), { auth: true, method: 'PUT', body })
export const importLocalTrainingWorkspace = (accountId, body) => request(path(accountId, 'training-workspace/import-local'), { auth: true, method: 'POST', body })
export const removeTrainingMember = (accountId, planId, operatorId, body) => request(path(accountId, 'training-plans/' + encodeURIComponent(planId) + '/members/' + encodeURIComponent(operatorId) + '/remove'), { auth: true, method: 'POST', body })
export const transitionTrainingPlan = (accountId, planId, body, expectedUserId) => request(path(accountId, 'training-plans/' + encodeURIComponent(planId) + '/lifecycle'), { auth: true, expectedUserId, method: 'POST', body })

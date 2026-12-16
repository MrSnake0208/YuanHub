import { request } from './request.js'

function path(accountId, suffix = '') {
  return '/v1/operator/training-run' + suffix + '?' + new URLSearchParams({ account_id: accountId })
}

export const listTrainingReviews = expectedUserId => request('/v1/operator/training-run/review-accounts', {
  auth: true, expectedUserId, cache: 'no-store'
})
export const getTrainingRun = accountId => request(path(accountId), { auth: true, cache: 'no-store' })
export const putTrainingRun = (accountId, body) => request(path(accountId), { auth: true, method: 'PUT', body })
export const cancelTrainingRun = accountId => request(path(accountId), { auth: true, method: 'DELETE' })
export const resolveTrainingBatch = (accountId, executionId, actualRuns) => request(
  path(accountId, '/batches/' + encodeURIComponent(executionId) + '/resolve'),
  { auth: true, method: 'POST', body: { actual_runs: actualRuns } }
)

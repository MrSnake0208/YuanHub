import test from 'node:test'
import assert from 'node:assert/strict'
import { requiresBetaApi, safeBetaRedirect, betaEntryTarget, betaStatusCopy, betaAccessError } from '../src/utils/betaAccess.js'

const base = { accessMode: 'BETA', publicState: 'OPEN_REGISTRATION', reservedRemaining: 25, admissionsPaused: false }
test('beta gate protects cloud roots and token writes, never public escape routes', () => {
  for (const path of ['/v1/bonds/catalog?game=如鸢', '/v1/bonds/archive', '/v1/bonds/export', '/v1/bonds/records/id', '/v1/bonds/batch', '/v1/bonds/import/preview', '/v1/bonds/import/confirm']) {
    assert.equal(requiresBetaApi('GET', path), true, path)
    assert.equal(requiresBetaApi('POST', path), true, path)
  }
  assert.equal(requiresBetaApi('GET', '/v1/bonds-lookalike'), false)
  for (const path of ['/v1/accounts', '/v1/accounts/a/events', '/v1/recruitment/archive', '/v1/recruitment/import/preview', '/v1/activity-calendar', '/v1/activity-calendar/suggestions/mine', '/v1/activity-calendar/subscriptions/summary', '/v1/activity-calendar/private-items', '/v1/inventory/current', '/v1/operator/training-workspace', '/v1/star-state', '/v1/star-loadout', '/v1/star-loadout-presets', '/hub/ledger/plan']) {
    assert.equal(requiresBetaApi('GET', path), true, path)
  }
  for (const path of ['/v1/inventory/catalog', '/v1/operator/catalog', '/v1/recruitment/catalog?game=代号鸢', '/v1/operator/share/view/token', '/v1/reports', '/v1/notifications', '/v1/beta/me', '/v1/admin/beta', '/user/open-api/tokens', '/user/register']) {
    assert.equal(requiresBetaApi('GET', path), false, path)
  }
  assert.equal(requiresBetaApi('POST', '/v1/star/inventory-sync'), true)
  assert.equal(requiresBetaApi('POST', '/v1/star/inventory-sync/preview'), true)
  assert.equal(requiresBetaApi('GET', '/v1/star/captures/abc'), false)
  assert.equal(requiresBetaApi('POST', '/user/open-api/token'), true)
  assert.equal(requiresBetaApi('PATCH', '/user/open-api/tokens/t/scopes'), true)
  assert.equal(requiresBetaApi('DELETE', '/user/open-api/tokens/t'), false)
  assert.equal(requiresBetaApi('POST', '/v1/operator/catalog'), true)
  assert.equal(requiresBetaApi('GET', '/v1/accounts-lookalike'), false)
  for (const method of ['GET', 'POST', 'PUT', 'DELETE']) assert.equal(requiresBetaApi(method, '/v1/battle-drafts/id'), true)
  assert.equal(requiresBetaApi('OPTIONS', '/v1/battle-drafts'), false)
  assert.equal(requiresBetaApi('GET', '/v1/battle-drafts-lookalike'), false)
  assert.equal(requiresBetaApi('POST', '/v1/recruitment/catalog'), true)
  assert.equal(requiresBetaApi('OPTIONS', '/v1/recruitment/commands'), false)
  assert.equal(requiresBetaApi('GET', '/v1/recruitment-lookalike'), false)
})
test('only the two read forms are public and beta redirects discard share codes', () => {
  const code = '9e20a90e-7205-41bf-abd7-3e860e367bfa'
  for (const view of ['operator', 'star']) {
    const root = '/v1/' + view + '/share/view'
    assert.equal(requiresBetaApi('POST', root), false)
    assert.equal(requiresBetaApi('GET', root + '/' + code), false)
    assert.equal(requiresBetaApi('GET', root), true)
    assert.equal(requiresBetaApi('POST', root + '/' + code), true)
    assert.equal(requiresBetaApi('GET', root + '/' + code + '/extra'), true)
    const share = '/' + view + '/share'
    assert.equal(safeBetaRedirect(share + '#code=' + code), share)
    assert.equal(safeBetaRedirect('/beta?redirect=' + encodeURIComponent(share + '/' + code)), '/')
  }
  assert.equal(safeBetaRedirect('/operator/share/' + code + '?view=star'), '/star/share')
  assert.equal(requiresBetaApi('GET', '/v1/accounts/share/v2'), true)
})

test('redirect only keeps safe internal destinations without authentication loops', () => {
  assert.equal(safeBetaRedirect('/inventory?tab=rewards#today'), '/inventory?tab=rewards#today')
  assert.equal(safeBetaRedirect('/beta?redirect=%2Finventory'), '/beta?redirect=%2Finventory')
  for (const value of ['https://evil.test', '//evil.test', '/\\evil.test', '/%2fevil.test', '/%5cevil.test', '/login', '/register?redirect=/', '/forgot', '/\n/evil.test', null]) {
    assert.equal(safeBetaRedirect(value, '/beta'), '/beta', String(value))
  }
  assert.equal(betaEntryTarget('/beta?redirect=/'), '/')
})
test('state text distinguishes public full, reserved eligibility, paused, CLOSED and failures', () => {
  assert.match(betaStatusCopy({ ...base, publicState: 'PUBLIC_FULL_RESERVED_REMAIN' }, null).title, /公开.*已满/)
  assert.match(betaStatusCopy(base, { shareSnapshotEligible: true }).title, /MaaYuan Share 用户预留/)
  assert.match(betaStatusCopy({ ...base, localTestMode: true }, { shareSnapshotEligible: true }).title, /本地模拟/)
  assert.match(betaStatusCopy({ ...base, accessMode: 'CLOSED' }, { canUseBetaFeatures: true }).title, /维护/)
  assert.match(betaStatusCopy({ ...base, admissionsPaused: true }, { canUseBetaFeatures: true }).title, /已获得/)
  assert.match(betaStatusCopy({ ...base, accessMode: 'OPEN' }, { enrollmentStatus: 'WAITING' }).title, /正式开放/)
  assert.match(betaStatusCopy(base, null, 'offline').title, /无法读取/)
  assert.equal(betaAccessError({ personalError: 'offline' }).status, 503)
})

test('every status copy carries a visual tone the beta page can style', () => {
  const tones = [
    betaStatusCopy(base, null, 'offline'),
    betaStatusCopy(null, null),
    betaStatusCopy({ ...base, accessMode: 'CLOSED' }, null),
    betaStatusCopy({ ...base, publicState: 'NOT_STARTED' }, null),
    betaStatusCopy({ ...base, accessMode: 'OPEN' }, null),
    betaStatusCopy(base, { canUseBetaFeatures: true }),
    betaStatusCopy({ ...base, admissionsPaused: true }, null),
    betaStatusCopy(base, { enrollmentStatus: 'WAITING' }),
    betaStatusCopy(base, { shareSnapshotEligible: true }),
    betaStatusCopy({ ...base, publicState: 'PUBLIC_FULL_RESERVED_REMAIN' }, null),
    betaStatusCopy({ ...base, publicState: 'FULL' }, null),
    betaStatusCopy(base, null)
  ]
  for (const copy of tones) {
    assert.equal(typeof copy.title, 'string')
    assert.ok(copy.title.length > 0)
    assert.equal(typeof copy.description, 'string')
    assert.match(copy.tone, /^(error|loading|closed|pending|open|granted|paused|waiting|reserved|join|full|info)$/)
  }
})

test('actual routes protect only the intended workspaces, never the landing page itself', async () => {
  const { routes } = await import('../src/router/routes.js')
  assert.deepEqual(routes.filter(route => route.meta?.requiresBeta).map(route => route.path).sort(), ['/', '/inventory', '/operator', '/operator/quick', '/star', '/calendar', '/calendar/suggestions', '/calendar/suggestions/new', '/recruitment', '/bonds', '/tools/battle-images', '/tools/battle-panel', '/calendar/rewards/:eventId', '/taishan', '/year-review'].sort())
  for (const name of ['operator-share', 'star-share']) {
    const share = routes.find(route => route.name === name)
    assert.notEqual(share.meta.requiresBeta, true)
    assert.notEqual(share.meta.requiresAuth, true)
  }
  const recruitment = routes.find(route => route.path === '/recruitment')
  assert.equal(recruitment.meta.requiresRecruitmentAccess, undefined)
  assert.equal(recruitment.meta.requiresBeta, true)
  const landing = routes.find(route => route.path === '/beta')
  assert.notEqual(landing.meta.requiresBeta, true)
  assert.notEqual(landing.meta.requiresAuth, true)
  const admin = routes.find(route => route.path === '/admin/beta')
  assert.equal(admin.meta.requiredPermission, 'beta:manage')
  assert.notEqual(admin.meta.requiresBeta, true)
  assert.equal(routes.find(route => route.path === '/').alias, '/today')
})

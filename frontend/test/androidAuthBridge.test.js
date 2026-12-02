import test from 'node:test'
import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import { installAuthStorage } from '../test-support/authStorageFixture.js'
import { installFetch, ok, withDeadline } from '../test-support/fakeApiFetch.js'

// Supply the build flag Vite would set in the installed Android bundle.
const hook = registerHooks({
  load(url, context, nextLoad) {
    const loaded = nextLoad(url, context)
    if (!url.endsWith('/platform/androidWidgetBridge.js')) return loaded
    return { ...loaded, source: "import.meta.env = { MODE: 'android' };\n" + loaded.source }
  }
})

function jwt(typ, iat, jti = 'session-1') {
  return 'header.' + Buffer.from(JSON.stringify({ typ, sub: 'u1', jti, iat })).toString('base64url') + '.signature'
}

const original = { token: jwt('auth', 1), refresh_token: jwt('refresh', 1), user_info: { id: 'u1' } }
const latest = { status: 200, token: jwt('auth', 2), refresh_token: jwt('refresh', 2) }
const storage = installAuthStorage({
  accessToken: original.token, refreshToken: original.refresh_token, userInfo: original.user_info
})
const { auth, init, setTokens } = await import('../src/store/auth.js')
hook.deregister()
let onForeground
const widget = {}
globalThis.Capacitor = {
  getPlatform: () => 'android',
  Plugins: { YuanHubWidget: widget, App: { addListener(_, listener) { onForeground = listener } } }
}
globalThis.location = { origin: 'https://yuanhub.test' }

test.after(() => {
  storage.restore()
  delete globalThis.Capacitor
  delete globalThis.location
})

test('启动和回前台只采用同一会话的更新令牌，写回本地后再同步', async () => {
  let stored = latest
  let sent
  widget.getSession = async () => stored
  widget.setSession = async args => { sent = args }
  const backend = installFetch([{ method: 'GET', path: '/v1/admin/access/me', respond: () => ok({}) }])
  try {
    await init()
    assert.equal(sent.refreshToken, latest.refresh_token)
    assert.equal(JSON.parse(storage.storage.getItem('yh_auth')).accessToken, latest.token)
    stored = { ...latest, token: jwt('auth', 3) }
    onForeground({ isActive: true })
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(auth.accessToken, stored.token)
    stored = { ...latest, refresh_token: jwt('refresh', 4, 'other-login') }
    onForeground({ isActive: true })
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(auth.refreshToken, latest.refresh_token)
    assert.equal(backend.count('/user/refresh', 'POST'), 0)
  } finally {
    backend.restore()
  }
})

test('安卓刷新交给原生单飞，只有明确拒绝才标记失效', async () => {
  setTokens(original)
  const backend = installFetch([])
  let calls = 0
  widget.refreshSession = async args => {
    calls++
    assert.equal(args.refreshToken, original.refresh_token)
    return latest
  }
  try {
    assert.deepEqual(await Promise.all([auth.refresh(), auth.refresh()]), [true, true])
    assert.equal(calls, 1)
    assert.equal(auth.accessToken, latest.token)
    widget.refreshSession = async () => ({ status: 403 })
    assert.equal(await auth.refresh(), false)
    assert.equal(auth.refreshRejected, true)
    widget.refreshSession = async () => ({ status: -1 })
    assert.equal(await auth.refresh(), false)
    assert.equal(auth.refreshRejected, false)
    assert.equal(auth.refreshToken, latest.refresh_token)
    assert.equal(backend.calls.length, 0)
  } finally {
    backend.restore()
  }
})

test('原生返回 204 时先补交完整会话，再用原凭据重试一次', async () => {
  setTokens(original)
  const calls = []
  const expected = {
    accessToken: original.token, refreshToken: original.refresh_token,
    userId: 'u1', accountId: '', apiBase: location.origin
  }
  widget.setSession = async args => { calls.push(['set', args]) }
  widget.refreshSession = async args => {
    calls.push(['refresh', args])
    return calls.length === 1 ? { status: 204 } : latest
  }
  assert.equal(await auth.refresh(), true)
  assert.deepEqual(calls.slice(0, 3), [['refresh', expected], ['set', expected], ['refresh', expected]])
  assert.equal(calls.filter(([method]) => method === 'refresh').length, 2)
  assert.equal(auth.refreshToken, latest.refresh_token)
})

test('令牌冲突只补交一次，临时失败保留登录态且不触发补交', async () => {
  setTokens(original)
  const calls = []
  widget.setSession = async () => { calls.push('set') }
  widget.refreshSession = async () => { calls.push('refresh'); return { status: 409 } }
  assert.equal(await auth.refresh(), false)
  assert.deepEqual(calls, ['refresh', 'set', 'refresh'])
  assert.equal(auth.refreshRejected, false)
  calls.length = 0
  widget.refreshSession = async () => { calls.push('refresh'); return { status: -1 } }
  assert.equal(await auth.refresh(), false)
  assert.deepEqual(calls, ['refresh'])
  assert.equal(auth.refreshRejected, false)
  assert.equal(auth.refreshToken, original.refresh_token)
})

test('原生清理挂起时仍能登出，下次无登录态恢复会再次清理', async () => {
  let clears = 0
  widget.clearSession = () => { clears++; return new Promise(() => {}) }
  await withDeadline(auth.logout('/login', false), 3000)
  assert.equal(auth.isLoggedIn, false)
  assert.equal(storage.storage.getItem('yh_auth'), null)
  assert.equal(location.href, '/login')
  widget.clearSession = async () => { clears++ }
  onForeground({ isActive: true })
  assert.equal(clears, 2)
})

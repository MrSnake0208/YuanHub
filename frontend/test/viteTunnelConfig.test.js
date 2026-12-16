import test from 'node:test'
import assert from 'node:assert/strict'

import { buildDevServerConfig } from '../vite.config.js'

test('development and tunnel preserve explicitly configured local or public API targets', () => {
  for (const target of ['http://10.0.0.2:8080', 'https://api.example.com']) {
    const env = { YUANHUB_DEV_API_TARGET: target, VITE_API_BASE: 'https://preview.example.com' }
    assert.equal(buildDevServerConfig('development', env).proxy['/v1'].target, target)
    assert.equal(buildDevServerConfig('tunnel', env).proxy['/v1'].target, target)
    assert.equal(buildDevServerConfig('tunnel', { ...env, YUANHUB_TUNNEL_API_TARGET: 'https://tunnel-api.example.com' }).proxy['/v1'].target, 'https://tunnel-api.example.com')
  }
})

test('Agent sandbox binds loopback, refuses tunnel and never falls back to another port', () => {
  const config = buildDevServerConfig('development', { YUANHUB_AGENT_TEST: 'true' })
  assert.equal(config.host, '127.0.0.1')
  assert.equal(config.strictPort, true)
  assert.deepEqual(config.allowedHosts, ['127.0.0.1'])
  assert.equal(buildDevServerConfig('development', { YUANHUB_AGENT_TEST: 'true', YUANHUB_FRONTEND_PORT: '54229' }).host, '127.0.0.1')
  assert.throws(() => buildDevServerConfig('tunnel', { YUANHUB_AGENT_TEST: 'true' }), /cannot use tunnel/)
})

test('normal dev mode keeps LAN binding and proxies backend paths to the configured dev API', () => {
  const config = buildDevServerConfig('development', {})

  assert.equal(config.host, true)
  assert.equal(config.port, 5173)
  assert.ok(config.allowedHosts.includes('hubf.maayuan.fun'))

  for (const path of ['/v1', '/user', '/documents/', '/hub', '/open-api', '/avatar', '/ready', '/version']) {
    assert.equal(config.proxy[path].target, 'http://127.0.0.1:8080')
    assert.equal(config.proxy[path].changeOrigin, true)
    assert.equal(typeof config.proxy[path].configure, 'function')
  }
})

test('worktree preview binds all interfaces on its assigned port', () => {
  const config = buildDevServerConfig('development', { YUANHUB_FRONTEND_PORT: '54229' })
  assert.equal(config.host, '0.0.0.0')
  assert.equal(config.port, 54229)
  assert.equal(config.strictPort, true)
})

test('tunnel mode binds loopback, allowlists configured host and proxies backend paths', () => {
  const config = buildDevServerConfig('tunnel', {
    YUANHUB_TUNNEL_HOST: 'preview.example.com',
    YUANHUB_TUNNEL_API_TARGET: 'http://127.0.0.1:18080'
  })

  assert.equal(config.host, '127.0.0.1')
  assert.ok(config.allowedHosts.includes('preview.example.com'))

  for (const path of ['/v1', '/user', '/documents/', '/hub', '/open-api', '/avatar', '/ready', '/version']) {
    assert.equal(config.proxy[path].target, 'http://127.0.0.1:18080')
    assert.equal(config.proxy[path].changeOrigin, true)
  }
})

test('account HTML navigation reaches the SPA while legacy API requests stay proxied in both modes', () => {
  for (const mode of ['development', 'tunnel']) {
    const { bypass } = buildDevServerConfig(mode).proxy['/user']
    const navigation = { method: 'GET', url: '/user/profile?connect=maayuan', headers: { accept: 'text/html,application/xhtml+xml' } }
    assert.equal(bypass(navigation), navigation.url)
    assert.equal(bypass({ ...navigation, headers: { accept: 'application/json' } }), undefined)
    assert.equal(bypass({ ...navigation, method: 'POST' }), undefined)
    assert.equal(bypass({ ...navigation, url: '/user/open-api/tokens' }), undefined)
    assert.equal(bypass({ ...navigation, headers: {} }), undefined)
  }
})

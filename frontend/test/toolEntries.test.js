import { test } from 'node:test'
import assert from 'node:assert/strict'
import { resolveToolEntries } from '../scripts/tool-entries.mjs'
import { scopeChanges } from '../src/utils/openApiToken.js'

test('controlled tool entries must be explicit and only approved intersections produce links', () => {
  const resolve = value => resolveToolEntries({ YUANHUB_INSTANCE_PROFILE: 'controlled', VITE_TOOL_ENTRIES: value })
  for (const value of [undefined, 'none,downloads', 'unknown', 'downloads,downloads', 'downloads,']) {
    assert.throws(() => resolve(value))
  }
  for (const value of ['', 'none', 'downloads']) assert.deepEqual(resolve(value).urls, {})
  assert.deepEqual(Object.keys(resolve('externalNavigation').urls), ['match'])
  assert.deepEqual(resolve('downloads,externalNavigation').urls, resolveToolEntries({}).urls)
  assert.notEqual(resolve('externalNavigation').revision, resolve('none').revision)
  for (const origin of ['http://old.example.com', 'https://user@old.example.com', 'https://old.example.com/', 'https://old.example.com:443']) {
    assert.throws(() => resolveToolEntries({ VITE_LEGACY_SHARE_ORIGIN: origin }))
  }
  assert.notEqual(resolveToolEntries({ VITE_LEGACY_SHARE_ORIGIN: 'https://old.example.com' }).revision, resolveToolEntries({}).revision)
  assert.throws(() => resolveToolEntries({ VITE_SHARE_URL: 'https://example.com/?target=x' }))
  assert.deepEqual(resolveToolEntries({ VITE_TOOL_ENTRIES: 'none', VITE_SHARE_URL: 'invalid' }).urls, {})
})

test('permission changes separate a preset revocation from an explicit grant', () => {
  assert.deepEqual(scopeChanges(['inventory:read', 'recruitment:sync:write'], ['inventory:read', 'operator:read']), {
    grant: ['operator:read'], revoke: ['recruitment:sync:write']
  })
})

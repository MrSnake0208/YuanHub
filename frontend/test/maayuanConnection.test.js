import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { MAAYUAN_REQUIRED_SCOPES, hasEveryScope, mergeScopes, scopeChanges } from '../src/utils/openApiToken.js'

const profile = readFileSync(new URL('../src/pages/user/profile.vue', import.meta.url), 'utf8')
const dialog = readFileSync(new URL('../src/components/ProfileConnectionDialog.vue', import.meta.url), 'utf8')

test('MaaYuan 创建连接保留密探读取并包含星石与成就同步权限', () => {
  assert.deepEqual(MAAYUAN_REQUIRED_SCOPES, ['inventory:write', 'operator:scan:write', 'operator:read', 'star:sync:write', 'achievement:sync:write'])
  assert.equal(MAAYUAN_REQUIRED_SCOPES.some(function (scope) { return scope === 'inventory:read' || /:export$/.test(scope) }), false)
})

test('旧 MaaYuan 连接仅申请缺少的成就权限，保留用户已有的其他授权', () => {
  const old = ['inventory:write', 'operator:scan:write', 'operator:read', 'star:sync:write', 'calendar:read']
  assert.equal(hasEveryScope(old, MAAYUAN_REQUIRED_SCOPES), false)
  const selected = mergeScopes(old, MAAYUAN_REQUIRED_SCOPES)
  assert.deepEqual(scopeChanges(old, selected), { grant: ['achievement:sync:write'], revoke: [] })
  assert.equal(hasEveryScope(selected, MAAYUAN_REQUIRED_SCOPES), true)
})

test('MaaYuan 现有连接以 PATCH scope 原地升级而不创建新连接', () => {
  const start = profile.indexOf('async function upgradeForMaaYuan')
  const end = profile.indexOf('async function removeToken', start)
  const upgrade = profile.slice(start, end)
  assert.ok(start >= 0 && end > start)
  assert.deepEqual(mergeScopes(['inventory:write', 'operator:scan:write'], MAAYUAN_REQUIRED_SCOPES), MAAYUAN_REQUIRED_SCOPES)
  assert.doesNotMatch(upgrade, /generateOpenApiToken/)
})

test('高级权限选择器展示星石采集权限分组', () => {
  assert.match(profile, /key: "star"/)
  assert.match(profile, /permission\.scope\.startsWith\(group\.key \+ ":"\)/)
  assert.match(profile, /:permission-groups="permissionGroups"/)
  assert.match(dialog, /v-for="group in permissionGroups"/)
  assert.match(dialog, /v-for="permission in group.items"/)
})

test('MaaYuan 连接按钮继续复用现有连接逻辑', () => {
  assert.match(profile, /@click="openConnectDialog\(group.kind, \$event.currentTarget\)"/)
})

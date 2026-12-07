import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { MAAYUAN_REQUIRED_SCOPES, mergeScopes } from '../src/utils/openApiToken.js'

const profile = readFileSync(new URL('../src/pages/user/profile.vue', import.meta.url), 'utf8')
const dialog = readFileSync(new URL('../src/components/ProfileConnectionDialog.vue', import.meta.url), 'utf8')

test('MaaYuan 创建连接保留密探读取并包含星石采集权限', () => {
  assert.deepEqual(MAAYUAN_REQUIRED_SCOPES, ['inventory:write', 'operator:scan:write', 'operator:read', 'star:sync:write'])
  assert.equal(MAAYUAN_REQUIRED_SCOPES.some(function (scope) { return scope === 'inventory:read' || /:export$/.test(scope) }), false)
  assert.match(profile, /isMaa \? MAAYUAN_REQUIRED_SCOPES : YUANASSIST_REQUIRED_SCOPES/)
})

test('MaaYuan 现有连接以 PATCH scope 原地升级而不创建新连接', () => {
  const start = profile.indexOf('async function upgradeForMaaYuan')
  const end = profile.indexOf('async function removeToken', start)
  const upgrade = profile.slice(start, end)
  assert.ok(start >= 0 && end > start)
  assert.deepEqual(mergeScopes(['inventory:write', 'operator:scan:write'], MAAYUAN_REQUIRED_SCOPES), MAAYUAN_REQUIRED_SCOPES)
  assert.match(upgrade, /updateOpenApiTokenScopes\(id, nextScopes\)/)
  assert.doesNotMatch(upgrade, /generateOpenApiToken/)
})

test('高级权限选择器展示星石采集权限分组', () => {
  assert.match(profile, /key: "star"/)
  assert.match(profile, /permission\.scope\.startsWith\(group\.key \+ ":"\)/)
  assert.match(profile, /:permission-groups="permissionGroups"/)
  assert.match(dialog, /v-for="group in permissionGroups"/)
  assert.match(dialog, /v-for="permission in group.items"/)
})

test('MaaYuan 连接创建结果提供背包同步步骤', () => {
  assert.match(profile, /mode: "自动识别背包"/)
  assert.match(profile, /:maayuan-tasks="MAAYUAN_SYNC_TASKS"/)
  assert.match(dialog, /v-if="result"/)
  assert.match(dialog, /<template v-if="isMaa">\s*<p class="cd-next-hint"[\s\S]*?<details class="cd-guide-details">/)
  assert.match(dialog, /v-for="task in maayuanTasks"/)
})

test('MaaYuan 连接按钮暴露给新手教程并继续复用现有连接逻辑', () => {
  assert.match(profile, /:data-tour="group.kind === 'maayuan' \? 'maayuan-sync' : undefined"/)
  assert.match(profile, /@click="openConnectDialog\(group.kind, \$event.currentTarget\)"/)
  assert.match(profile, /<ProfileConnectionDialog[^>]*:mode="dialogMode"[\s\S]*?@submit="createConnection"/)
})

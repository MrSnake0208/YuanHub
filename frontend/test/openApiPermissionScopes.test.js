// 第三方 API 凭证权限选择器的覆盖回归测试（node:test，零依赖）
// 运行：node --test test/openApiPermissionScopes.test.js
//
// 背景：profile.vue 的 permissionGroups 是**前缀白名单**，未被列出的前缀会被
// 静默过滤掉——后端新增 scope 后，界面上根本不会出现对应复选框，用户勾不到，
// 也不会报错。这里锁住不变量：前端已知的每个 scope 前缀都必须在 permissionGroups
// 里有对应分组，避免以后再加 scope 时重演同一个问题。
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { FALLBACK_DESCRIPTIONS } from '../src/utils/openApiToken.js'

const profile = readFileSync(new URL('../src/pages/user/profile.vue', import.meta.url), 'utf8')

function groupPrefixes() {
  const start = profile.indexOf('const permissionGroups = computed')
  assert.notEqual(start, -1, 'profile.vue 里找不到 permissionGroups')
  const end = profile.indexOf('const groupedTokens', start)
  assert.notEqual(end, -1, 'profile.vue 里找不到权限分组结束位置')
  const block = profile.slice(start, end)
  return new Set(Array.from(block.matchAll(/\{ key: "([a-z]+)"/g)).map((m) => m[1]))
}

const knownPrefixes = Array.from(
  new Set(Object.keys(FALLBACK_DESCRIPTIONS).map((key) => key.split(':')[0]))
)

test('permissionGroups 覆盖前端已知的全部 scope 前缀', () => {
  const prefixes = groupPrefixes()
  for (const prefix of knownPrefixes) {
    assert.equal(
      prefixes.has(prefix),
      true,
      `缺少 "${prefix}:" 分组：该前缀下的权限不会出现在权限选择器里，用户勾不到`
    )
  }
})

test('活动日历 scope 有分组、有中文标题、有兜底描述', () => {
  assert.equal(groupPrefixes().has('calendar'), true)
  assert.match(profile, /"calendar:read": "[^"]*[\u4e00-\u9fff][^"]*"/)
  assert.ok(FALLBACK_DESCRIPTIONS['calendar:read'])
})

test('后端返回的权限分组接入可勾选的权限选择器', () => {
  const dialog = readFileSync(new URL('../src/components/ProfileConnectionDialog.vue', import.meta.url), 'utf8')
  assert.equal(groupPrefixes().has('calendar'), true)
  assert.match(profile, /permission\.scope\.startsWith\(group\.key \+ ":"\)/)
  assert.match(profile, /:permission-groups="permissionGroups"/)
  assert.match(dialog, /v-for="group in permissionGroups"/)
  assert.match(dialog, /<label v-for="permission in group.items"[\s\S]*?<input v-model="scopes" type="checkbox" :value="permission.scope"/)
})

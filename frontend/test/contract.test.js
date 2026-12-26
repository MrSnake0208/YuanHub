// Monorepo 前后端契约一致性测试（node:test，零依赖）
// 默认读取当前工作树 backend/，可用 YUANHUB_BACKEND_ROOT 指定其他后端源码目录。
// 在 frontend/ 运行 npm run test:contract；根测试入口按范围选择，前端 test:all 不包含此项。
// 校验后端 OpenApiTokenService/OpenApiPermission/InventoryController 与前端
// openApi.js/inventory.js/profile.vue/utils 的字段名、路径、scope key 一致，
// 防止再次出现 create_time vs created_at、{key,code,desc} vs {scope,description}、
// token 明文回传、缺少 account_id 等字段漂移。
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const frontendRoot = fileURLToPath(new URL('../', import.meta.url))
const backendRoot = resolve(process.env.YUANHUB_BACKEND_ROOT || resolve(frontendRoot, '../backend'))

function readFrontend(rel) {
  return readFileSync(resolve(frontendRoot, rel), 'utf8')
}

function readBackend(rel) {
  const file = resolve(backendRoot, rel)
  try {
    return readFileSync(file, 'utf8')
  } catch (cause) {
    throw new Error(`跨仓契约无法读取 ${file}。请设置 YUANHUB_BACKEND_ROOT 指向完整的 backend 源码目录，再运行 npm run test:contract。`, { cause })
  }
}

const backendService = readBackend('src/main/kotlin/com/lhs/share/openapi/OpenApiTokenService.kt')
const backendPermission = readBackend('src/main/kotlin/com/lhs/share/openapi/OpenApiPermission.kt')
const backendTokenCtrl = readBackend('src/main/kotlin/com/lhs/share/openapi/OpenApiTokenController.kt')
const backendGenerateRequest = readBackend('src/main/kotlin/com/lhs/share/controller/request/openapi/OpenApiTokenGenerateRequest.kt')
const backendUpdateRequest = readBackend('src/main/kotlin/com/lhs/share/controller/request/openapi/OpenApiTokenScopesUpdateRequest.kt')
const backendInventoryCtrl = readBackend('src/main/kotlin/com/lhs/share/hub/controller/inventory/InventoryController.kt')
const backendInventoryRecordPage = readBackend('src/main/kotlin/com/lhs/share/hub/controller/inventory/response/InventoryRecordPageResponse.kt')
const backendOperatorCtrl = readBackend('src/main/kotlin/com/lhs/share/hub/controller/operator/OperatorController.kt')
const backendOperatorRecordPage = readBackend('src/main/kotlin/com/lhs/share/hub/controller/operator/response/OperatorResponses.kt')
const backendOpenApiOperatorCtrl = readBackend('src/main/kotlin/com/lhs/share/openapi/OpenApiOperatorController.kt')
const backendAccountCtrl = readBackend('src/main/kotlin/com/lhs/share/hub/controller/account/AccountController.kt')

const frontendApi = readFrontend('src/api/openApi.js')
const frontendAccounts = readFrontend('src/api/accounts.js')
const frontendInventory = readFrontend('src/api/inventory.js')
const frontendOperator = readFrontend('src/api/operator.js')
const frontendProfile = readFrontend('src/pages/user/profile.vue')
const frontendGameAccountManager = readFrontend('src/components/GameAccountManager.vue')
const frontendUtil = readFrontend('src/utils/openApiToken.js')
const frontendInventoryPage = readFrontend('src/pages/inventory/index.vue')
const frontendOperatorPage = readFrontend('src/pages/operator/index.vue')
const frontendAccountEvents = readFrontend('src/api/accountEvents.js')
const frontendRoutes = readFrontend('src/router/routes.js')

function revision(root) {
  const head = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
  const dirty = execFileSync('git', ['-C', root, 'status', '--porcelain=v1'], { encoding: 'utf8' }).trim()
  return head + (dirty ? ' (dirty)' : ' (clean)')
}

console.info(`[contract] frontend=${revision(frontendRoot)} backend=${revision(backendRoot)} protocols=operator-v4,operator-v5`)

test('token 列表字段契约：token_id/account_id/account_name/scopes/created_at，且不再返回 token 明文', () => {
  assert.match(backendService, /data class OpenApiTokenListItemDto\(/)
  assert.match(backendService, /val accountName/)
  assert.match(backendService, /val scopes: List<String>/)
  assert.match(backendService, /val createdAt: Instant/)
  // 前端列表项消费 token_id / account_name / scopes / created_at
  assert.match(frontendProfile, /tokenItem\.token_id/)
  assert.match(frontendProfile, /tokenItem\.account_name/)
  assert.match(frontendProfile, /tokenItem\.scopes/)
  assert.match(frontendProfile, /formatCreateTime\(item\.created_at\)/)
  assert.doesNotMatch(frontendProfile, /\b(?:item|tokenItem)\.(?:token|create_time)\b/)
  // 前端列表不再消费 t.token 明文或旧的 create_time
  assert.doesNotMatch(frontendProfile, /\bt\.token\b/)
  assert.doesNotMatch(frontendProfile, /\bt\.create_time/)
})
test('权限列表字段契约：scope/description（字符串 key，非数字 code）', () => {
  assert.match(backendPermission, /OpenApiPermissionDto\(scope = it\.key, description = it\.desc\)/)
  // 前端 descByKey 在 utils/openApiToken.js 中按 p.scope 匹配、读 hit.description
  assert.match(frontendUtil, /p\.scope/)
  assert.match(frontendUtil, /hit\.description/)
  // 确保前端不再依赖数字 code / desc 字段
  assert.doesNotMatch(frontendUtil, /p\.code/)
  assert.doesNotMatch(frontendUtil, /hit\.desc\b/)
})

test('scope key 前后端一致：inventory、operator 与星石采集写权限', () => {
  for (const k of [
    'inventory:read', 'inventory:write', 'inventory:export',
    'operator:read', 'operator:write', 'operator:export', 'operator:scan:write',
    'star:sync:write'
  ]) {
    assert.ok(backendPermission.includes(k), '后端缺 ' + k)
    // openApi.js 只透传 scopes，不枚举 key；实际前端兜底/展示在 utils 与 profile
    assert.ok(frontendUtil.includes(k), '前端缺 ' + k)
  }
})

test('生成接口 body 字段 account_id/scopes/remark 前后端一致', () => {
  assert.match(backendGenerateRequest, /val accountId: String/)
  assert.match(backendGenerateRequest, /val scopes: List<String>/)
  assert.match(backendGenerateRequest, /val remark: String\?/)
  assert.match(frontendApi, /account_id: accountId/)
  assert.match(frontendApi, /scopes, remark/)
})

test('删除接口按 token_id：DELETE /user/open-api/tokens/{tokenId}', () => {
  assert.match(backendTokenCtrl, /"\/tokens\/\{tokenId\}"/)
  assert.match(frontendApi, /\/user\/open-api\/tokens\/' \+ encodeURIComponent\(tokenId\)/)
})

test('更新权限接口按版本增删 scopes，前后端路径与 body 一致', () => {
  assert.match(backendUpdateRequest, /val grantScopes: List<String>/)
  assert.match(backendUpdateRequest, /val revokeScopes: List<String>/)
  assert.match(backendUpdateRequest, /val confirmedScopes: List<String>\?/)
  assert.match(backendService, /if \(request\.scopes != null \|\| version == null\) changed\(\)/)
  assert.match(backendTokenCtrl, /@RequestHeader\("If-Match", required = false\) version: String\?/)
  assert.match(backendTokenCtrl, /@PatchMapping\("\/tokens\/\{tokenId\}\/scopes"/)
  assert.match(frontendApi, /encodeURIComponent\(tokenId\) \+ '\/scopes'/)
  assert.match(frontendApi, /method: 'PATCH'/)
  assert.match(frontendApi, /'If-Match': version/)
  assert.match(frontendApi, /headers: versionHeaders\(version\),\s*body: \{ grant_scopes: grant, revoke_scopes: revoke, confirmed_scopes: confirmedScopes \}/)
})

test('统一子账号 CRUD 路径前后端一致（/v1/accounts，库存 × 密探共用）', () => {
  // 后端：AccountController @RequestMapping("/v1/accounts")
  assert.match(backendAccountCtrl, /RequestMapping\("\/v1\/accounts"/)
  assert.match(backendAccountCtrl, /@PostMapping/)
  assert.match(backendAccountCtrl, /@GetMapping/)
  assert.match(backendAccountCtrl, /@PatchMapping\("\/\{accountId\}"/)
  assert.match(backendAccountCtrl, /@DeleteMapping\("\/\{accountId\}"/)
  // 前端：src/api/accounts.js 统一账号模块
  assert.match(frontendAccounts, /const PATH = '\/v1\/accounts'/)
  assert.match(frontendAccounts, /request\(PATH, \{ auth: true, expectedUserId, onRevalidated \}\)/)
  assert.match(frontendAccounts, /PATH \+ '\/' \+ encodeURIComponent\(accountId\)/)
  // 库存 / 密探 / Token 页均复用这一套账号函数，不再各自调用被删的旧地址
  assert.match(frontendInventory, /from '\.\/accounts\.js'/)
  assert.match(frontendOperator, /from '\.\/accounts\.js'/)
  assert.match(frontendProfile, /from ["']\.\.\/\.\.\/api\/accounts\.js["']/)
  // 账号创建 UI 已收敛到统一的 GameAccountManager；创建调用必须继续走统一账号模块。
  assert.match(frontendProfile, /<GameAccountManager\b/)
  assert.match(frontendGameAccountManager, /from ["']\.\.\/api\/accounts\.js["']/)
  assert.match(frontendGameAccountManager, /await createAccount\(name, game\)/)
  assert.doesNotMatch(frontendProfile, /请先去.*库存页.*创建/)
  // 旧地址的调用方式（PATH + '/accounts'）不得再出现于库存/密探 API 模块
  assert.doesNotMatch(frontendInventory, /PATH \+ '\/accounts'/)
  assert.doesNotMatch(frontendOperator, /PATH \+ '\/accounts'/)
})

test('库存查询携带 account_id（后端必填 + 前端透传）', () => {
  assert.match(backendInventoryCtrl, /account_id/)
  assert.match(frontendInventory, /account_id/)
})

test('导出接口 raw 返回（无 ApiResult 包装）', () => {
  assert.match(frontendInventory, /raw: true/)
})

test('记录列表游标分页：items/next_cursor', () => {
  assert.match(backendInventoryRecordPage, /val items: List<InventoryRecordListItemDto>/)
  assert.match(backendInventoryRecordPage, /val nextCursor: String\?/)
  assert.match(frontendInventoryPage, /next_cursor/)
  assert.match(backendOperatorRecordPage, /OperatorRecordPageResponse\(val items/)
  assert.match(backendOperatorRecordPage, /nextCursor: String\?/)
  // 密探记录分页在 API 层（operator.js）仍透传 next_cursor；
  // 运营页已移除「导入记录」tab（见规划决策），页面不再消费该字段。
  assert.match(frontendOperator, /next_cursor/)
  assert.doesNotMatch(frontendOperatorPage, /next_cursor/)
})

test('密探个人数据路径前后端一致', () => {
  assert.match(backendOperatorCtrl, /PostMapping\("\/import"/)
  assert.match(backendOperatorCtrl, /PostMapping\("\/import\/preview"/)
  assert.match(backendOperatorCtrl, /GetMapping\("\/current"/)
  assert.match(backendOperatorCtrl, /GetMapping\("\/records"/)
  assert.match(backendOperatorCtrl, /DeleteMapping\("\/records\/\{recordId\}"/)
  assert.match(backendOperatorCtrl, /GetMapping\("\/export"/)
  assert.match(backendOperatorCtrl, /GetMapping\("\/catalog"/)
  assert.match(frontendOperator, /PATH \+ '\/import'/)
  assert.match(frontendOperator, /PATH \+ '\/import\/preview'/)
  assert.match(frontendOperator, /PATH \+ '\/current'/)
  assert.match(frontendOperator, /PATH \+ '\/records'/)
  assert.match(frontendOperator, /PATH \+ '\/records\/' \+ encodeURIComponent\(recordId\)/)
  assert.match(frontendOperator, /PATH \+ '\/export'/)
  assert.match(frontendOperator, /PATH \+ '\/catalog'/)
})

test('密探导出 raw 返回（无 ApiResult 包装）', () => {
  assert.match(frontendOperator, /raw: true/)
})

test('OpenAPI 密探控制器存在且复用 operator scope', () => {
  assert.match(backendOpenApiOperatorCtrl, /\/open-api\/operator/)
  assert.match(backendOpenApiOperatorCtrl, /OPERATOR_READ/)
  assert.match(backendOpenApiOperatorCtrl, /OPERATOR_WRITE/)
  assert.match(backendOpenApiOperatorCtrl, /OPERATOR_EXPORT/)
  assert.match(backendOpenApiOperatorCtrl, /scan-import\/preview/)
  assert.match(backendOpenApiOperatorCtrl, /scan-import\/commit/)
})

test('密探页面路由已在路由表中注册', () => {
  assert.match(frontendRoutes, /path: '\/operator'/)
  assert.match(frontendRoutes, /src\/pages\/operator\/index\.vue/)
})

test('账号级 SSE 事件契约：Bearer fetch、账号路径与密探事件', () => {
  assert.match(backendAccountCtrl, /GetMapping\("\/\{accountId\}\/events"/)
  assert.match(backendAccountCtrl, /TEXT_EVENT_STREAM_VALUE/)
  assert.match(frontendAccountEvents, /Accept: 'text\/event-stream'/)
  assert.match(frontendAccountEvents, /const token = auth\.accessToken/)
  assert.match(frontendAccountEvents, /Authorization: 'Bearer ' \+ token\b/)
  assert.match(frontendAccountEvents, /accountClosing\(error\.status, error\.code, token\)/)
  assert.match(frontendAccountEvents, /v1\/accounts/)
  assert.match(frontendOperatorPage, /operator_scan_import/)

})


test('operator v4正式schema和有效/错误样例在前后端保持一致', () => {
  assert.deepEqual(JSON.parse(readFrontend('docs/schemas/operator-growth-exchange-v4.schema.json')), JSON.parse(readBackend('src/main/resources/schema/operator-growth-exchange-v4.schema.json')))
  for (const name of ['independent.valid.json', 'legacy31.valid.json', 'unowned-stage.invalid.json']) {
    assert.deepEqual(JSON.parse(readFrontend('docs/examples/operator-growth-exchange-v4/' + name)), JSON.parse(readBackend('src/test/resources/operator-growth-exchange-v4/' + name)))
  }
})


test('operator v5 schema及突破/未知观测样例在前后端一致', () => {
  assert.deepEqual(JSON.parse(readFrontend('docs/schemas/operator-growth-exchange-v5.schema.json')), JSON.parse(readBackend('src/main/resources/schema/operator-growth-exchange-v5.schema.json')))
  for (const name of ['boundary.valid.json', 'out-of-range.invalid.json']) assert.deepEqual(JSON.parse(readFrontend('docs/examples/operator-growth-exchange-v5/' + name)), JSON.parse(readBackend('src/test/resources/operator-growth-exchange-v5/' + name)))
})

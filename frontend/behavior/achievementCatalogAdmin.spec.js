import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { installViewport } from '../test-support/viewport.js'
import { dialog } from '../src/utils/dialog.js'
import Page from '../src/pages/achievement/admin.vue'
import { auth } from '../src/store/auth.js'
import * as api from '../src/api/achievementCatalogAdmin.js'
import { getVisibleAdminTools } from '../src/utils/adminTools.js'
import { requiresBetaApi } from '../src/utils/betaAccess.js'
import { isRouteAccessAllowed } from '../src/utils/routeAccess.js'
import { routes } from '../src/router/routes.js'

vi.mock('../src/store/auth.js', async () => ({ auth: (await import('vue')).reactive({ userInfo: { id: 'admin' }, adminAccess: { permissions: ['achievement_catalog:write'] } }) }))
vi.mock('../src/api/achievementCatalogAdmin.js', () => ({ getAchievementCatalogAdmin: vi.fn(), achievementCatalogCommand: vi.fn(), exportAchievementCatalog: vi.fn() }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn(async () => ({ operators: [] })) }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
const clone = v => JSON.parse(JSON.stringify(v))
function content(game = '代号鸢') {
  return { game, data_status: 'partial', coverage: '测试范围', categories: [{ category_id: 'cat_fixture', name: '分类', sort: 0, enabled: true }], retired_ids: [], catalog_version: '', entries: [{ achievement_id: 'yh_test_1', game, category_id: 'cat_fixture', name: '测试成就', condition: '条件', sort: 0, is_hidden: null, rewards: null, target: null, linked_metric: null }] }
}
function state(game = '代号鸢') {
  const draft = content(game)
  return { revision: 3, draft, published: { version: 'v1', content: { ...clone(draft), entries: [], data_status: 'empty' }, published_at: '2026-10-18', published_by: 'admin' }, history: [], compatibility_issues: [], reward_items: [{ item_key: 'test_coin', name: '测试币', games: ['代号鸢', '如鸢'] }] }
}
const button = (w, label) => w.findAll('button').find(b => b.text() === label)
async function menuAction(w, label) {
  await w.get('[aria-label="成就目录更多操作"]').trigger('click')
  await button(w.get('#adm-ach-menu'), label).trigger('click')
  await flushPromises()
}
let wrappers = []
async function page(query = '') {
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: Page }, { path: '/away', component: { template: '<p>其他页面</p>' } }] })
  await router.push('/' + query); await router.isReady()
  const w = mount(RouterView, { attachTo: document.body, global: { plugins: [router], stubs: { teleport: true, IslandSidebar: true, RouterLink: RouterLinkStub } } })
  wrappers.push(w); await flushPromises(); return w
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  if (!globalThis.CSS?.escape) vi.stubGlobal('CSS', { escape: value => value })
  auth.userInfo = { id: 'admin' }; auth.adminAccess = { permissions: ['achievement_catalog:write'] }
  api.getAchievementCatalogAdmin.mockImplementation(game => Promise.resolve(state(game)))
})
afterEach(() => { wrappers.forEach(w => { const element = w.element; w.unmount(); element.remove() }); wrappers = []; vi.unstubAllGlobals() })

it('普通用户不读取后台，入口由权限控制且不依赖玩家内测开关', async () => {
  auth.adminAccess = { permissions: [] }
  const w = await page()
  expect(w.text()).toContain('需要成就目录管理权限')
  expect(api.getAchievementCatalogAdmin).not.toHaveBeenCalled()
  expect(getVisibleAdminTools(auth.adminAccess).some(t => t.key === 'achievement-catalog')).toBe(false)
  expect(getVisibleAdminTools({ permissions: ['achievement_catalog:write'] }).some(t => t.key === 'achievement-catalog')).toBe(false)
  expect(getVisibleAdminTools({ permissions: ['achievement_catalog:write', 'archive:access'] }).some(t => t.key === 'achievement-catalog')).toBe(true)
  const route = routes.find(r => r.path === '/achievement/admin')
  expect(isRouteAccessAllowed(route.meta, auth.adminAccess)).toBe(false)
  expect(isRouteAccessAllowed(route.meta, { permissions: ['achievement_catalog:write'] })).toBe(false)
  expect(isRouteAccessAllowed(route.meta, { permissions: ['achievement_catalog:write', 'archive:access'] })).toBe(true)
  expect(route.meta.feature).toBeUndefined()
  expect(requiresBetaApi('POST', '/v1/admin/achievement-catalogs/publish')).toBe(false)
})

it('修改只保存草稿，失败保留输入且未保存时禁止发布和切游戏丢失', async () => {
  const w = await page()
  await w.get('[data-achievement-id]').trigger('click')
  const input = w.get('#achievement-name')
  await input.setValue('更名')
  const menu = w.get('[aria-label="成就目录更多操作"]')
  await menu.trigger('click')
  expect(button(w, '预览发布').attributes('disabled')).toBeDefined()
  await menu.trigger('click')
  dialog.confirm.mockResolvedValueOnce(false)
  await button(w, '如鸢').trigger('click'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledOnce()
  expect(api.getAchievementCatalogAdmin).toHaveBeenCalledTimes(1)
  api.achievementCatalogCommand.mockRejectedValueOnce(Object.assign(new Error('目录版本冲突'), { status: 409 }))
  await button(w, '保存草稿').trigger('click'); await flushPromises()
  expect(input.element.value).toBe('更名')
  expect(w.text()).toContain('目录版本冲突')
  expect(api.achievementCatalogCommand.mock.calls[0][2]).toBe('draft')
  expect(api.achievementCatalogCommand.mock.calls[0][4].catalog.entries[0].name).toBe('更名')
  expect(api.achievementCatalogCommand.mock.calls.some(c => c[2] === 'publish')).toBe(false)
})

it('发布预览有错误时禁止确认，干净预览需要另一次确认发布', async () => {
  const w = await page()
  api.achievementCatalogCommand.mockResolvedValueOnce({ expected_revision: 3, changes: [], category_changes: [], errors: ['成就名称必填'], progress_changes: [], restored_from: null })
  await menuAction(w, '预览发布')
  expect(w.text()).toContain('成就名称必填')
  expect(button(w, '确认发布').attributes('disabled')).toBeDefined()
  await button(w, '取消').trigger('click')
  api.achievementCatalogCommand.mockResolvedValueOnce({ expected_revision: 3, changes: [{ achievement_id: 'yh_test_1', name: '测试成就', kind: 'add' }], category_changes: [], errors: [], progress_changes: [], restored_from: null })
  await menuAction(w, '预览发布')
  expect(api.achievementCatalogCommand.mock.calls.some(c => c[2] === 'publish')).toBe(false)
  api.achievementCatalogCommand.mockResolvedValueOnce({ ...state(), revision: 4 })
  await button(w, '确认发布').trigger('click'); await flushPromises()
  expect(api.achievementCatalogCommand).toHaveBeenLastCalledWith('代号鸢', 'admin', 'publish', 3, {})
  expect(w.text()).toContain('目录已发布')
})

it('发布错误按名称合并且可定位编辑，不丢失未知错误', async () => {
  const initial = state(); initial.draft.data_status = 'empty'; initial.draft.coverage = '暂无已核验资料'
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page()
  api.achievementCatalogCommand.mockResolvedValueOnce({ expected_revision: 3, changes: [], category_changes: [], errors: ['yh_test_1：进度类型非法', 'yh_test_1：目标必须为正数', 'yh_unknown：其他错误'], progress_changes: [], restored_from: null })
  await menuAction(w, '预览发布')
  const problems = w.get('[role="dialog"] [role="alert"]')
  expect(problems.text()).toContain('进度类型非法；目标必须为正数')
  expect(problems.text()).toContain('yh_unknown：其他错误')
  expect(problems.text()).not.toContain('yh_test_1：')
  expect(problems.findAll('button').filter(b => b.text() === '编辑「测试成就」')).toHaveLength(1)
  expect(button(w, '确认发布').attributes('disabled')).toBeDefined()
  await button(w, '编辑「测试成就」').trigger('click')
  expect(w.get('#achievement-name').element.value).toBe('测试成就')
  expect(api.achievementCatalogCommand.mock.calls.map(c => c[2])).toEqual(['preview'])
})

it('已有未核验草稿可直接预览确认发布，不显示来源或核验表单', async () => {
  const initial = state(); initial.draft.data_status = 'empty'; initial.draft.coverage = '暂无已核验资料'
  initial.draft.entries[0].condition = ''; initial.draft.entries[0].rewards = null
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page(); await w.get('[data-achievement-id]').trigger('click')
  expect(w.find('[role="dialog"] select option[value="complete"]').exists()).toBe(false)
  expect(w.text()).not.toContain('资料来源')
  expect(w.find('input[type="url"]').exists()).toBe(false)
  expect(w.text()).not.toContain('核验日期'); expect(w.text()).not.toContain('核验状态')
  expect(w.find('input[type="date"]').exists()).toBe(false)
  api.achievementCatalogCommand.mockResolvedValueOnce({ expected_revision: 3, changes: [{ achievement_id: 'yh_test_1', name: '测试成就', kind: 'add' }], category_changes: [], errors: [], progress_changes: [], restored_from: null })
  await menuAction(w, '预览发布')
  expect(w.get('[role="dialog"]').text()).toContain('范围：部分收录')
  expect(button(w, '确认发布').attributes('disabled')).toBeUndefined()
  api.achievementCatalogCommand.mockResolvedValueOnce({ ...initial, revision: 4 })
  await button(w, '确认发布').trigger('click'); await flushPromises()
  expect(api.achievementCatalogCommand.mock.calls.map(c => c[2])).toEqual(['preview', 'publish'])
  expect(api.achievementCatalogCommand.mock.lastCall[4]).toEqual({})
  expect(Object.keys(initial.draft.entries[0])).toHaveLength(10)
})

it('回滚错误使用历史名称且不提供编辑当前草稿的跳转', async () => {
  const initial = state(), old = content(); old.entries[0].name = '历史名称'
  initial.history = [{ version: 'v0', content: old }]
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page()
  await menuAction(w, '发布历史与回滚')
  await w.findAll('select').find(s => s.text().includes('选择历史版本')).setValue('v0')
  api.achievementCatalogCommand.mockResolvedValueOnce({ expected_revision: 3, changes: [], category_changes: [], errors: ['yh_test_1：进度口径不兼容'], progress_changes: [], restored_from: 'v0' })
  await button(w, '对比并预览回滚').trigger('click'); await flushPromises()
  const problems = w.get('[role="dialog"] [role="alert"]')
  expect(problems.text()).toContain('历史名称：')
  expect(problems.text()).not.toContain('测试成就')
  expect(problems.find('button').exists()).toBe(false)
  expect(button(w, '确认回滚并发布新版本').attributes('disabled')).toBeDefined()
})

it('退出或切换登录身份丢弃旧请求结果，不把旧管理员草稿显示给新用户', async () => {
  let resolve
  api.getAchievementCatalogAdmin.mockReturnValueOnce(new Promise(r => { resolve = r }))
  const w = await page()
  auth.userInfo = null; await flushPromises()
  resolve(state()); await flushPromises()
  expect(w.find('[data-achievement-id]').exists()).toBe(false)
  expect(w.text()).not.toContain('测试成就')
})

it('清空目标保存 null，不生成旧进度类型或单位字段', async () => {
  const initial = state(); initial.draft.entries[0].target = 10
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page(); await w.get('[data-achievement-id]').trigger('click')
  await w.get('form.adm-ach-fields input[max="1000000000000"]').setValue('')
  api.achievementCatalogCommand.mockImplementation((g, u, action, revision, fields) => Promise.resolve({ ...initial, revision: 4, draft: fields.catalog }))
  await button(w, '保存草稿').trigger('click'); await flushPromises()
  const e = api.achievementCatalogCommand.mock.calls[0][4].catalog.entries[0]
  expect(e.target).toBeNull(); expect(Object.keys(e)).toHaveLength(10)
})

it('导入先预览，非法项禁用确认；策略变化必须重做预览，确认只写草稿', async () => {
  const w = await page()
  await menuAction(w, '导入目录 JSON')
  const document = content()
  const input = w.get('[data-testid="catalog-import"]')
  Object.defineProperty(input.element, 'files', { configurable: true, value: [{ name: 'catalog.json', size: 200, text: async () => JSON.stringify(document) }] })
  await input.trigger('change'); await flushPromises()
  const plan = { expected_revision: 3, strategy: 'keep', preview_token: 'test-preview', items: [{ outcome: 'invalid', message: '非法条目' }] }
  api.achievementCatalogCommand.mockResolvedValueOnce(plan)
  await button(w, '预览导入').trigger('click'); await flushPromises()
  expect(button(w, '确认导入草稿').attributes('disabled')).toBeDefined()
  const strategy = w.findAll('select').find(s => s.text().includes('明确更新冲突条目'))
  await strategy.setValue('update')
  expect(button(w, '确认导入草稿').element.disabled).toBe(true)
  expect(w.find('.adm-ach-import-stats').exists()).toBe(false)
  api.achievementCatalogCommand.mockResolvedValueOnce({ ...plan, strategy: 'update', items: [{ outcome: 'conflict', message: '更新并重新核验' }] })
  await button(w, '预览导入').trigger('click'); await flushPromises()
  api.achievementCatalogCommand.mockResolvedValueOnce({ ...state(), revision: 4 })
  await button(w, '确认导入草稿').trigger('click'); await flushPromises()
  expect(api.achievementCatalogCommand).toHaveBeenLastCalledWith('代号鸢', 'admin', 'import-confirm', 3, { document, strategy: 'update', preview_token: 'test-preview' })
  expect(api.achievementCatalogCommand.mock.calls.some(c => c[2] === 'publish')).toBe(false)
})

it('旧字段阻止编辑，提供原始导出和逐项问题', async () => {
  const initial = state(); initial.compatibility_issues = ['draft/yh_test_1：旧字段 aliases 非空，须核对保留方式']
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page()
  expect(w.text()).toContain('当前只读'); expect(w.text()).toContain('旧字段 aliases 非空')
  expect(w.get('[aria-label="新增成就"]').element.disabled).toBe(true)
  expect(w.get('[data-achievement-id]').element.disabled).toBe(true)
  expect(w.find('form.adm-ach-fields').exists()).toBe(false)
  expect(button(w, '导出旧目录原始文档')).toBeDefined()
  expect(api.achievementCatalogCommand).not.toHaveBeenCalled()
})

it('未保存编辑离开时可取消，版本冲突后可导出本地内容再恢复', async () => {
  const w = await page(); await w.get('[data-achievement-id]').trigger('click')
  await w.get('#achievement-name').setValue('本地待保存名称')
  dialog.confirm.mockResolvedValueOnce(false)
  await w.vm.$router.push('/away'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledOnce()
  expect(w.text()).toContain('成就目录管理')
  let exported
  const OriginalBlob = globalThis.Blob, OriginalURL = globalThis.URL
  vi.stubGlobal('Blob', class extends OriginalBlob { constructor(parts, options) { super(parts, options); exported = JSON.parse(parts[0]) } })
  vi.stubGlobal('URL', class extends OriginalURL { static createObjectURL() { return 'blob:synthetic' } static revokeObjectURL() {} })
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
  await menuAction(w, '导出本地未保存草稿')
  expect(exported.catalog.entries[0].name).toBe('本地待保存名称')
  expect(exported.format).toBe('yuanhub-achievement-catalog')
  expect(api.exportAchievementCatalog).not.toHaveBeenCalled()
  expect(w.text()).toContain('已导出本地未保存草稿')
})

it('刷新或历史恢复移除当前选中条目时回到列表，手机不会停留在空编辑视图', async () => {
  const viewport = installViewport(390)
  const w = await page(); await w.get('[data-achievement-id]').trigger('click')
  expect(w.get('main').classes()).toContain('adm-show-detail')
  const latest = state(); latest.revision = 4; latest.draft.entries = []
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(latest)
  viewport.resize(1440); await flushPromises()
  await w.get('[aria-label="重新读取"]').trigger('click'); await flushPromises()
  viewport.resize(390); await flushPromises()
  expect(w.get('main').classes()).not.toContain('adm-show-detail')
  expect(w.find('form.adm-ach-fields').exists()).toBe(false)
  expect(w.find('[aria-label="成就列表"]').exists()).toBe(true)
})

it('1590条列表分页且跨页/筛选保留奖励草稿，失败保存聚焦摘要并保留行错误', async () => {
  const initial = state(), base = clone(initial.draft.entries[0])
  initial.draft.entries = Array.from({ length: 1590 }, (_, i) => ({ ...clone(base), achievement_id: 'yh_test_' + i, name: '测试成就' + i, sort: i }))
  api.getAchievementCatalogAdmin.mockResolvedValueOnce(initial)
  const w = await page()
  expect(w.findAll('[data-achievement-id]')).toHaveLength(50)
  await w.get('[data-achievement-id]').trigger('click')
  await w.findAll('select').find(s => s.text().includes('资料未补齐')).setValue('known')
  const item = w.get('#reward-item-0')
  await item.setValue('test_coin')
  await w.get('[aria-label="奖励 1 数量"]').setValue('0')
  await button(w, '保存草稿').trigger('click'); await flushPromises()
  expect(api.achievementCatalogCommand).not.toHaveBeenCalled()
  expect(w.get('#reward-error-0').text()).toContain('正安全整数')
  expect(document.activeElement).toBe(w.get('[role="alert"]').element)
  await w.get('[aria-label="奖励 1 数量"]').setValue('1.0000000000000001')
  expect(w.get('#reward-error-0').text()).toContain('正安全整数')
  expect(w.get('[role="alert"]').text()).toContain('请修正奖励')
  await w.get('[aria-label="奖励 1 数量"]').setValue('15')
  await button(w, '下一页').trigger('click')
  expect(w.findAll('[data-achievement-id]')).toHaveLength(50)
  expect(w.get('[aria-label="成就列表分页"]').text()).toContain('第 2 / 32 页')
  await w.get('input[type="search"]').setValue('测试成就0')
  expect(w.findAll('[data-achievement-id]')).toHaveLength(1)
  expect(w.get('[aria-label="奖励 1 数量"]').element.value).toBe('15')
  api.achievementCatalogCommand.mockRejectedValueOnce(new Error('目录版本冲突'))
  await button(w, '保存草稿').trigger('click'); await flushPromises()
  expect(w.get('[aria-label="奖励 1 数量"]').element.value).toBe('15')
  const submitted = api.achievementCatalogCommand.mock.lastCall[4].catalog.entries[0]
  expect(submitted.rewards).toEqual([{ item_key: 'test_coin', name: '测试币', quantity: 15 }])
  expect(Object.keys(submitted)).toHaveLength(10)
})


it('采纳后的草稿链接选择正确游戏并定位系统ID条目', async () => {
  const w = await page('?game=' + encodeURIComponent('如鸢') + '&entry=yh_test_1')
  expect(api.getAchievementCatalogAdmin).toHaveBeenCalledWith('如鸢', 'admin')
  expect(w.find('form.adm-ach-fields').exists()).toBe(true)
  expect(w.get('[aria-label="成就编辑"] .adm-mono').text()).toBe('yh_test_1')
  await w.get('[aria-label="成就目录更多操作"]').trigger('click')
  expect(w.get('#adm-ach-menu').getComponent(RouterLinkStub).props('to')).toBe('/achievement/admin/suggestions')
})

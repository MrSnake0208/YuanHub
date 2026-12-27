import { managedShare as active, codeA } from '../test-support/managedShare.js'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, mount, flushPromises } from '@vue/test-utils'
import OperatorPage from '../src/pages/operator/index.vue'
import '../src/components/operator/OperatorGrowthTracker.vue'
import * as relationshipApi from '../src/api/operatorRelationships.js'
import * as operatorApi from '../src/api/operator.js'
import * as accountShareApi from '../src/api/accountShare.js'
import { updateAccount } from '../src/api/accounts.js'
import * as plannerApi from '../src/api/operatorPlanner.js'
import { PLANNER_RULES } from '../src/data/cultivationPlanner.js'
import { getCurrentStarState, patchCurrentStarState } from '../src/api/starState.js'
import { getCurrentStarLoadout, putCurrentStarLoadout } from '../src/api/starLoadout.js'
import { getCurrent as getInventoryCurrent, listAgentFavorites, listRecords } from '../src/api/inventory.js'
import { starLoadoutPresetStore } from '../src/domain/starLoadoutPresets.js'
import { auth } from '../src/store/auth.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { subscribeAccountEvents } from '../src/store/accountEvents.js'
import { dialog } from '../src/utils/dialog.js'
import * as features from '../src/config/features.js'
import { installViewport } from '../test-support/viewport.js'

const navigation = vi.hoisted(() => ({ query: {}, path: '/operator', push: vi.fn().mockResolvedValue(), replace: vi.fn().mockResolvedValue() }))
vi.mock('../src/config/instanceFeatures.js', () => ({
  instanceAllows: vi.fn(() => true), shareMode: vi.fn(() => 'full'), loadInstanceFeatures: vi.fn(),
}))
vi.mock('vue-router', async importOriginal => ({
  ...await importOriginal(),
  useRouter: () => ({ replace: navigation.replace, push: navigation.push, options: { history: { state: { position: 0 } } } }),
  useRoute: () => navigation,
  onBeforeRouteLeave: () => {}, onBeforeRouteUpdate: () => {},
}))
vi.mock('../src/api/operator.js', async importOriginal => {
  const actual = await importOriginal()
  return Object.fromEntries(Object.keys(actual).map(key => [key, vi.fn()]))
})
vi.mock('../src/api/inventory.js', async importOriginal => {
  const actual = await importOriginal()
  return { ...actual, getCurrent: vi.fn(), listAgentFavorites: vi.fn(), listRecords: vi.fn() }
})
vi.mock('../src/api/operatorPlanner.js', async importOriginal => {
  const actual = await importOriginal()
  return Object.fromEntries(Object.keys(actual).map(key => [key, vi.fn()]))
})
vi.mock('../src/api/operatorRelationships.js', () => ({ getRelationshipCatalog: vi.fn(), getRelationships: vi.fn(), patchRelationships: vi.fn() }))
vi.mock('../src/api/starState.js', () => ({ getCurrentStarState: vi.fn(), patchCurrentStarState: vi.fn() }))
vi.mock('../src/api/accountShare.js', () => ({ getAccountShare: vi.fn(), setAccountShareScope: vi.fn(), regenerateAccountShare: vi.fn(), revokeAccountShare: vi.fn() }))
vi.mock('../src/api/accounts.js', async importOriginal => ({ ...await importOriginal(), updateAccount: vi.fn() }))
vi.mock('../src/api/starLoadout.js', () => ({ getCurrentStarLoadout: vi.fn(), putCurrentStarLoadout: vi.fn() }))
vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: true, userInfo: { id: 'synthetic-user' } }) }
})
vi.mock('../src/store/activeAccount.js', async importOriginal => {
  const actual = await importOriginal()
  const { reactive } = await import('vue')
  return { ...actual, activeAccount: reactive({
    id: 'acc', gameFor: () => '如鸢', set: vi.fn(), setGame: vi.fn(), syncAccounts: vi.fn(),
  }) }
})
vi.mock('../src/store/accountEvents.js', () => ({ subscribeAccountEvents: vi.fn(() => () => {}) }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn().mockResolvedValue(true), alert: vi.fn() } }))

const operator = { id: 'op', name: '测试密探', rarity: 4, games: ['如鸢'] }
beforeEach(() => {
  vi.clearAllMocks()
  navigation.query = {}
  navigation.push.mockResolvedValue()
  navigation.replace.mockResolvedValue()
  auth.isLoggedIn = true
  auth.adminAccess = { permissions: ['operator_panel:use', 'operator_relationship:use'] }
  activeAccount.id = 'acc'
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [operator] })
  operatorApi.listOperatorAccounts.mockResolvedValue([{ id: 'acc', name: '测试账号', game: '如鸢' }])
  operatorApi.getOperatorCurrent.mockResolvedValue([])
  operatorApi.getOperatorAnnotations.mockResolvedValue({ items: [] })
  operatorApi.listOperatorScanReviews.mockResolvedValue({ items: [] })
  listAgentFavorites.mockImplementation(async account => ({ account_id: account, agent_ids: [] }))
  getInventoryCurrent.mockResolvedValue([])
  getCurrentStarState.mockResolvedValue({ generation: 0, entries: [] })
  getCurrentStarLoadout.mockResolvedValue({ generation: 0, revision: 0, loadouts: {} })
  vi.spyOn(starLoadoutPresetStore, 'load').mockResolvedValue()
  const media = new EventTarget()
  media.matches = false
  vi.stubGlobal('matchMedia', vi.fn(() => media))
})

it('今日历练的完整规划链接直接打开已启用的养成页签', async () => {
  navigation.query = { tab: 'tracking' }
  const wrapper = renderPage(); await flushPromises()
  expect(wrapper.get('#operator-tab-tracking').attributes('aria-selected')).toBe('true')
  expect(localStorage.getItem('operator-tabs')).toBe('tracking')
})

it('今日历练链接不会绕过养成规划功能开关', async () => {
  vi.spyOn(features, 'isFeatureEnabled').mockReturnValue(false)
  navigation.query = { tab: 'tracking' }
  const wrapper = renderPage(); await flushPromises()
  expect(wrapper.find('#operator-tab-tracking').exists()).toBe(false)
  expect(wrapper.find('#operator-panel-tracking').exists()).toBe(false)
})

const wrappers = new Set()
afterEach(() => {
  const errors = []
  wrappers.forEach(wrapper => {
    try { wrapper.unmount() } catch (error) { errors.push(error) }
  })
  wrappers.clear()
  vi.useRealTimers()
  if (errors.length) throw new AggregateError(errors, '密探页面测试清理失败')
})
function renderPage(options = {}, stubs = {}) {
  const wrapper = mount(OperatorPage, { ...options, global: { plugins: [createPinia()],
    stubs: { RouterLink: true, IslandSidebar: true, SiteFooter: true, AccountWorkspace: true, DataAccountContextBar: true,
      OperatorShareManager: true, OperatorGrowthTracker: { name: 'OperatorGrowthTracker', props: ['currentEntries', 'quickUpgradeState'], methods: { showToday: vi.fn() }, template: '<div />' }, StarLoadoutEditor: true, StarLoadoutModal: true, ...stubs },
    directives: { reveal: () => {} },
  } })
  wrappers.add(wrapper)
  return wrapper
}
it.each([
  [90, 15, 'elite', '等级受限', true],
  [70, 11, 'elite', '等级受限', true],
  [100, 17, 'elite', '已满级', true],
  [100, 17, 'level', '已满级', true],
  [100, 15, 'elite', '提升', false],
])('规划快捷修为和等级区分受限与满级：等级%s、修为%s、%s', async (level, elite, field, label, disabled) => {
  navigation.query = { tab: 'tracking' }
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level, elite, star_level: 25 } } }])
  const wrapper = renderPage(); await flushPromises()
  const tracker = wrapper.getComponent({ name: 'OperatorGrowthTracker' })
  const state = tracker.props('quickUpgradeState')({ id: 'op' }, field, 1, '提升')
  expect(state).toMatchObject({ visible: true, label, disabled })
  if (label === '等级受限') expect(state.title).toBe('已达当前等级修为上限，先提升等级')
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

it.each([false, true])('规划快捷觉醒材料齐备=%s时使用具名操作', async ready => {
  navigation.query = { tab: 'tracking' }
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [awakeningCatalog] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: awakeningCurrent() } }])
  getInventoryCurrent.mockImplementation(async ({ entityType }) => entityType === 'agent'
    ? [{ entity_type: 'agent', entries: { op: { count: ready ? 100 : 0 } } }]
    : [{ entity_type: 'item', entries: { zhuangjinboli: { count: ready ? 1 : 0 } } }])
  const wrapper = renderPage(); await flushPromises()
  const tracker = wrapper.getComponent({ name: 'OperatorGrowthTracker' })
  expect(tracker.props('quickUpgradeState')({ id: 'op' }, 'star', 1, '提升至下一节点')).toMatchObject({
    visible: true, disabled: false, label: ready ? '觉醒' : '查看觉醒材料',
    title: '查看觉醒材料并确认扣除库存', icon: ready ? 'up' : 'alert',
  })
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

async function openEditor(existing, catalog = operator, stubs = {}, options = {}) {
  navigation.query = { tab: 'catalog' }
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [catalog] })
  operatorApi.getOperatorCurrent.mockResolvedValue(existing ? [{ entries: { op: existing } }] : [])
  const wrapper = renderPage(options, stubs)
  await flushPromises()
  await wrapper.get('.slot .edit-icon-btn').trigger('click')
  await flushPromises()
  await vi.dynamicImportSettled()
  expect(wrapper.find('.agent-editor').exists()).toBe(true)
  return wrapper
}

it('密探重置入口绑定已保存账号；编辑有草稿时阻止重置且不丢弃草稿', async () => {
  const wrapper = await openEditor({ level: 40, elite: 2, star_level: 1 }, operator, { OperatorResetDialog: { props: ['accountId', 'accountName', 'entry', 'currentGrowth'], template: '<div data-test="reset-dialog">{{accountId}} {{accountName}} {{entry.name}} {{currentGrowth.level}}级 / 修为+{{currentGrowth.elite}}</div>' } })
  const button = wrapper.findAll('button').find(item => item.text() === '鞭子重置 / 记录')
  await wrapper.get('.level-grid input[aria-label=等级]').setValue('41')
  expect(button.attributes('disabled')).toBeDefined()
  await button.trigger('click')
  expect(wrapper.find('[data-test="reset-dialog"]').exists()).toBe(false)
  expect(wrapper.get('.level-grid input[aria-label=等级]').element.value).toBe('41')
  await wrapper.get('.level-grid input[aria-label=等级]').setValue('40')
  await button.trigger('click'); await flushPromises()
  expect(wrapper.get('[data-test="reset-dialog"]').text()).toContain('acc 测试账号 测试密探')
  expect(wrapper.get('[data-test="reset-dialog"]').text()).toContain('40级 / 修为+2')
  activeAccount.id = 'other'; await flushPromises()
  expect(wrapper.find('[data-test="reset-dialog"]').exists()).toBe(false)
})
async function openCardStarEditor(existing, catalog = { ...operator, rarity: 4 }) {
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [catalog] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: existing } }])
  const wrapper = renderPage()
  await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  await wrapper.get('.ledger-huaji-value').trigger('click')
  return wrapper
}
const growthValues = wrapper => wrapper.findAll('.level-grid input[type="number"]').map(input => input.element.value)
async function pickStar(wrapper, label) {
  const owned = wrapper.get('.own-switch input')
  if (label === '未拥有') return owned.setValue(false)
  if (!owned.element.checked) await owned.setValue(true)
  await wrapper.findAll('.seg-star button').find(button => button.text() === label).trigger('click')
}

it.each([true, false])('连续打开不同密探时旧请求不清空最新编辑器（旧请求先返回：%s）', async olderFirst => {
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [operator, { ...operator, id: 'other', name: '另一密探' }] })
  const wrapper = renderPage()
  await flushPromises()
  let resolveFirst, resolveSecond
  getCurrentStarState.mockReturnValueOnce(new Promise(resolve => { resolveFirst = resolve }))
  getCurrentStarState.mockReturnValueOnce(new Promise(resolve => { resolveSecond = resolve }))
  await wrapper.get('[aria-label="录入测试密探"]').trigger('click')
  expect(wrapper.get('[aria-label="录入测试密探"]').element.disabled).toBe(true)
  expect(new DOMWrapper(document.body).findAll('[role=status]').some(item => item.text().includes('正在读取密探编辑资料'))).toBe(true)
  await wrapper.get('[aria-label="录入另一密探"]').trigger('click')
  if (olderFirst) { resolveFirst({ generation: 0, entries: [] }); await flushPromises() }
  resolveSecond({ generation: 0, entries: [] })
  await flushPromises()
  if (!olderFirst) { resolveFirst({ generation: 0, entries: [] }); await flushPromises() }
  expect(wrapper.find('.page-operator').exists()).toBe(true)
  expect(wrapper.get('.agent-editor h2').text()).toContain('另一密探')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each(['account', 'unmount'])('打开编辑期间%s后迟到响应不再打开编辑器', async change => {
  operatorApi.listOperatorAccounts.mockResolvedValue([{ id: 'acc', name: '账号A', game: '如鸢' }, { id: 'other', name: '账号B', game: '如鸢' }])
  const wrapper = renderPage(); await flushPromises()
  let resolveRead
  getCurrentStarState.mockReturnValueOnce(new Promise(resolve => { resolveRead = resolve }))
  await wrapper.get('[aria-label="录入测试密探"]').trigger('click')
  if (change === 'account') { activeAccount.id = 'other'; await flushPromises() }
  else wrapper.unmount()
  resolveRead({ generation: 0, entries: [] }); await flushPromises()
  expect(wrapper.find('.agent-editor').exists()).toBe(false)
  if (change === 'account') expect(new DOMWrapper(document.body).find('.editor-open-toast').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('星石读取失败仍能改等级，保存养成时跳过星石并提示未改动', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  getCurrentStarState.mockResolvedValue({ generation: 0, entries: [{ instance_id: 'old', kind: 'main', name: '天府', level: 10 }] })
  getCurrentStarLoadout.mockResolvedValue({ generation: 0, revision: 2, loadouts: { op: { main1: 'old' } } })
  const wrapper = await openEditor({ level: 50, elite: 7, star_level: 7, revision: 2 })
  await wrapper.get('.btn-cancel').trigger('click'); await flushPromises()
  getCurrentStarState.mockRejectedValueOnce(new Error('读取失败'))
  await wrapper.get('.slot .edit-icon-btn').trigger('click'); await flushPromises()
  expect(wrapper.get('.agent-editor #operator-editor-stars [role="status"]').text()).toBe('星石读取失败')
  expect(new DOMWrapper(document.body).find('.editor-open-toast').exists()).toBe(false)
  await wrapper.get('.level-grid input[type="number"]').setValue('60')
  await vi.advanceTimersByTimeAsync(300)
  expect(operatorApi.previewOperatorPanel.mock.lastCall[0]).not.toHaveProperty('loadout')
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ level: 60, elite: 7, star_level: 7, revision: 3 })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).toMatchObject({ level: 60, expected_revision: 2 })
  expect(patchCurrentStarState).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
  expect(wrapper.get('.foot-status').text()).toContain('养成已保存，星石未读取，本次未改动星石')
})

it('星石版本不一致后原位重试，保留等级草稿并能保存突破和装配', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 50, elite: 7, star_level: 7, revision: 2 } } }])
  const wrapper = renderPage({ attachTo: document.body }, { StarLoadoutEditor: false })
  await flushPromises()
  getCurrentStarLoadout.mockResolvedValue({ generation: 3, revision: 4, loadouts: {} })
  await wrapper.get('.slot .edit-icon-btn').trigger('click'); await flushPromises()
  await vi.dynamicImportSettled()
  const stars = wrapper.get('#operator-editor-stars')
  expect(stars.get('.slot-hit').isVisible()).toBe(false)
  await wrapper.get('.level-grid input[type="number"]').setValue('60')
  const read = deferred()
  getCurrentStarState.mockReturnValueOnce(read.promise)
  await stars.get('.star-read-status button').trigger('click')
  expect(stars.get('[role="status"]').text()).toBe('正在读取星石…')
  expect(wrapper.get('.btn-save').element.disabled).toBe(true)
  const stone = { instance_id: 'stone-a', kind: 'main', name: '天府', quality: 'orange', level: 10 }
  const state = { account_id: 'acc', generation: 3, revision: 5, inventory: [stone] }
  read.resolve(state); await flushPromises()
  expect(stars.find('.star-read-status').exists()).toBe(false)
  expect(growthValues(wrapper)).toEqual(['60', '7'])
  expect(stars.get('.slot-hit').isVisible()).toBe(true)
  await stars.get('.slot-hit').trigger('click')
  const picker = new DOMWrapper(document.body).get('.sheet')
  await picker.get('.cand').trigger('click')
  await picker.get('.picker-head button').trigger('click')
  await stars.get('.bt-badge').trigger('click')
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ level: 60, elite: 7, star_level: 7, revision: 3 })
  patchCurrentStarState.mockResolvedValueOnce({ state: { ...state, revision: 6, inventory: [{ ...stone, breakthrough_stage: 1 }] } })
  putCurrentStarLoadout.mockResolvedValueOnce({ generation: 3, revision: 5, loadouts: { op: { main1: 'stone-a' } } })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(patchCurrentStarState).toHaveBeenCalledWith('acc', expect.objectContaining({
    expected_generation: 3, expected_revision: 5, inventory: [expect.objectContaining({ instance_id: 'stone-a', breakthrough_stage: 1 })],
  }))
  expect(putCurrentStarLoadout).toHaveBeenCalledWith('acc', expect.objectContaining({
    expected_generation: 3, expected_revision: 4, loadouts: { op: expect.objectContaining({ main1: 'stone-a' }) },
  }))
  expect(wrapper.get('.foot-status').text()).toBe('养成资料已保存')
})

it('编辑等级时保留修为，最终有效等级提交后才校正，清空不当作零', async () => {
  const wrapper = await openEditor({ level: 100, elite: 17, starLevel: 1 })
  const level = wrapper.findAll('.level-grid input[type="number"]')[0]
  level.element.value = ''; await level.trigger('input')
  expect(growthValues(wrapper)).toEqual(['', '17'])
  level.element.value = '9'; await level.trigger('input')
  expect(growthValues(wrapper)).toEqual(['9', '17'])
  level.element.value = '90'; await level.trigger('input')
  expect(growthValues(wrapper)).toEqual(['90', '17'])
  await level.trigger('change')
  expect(growthValues(wrapper)).toEqual(['90', '15'])
  expect(wrapper.get('.level-grid input[aria-label=修为]').attributes('max')).toBe('15')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('奇闻单项拉满只填选中字段，缺上限不可用，取消不写云端', async () => {
  const wrapper = await openEditor({ level: 90, elite: 15, starLevel: 1,
    combat_stats: { oddities: { attack: { current: 12 }, hp: { current: 34 }, special: { current: 1.2 } } },
  }, { ...operator, oddity_schema: { attack: { max: 300 }, hp: { max: 1560 }, special: { max: null } } })
  const fields = wrapper.findAll('.odd-row')
  await fields[0].get('button').trigger('click')
  expect(fields.map(field => field.get('input').element.value)).toEqual(['300', '34', '1.2'])
  expect(fields[2].get('button').element.disabled).toBe(true)
  expect(growthValues(wrapper)).toEqual(['90', '15'])
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  dialog.confirm.mockResolvedValueOnce(true)
  await wrapper.get('.btn-cancel').trigger('click'); await flushPromises()
  expect(wrapper.find('.agent-editor').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('第三项奇闻单项拉满保留小数并沿用原保存接口', async () => {
  const wrapper = await openEditor({ level: 90, elite: 15, starLevel: 1 }, { ...operator,
    oddity_schema: { attack: { max: 300 }, hp: { max: 1560 }, special: { name: '增伤值', max: 5.5 } },
  })
  await wrapper.get('[aria-label="增伤值拉满"]').trigger('click')
  expect(wrapper.get('[data-oddity-key="special"]').element.value).toBe('5.5')
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ level: 90, elite: 15, star_level: 1, revision: 2 })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledWith(expect.objectContaining({ patch: expect.objectContaining({
    combat_stats: expect.objectContaining({ oddities: { attack: { current: 0 }, hp: { current: 0 }, special: { current: 5.5 } } }),
  }) }))
})

it('面板来源默认保留过期手填，切换和养成变动均不删除原值', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  operatorApi.previewOperatorPanel.mockResolvedValue({ status: 'calculated', attack: 1000, hp: 2000 })
  operatorApi.getCurrentOperatorPanels.mockResolvedValue({ op: { status: 'calculated', attack: 1000, hp: 2000 } })
  const stored = { manual_attack: 9000, manual_hp: 30000, observed_status: 'stale' }
  const wrapper = await openEditor({ level: 50, elite: 7, star_level: 7, revision: 2, combat_stats: stored })
  await vi.advanceTimersByTimeAsync(300); await flushPromises()
  const source = wrapper.findAll('.source-menu button')
  expect(source[0].attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('.stat-live').text()).toContain('9,000')
  expect(wrapper.get('.source-menu').text()).toContain('自动 1,000')
  await source[2].trigger('click')
  expect(wrapper.get('.stat-live').text()).toContain('攻击力 1,000')
  await wrapper.findAll('.level-grid input[type="number"]')[0].setValue('51')
  expect(source[2].attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('.stat-live').text()).toContain('9,000')
  await vi.advanceTimersByTimeAsync(300); await flushPromises()
  expect(wrapper.get('.stat-live').text()).toContain('攻击力 1,000')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats).toMatchObject({
    manual_attack: 9000, manual_hp: 30000, display_mode: { attack: 'auto', hp: 'auto' }
  })
  await source[0].trigger('click')
  expect(wrapper.get('.stat-live').text()).toContain('9,000')
  await source[1].trigger('click')
  operatorApi.patchOperatorCurrent.mockImplementationOnce(async ({ patch }) => ({ ...patch, revision: 3 }))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  await vi.advanceTimersByTimeAsync(850); await flushPromises()
  expect(wrapper.find('.agent-editor').exists()).toBe(false)
  await wrapper.get('.slot .edit-icon-btn').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.source-menu button')[1].attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('.stat-live').text()).toContain('9,000')
})

it('账号关闭补全保留缺失值，单密探显式自动仍可用且不伪造手填', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  operatorApi.listOperatorAccounts.mockResolvedValue([{ id: 'acc', name: 'test', game: '如鸢', operator_panel_auto_fill: false }])
  operatorApi.previewOperatorPanel.mockResolvedValue({ status: 'calculated', attack: 1000, hp: 2000 })
  const wrapper = await openEditor({ level: 50, elite: 7, star_level: 7, revision: 2, combat_stats: { manual_hp: 30000 } })
  await vi.advanceTimersByTimeAsync(300); await flushPromises()
  expect(wrapper.get('.stat-live').text()).toContain('攻击力 —，生命力 30,000')
  await wrapper.findAll('.source-menu button')[2].trigger('click')
  expect(wrapper.get('.stat-live').text()).toContain('攻击力 1,000，生命力 2,000')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats).toMatchObject({
    manual_attack: null, manual_hp: 30000, display_mode: { attack: 'auto', hp: 'auto' }
  })
})

it('账号自动补全失败保持原设置，成功仅保存账号偏好', async () => {
  const wrapper = renderPage(); await flushPromises()
  const toggle = wrapper.get('[aria-label="当前账号自动补全面板"]')
  expect(toggle.attributes('aria-checked')).toBe('true')
  updateAccount.mockRejectedValueOnce(new Error('synthetic preference failure'))
  await toggle.trigger('click'); await flushPromises()
  expect(toggle.attributes('aria-checked')).toBe('true')
  expect(wrapper.get('.panel-preference-notice').attributes('role')).toBe('alert')
  updateAccount.mockResolvedValueOnce({ id: 'acc', name: 'test', game: '如鸢', operator_panel_auto_fill: false })
  await toggle.trigger('click'); await flushPromises()
  expect(updateAccount).toHaveBeenLastCalledWith('acc', { operator_panel_auto_fill: false })
  expect(toggle.attributes('aria-checked')).toBe('false')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
})

it('账号偏好保存中切换账号，迟到响应不改变新账号的设置', async () => {
  operatorApi.listOperatorAccounts.mockResolvedValue([
    { id: 'acc', name: 'A', game: '如鸢' }, { id: 'other', name: 'B', game: '如鸢' }
  ])
  const wrapper = renderPage(); await flushPromises()
  let resolve
  updateAccount.mockImplementationOnce(() => new Promise(done => { resolve = done }))
  await wrapper.get('[aria-label="当前账号自动补全面板"]').trigger('click')
  activeAccount.id = 'other'; await flushPromises()
  resolve({ id: 'acc', name: 'A', game: '如鸢', operator_panel_auto_fill: false }); await flushPromises()
  expect(wrapper.get('[aria-label="当前账号自动补全面板"]').attributes('aria-checked')).toBe('true')
  expect(wrapper.find('.panel-preference-notice').exists()).toBe(false)
  expect(updateAccount).toHaveBeenCalledTimes(1)
})

it.each([null, 'auto'])('卡片遵循手填优先，保存不伪造手填或丢失另一项偏好：hp=%s', async hpMode => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  operatorApi.getCurrentOperatorPanels.mockResolvedValue({ op: { status: 'calculated', attack: 1000, hp: 2000 } })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: {
    level: 50, elite: 7, star_level: 7, revision: 2,
    combat_stats: { observed_attack: 123, manual_attack: 9000, manual_hp: null, observed_status: 'stale', display_mode: { attack: null, hp: hpMode } }
  } } }])
  const wrapper = renderPage(); await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  await vi.advanceTimersByTimeAsync(300); await flushPromises()
  expect(wrapper.get('input[aria-label="测试密探攻击力"]').element.value).toBe('9,000')
  expect(wrapper.get('input[aria-label="测试密探生命力"]').element.value).toBe('2,000')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  await wrapper.get('input[aria-label="测试密探攻击力"]').setValue('9500')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.agent-ledger-card .ledger-card-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats).toMatchObject({
    manual_attack: 9500, manual_hp: null, display_mode: { attack: 'manual', hp: hpMode }
  })
  expect(wrapper.get('input[aria-label="测试密探攻击力"]').element.value).toBe('9,500')
})

it('底栏按真实草稿和保存结果反馈，失败保留输入，保存后再改不沿用成功提示', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  const wrapper = await openEditor({ level: 50, elite: 7, star_level: 7, revision: 2 })
  const status = () => wrapper.get('.foot-status').text()
  const level = wrapper.findAll('.level-grid input[type="number"]')[0]
  expect(status()).toBe('已与云端同步')
  expect(wrapper.get('.btn-save').element.disabled).toBe(true)
  await level.setValue('60')
  expect(status()).toContain('有改动，未保存')
  expect(wrapper.get('.btn-save').element.disabled).toBe(false)
  await level.setValue('50')
  expect(status()).toBe('已与云端同步')
  expect(wrapper.get('.btn-save').element.disabled).toBe(true)
  await level.setValue('60')
  let rejectSave
  operatorApi.patchOperatorCurrent.mockImplementationOnce(() => new Promise((_, reject) => { rejectSave = reject }))
  await wrapper.get('.btn-save').trigger('click')
  expect(status()).toBe('保存中…')
  rejectSave(new Error('synthetic save failure'))
  await flushPromises()
  expect(status()).toContain('保存失败')
  expect(level.element.value).toBe('60')
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ level: 60, elite: 7, star_level: 7, revision: 3 })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(status()).toBe('养成资料已保存')
  expect(wrapper.get('.btn-save').element.disabled).toBe(true)
  await level.setValue('61')
  expect(status()).toContain('有改动，未保存')
  expect(wrapper.get('.btn-save').element.disabled).toBe(false)
  wrapper.unmount()
  vi.clearAllTimers()
})

it('编辑分区导航保留两套命盘、养成和星石草稿，统一交给原保存流程', async () => {
  getCurrentStarState.mockResolvedValue({ generation: 0, entries: [{ instance_id: 'stone-a', kind: 'main', name: '天府', level: 10 }] })
  const wrapper = await openEditor({ level: 50, elite: 7, star_level: 7, revision: 2 }, {
    ...operator, rarity: 4, discs: [{ ot_name: '测试命盘甲', color: '金' }, { ot_name: '测试命盘乙', color: '紫' }],
  }, { StarLoadoutEditor: false }, { attachTo: document.body })
  expect(wrapper.get('#operator-editor-level').isVisible()).toBe(true)
  const starEditor = wrapper.getComponent({ name: 'StarLoadoutEditor' })
  const initialStarEditor = starEditor.vm.$
  await wrapper.findAll('.level-grid input[type="number"]')[0].setValue('60')
  await wrapper.get('[aria-controls="operator-editor-discs"]').trigger('click')
  expect(document.activeElement).toBe(wrapper.get('#operator-editor-discs').element)
  const rename = async name => {
    await wrapper.get('[aria-label="改组合名"]').trigger('click')
    await wrapper.get('.combo-rename input').setValue(name)
    await wrapper.get('.combo-rename .strong').trigger('click')
  }
  await wrapper.findAll('.editor-disc')[0].trigger('click')
  expect(wrapper.get('.combo-name').text()).toContain('测试命盘甲')
  await rename('命盘一草稿')
  await wrapper.get('#disc-loadout-tab-1').trigger('click')
  expect(wrapper.findAll('.editor-disc.on')).toHaveLength(0)
  await wrapper.findAll('.editor-disc')[1].trigger('click')
  expect(wrapper.get('.editor-disc.on b').text()).toBe('测试命盘乙')
  await rename('命盘二草稿')
  await wrapper.get('[aria-controls="operator-editor-stars"]').trigger('click')
  expect(wrapper.get('#operator-editor-stars').isVisible()).toBe(true)
  expect(document.activeElement).toBe(wrapper.get('#operator-editor-stars').element)
  await starEditor.get('.slot-hit').trigger('click')
  const picker = new DOMWrapper(document.body).get('.sheet')
  await picker.get('[aria-label="搜索星石名称"]').setValue('天府')
  await picker.get('.cand').trigger('click')
  await picker.get('.picker-head button').trigger('click')
  await wrapper.get('[aria-controls="operator-editor-level"]').trigger('click')
  await wrapper.get('[aria-controls="operator-editor-discs"]').trigger('click')
  await wrapper.get('#disc-loadout-tab-0').trigger('click')
  expect(wrapper.get('.combo-name').text()).toContain('命盘一草稿')
  expect(wrapper.findAll('.editor-disc').map(button => button.classes('on'))).toEqual([true, false])
  expect(growthValues(wrapper)).toEqual(['60', '7'])
  expect(wrapper.getComponent({ name: 'StarLoadoutEditor' }).vm.$).toBe(initialStarEditor)
  expect(starEditor.props('draftLoadouts').op.main1).toBe('stone-a')
  expect(starEditor.get('.slot-hit').attributes('aria-label')).toContain('天府')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ level: 60, elite: 7, star_level: 7, revision: 3 })
  putCurrentStarLoadout.mockResolvedValueOnce({ generation: 0, revision: 1, loadouts: { op: { main1: 'stone-a' } } })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch
  expect(patch).toMatchObject({ level: 60, elite: 7, expected_revision: 2 })
  expect(patch.disc_loadouts.map(loadout => ({ name: loadout.name, discs: loadout.discs.map(disc => disc.ot_name) }))).toEqual([
    { name: '命盘一草稿', discs: ['测试命盘甲'] }, { name: '命盘二草稿', discs: ['测试命盘乙'] },
  ])
  expect(putCurrentStarLoadout).toHaveBeenCalledWith('acc', expect.objectContaining({ loadouts: expect.objectContaining({ op: expect.objectContaining({ main1: 'stone-a' }) }) }))
})

it.each([
  ['旧星级与单套命盘', { star_level: 19, discs: [{ ot_name: '测试命盘甲' }] }, [['测试命盘甲'], []]],
  ['独立化极与两套命盘', { huaji: { owned: true, stage: 19, awakened: false }, disc_loadouts: [
    { id: 'disc_1', discs: [{ ot_name: '测试命盘甲' }, { ot_name: '测试命盘乙' }] },
    { id: 'disc_2', discs: [{ ot_name: '测试命盘丙' }] },
  ] }, [['测试命盘甲', '测试命盘乙'], ['测试命盘丙']]],
])('养成清单先于档案加载时不缓存空草稿，图鉴保留%s', async (_, growth, expectedDiscs) => {
  navigation.query = { tab: 'tracking' }
  let resolveCurrent
  const pending = new Promise(resolve => { resolveCurrent = resolve })
  operatorApi.getOperatorCurrent.mockReturnValue(pending)
  operatorApi.getOperatorGrowthTargets.mockResolvedValue({ items: [] })
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [],
      targets: { op: { level: 100, elite: 17, star_level: 19 } } }],
  })
  plannerApi.getStaminaSchedule.mockResolvedValue({
    schema_version: 1, rules_version: PLANNER_RULES.version, account_id: 'acc', revision: 0,
  })
  listRecords.mockResolvedValue({ items: [] })
  const wrapper = renderPage({}, { OperatorGrowthTracker: false, PlannerExactOptimizer: true })
  await vi.dynamicImportSettled()
  await flushPromises()
  expect(wrapper.get('.growth-current-star').text()).toBe('—')
  const pendingRemark = wrapper.get('.growth-card-remark textarea')
  expect(pendingRemark.element.disabled).toBe(true)
  expect(wrapper.get('.growth-card-remark .ledger-card-cancel').element.disabled).toBe(true)
  // Even a synthetic input must not create a draft from the placeholder row.
  pendingRemark.element.value = '加载前输入'
  pendingRemark.element.dispatchEvent(new Event('input', { bubbles: true }))
  await flushPromises()
  expect(wrapper.get('.growth-card-remark .ledger-card-save').element.disabled).toBe(true)

  resolveCurrent([{ entries: { op: { level: 50, elite: 7, ...growth } } }])
  await flushPromises()
  expect(wrapper.get('.growth-card-remark textarea').element.disabled).toBe(false)
  expect(wrapper.get('.growth-card-remark textarea').element.value).toBe('')
  expect(wrapper.get('.growth-current-star').text()).toBe('4 星 · 0 节点')
  await wrapper.get('#operator-tab-current').trigger('click')
  await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').attributes('aria-label')).toBe('化极：4 星 · 0 节点')
  expect(wrapper.get('.ledger-huaji-value').text()).not.toContain('未拥有')
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('50')
  expect(wrapper.get('input[aria-label="修为"]').element.value).toBe('7')
  for (const [index, label] of ['一', '二'].entries()) {
    expect(wrapper.get('[aria-label="编辑命盘' + label + '"]').findAll('.disc-term').map(disc => disc.text())).toEqual(expectedDiscs[index])
  }
  expect(wrapper.find('.agent-ledger-card .ledger-card-save').exists()).toBe(false)
  expect(wrapper.get('.growth-card-remark .ledger-card-save').element.disabled).toBe(true)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(operatorApi.putOperatorGrowthTarget).not.toHaveBeenCalled()
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
})

async function renderTrackingRemark(note = '原备注') {
  navigation.query = { tab: 'tracking' }
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 100, elite: 17, star_level: 25, huaji: { owned: true, stage: 25, awakened: true } } } }])
  operatorApi.getOperatorAnnotations.mockResolvedValue({ items: [{ operator_id: 'op', revision: 7, growth_state: 'active', note }] })
  operatorApi.getOperatorGrowthTargets.mockResolvedValue({ items: [] })
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ schema_version: 1, account_id: account, revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [], targets: { op: { level: 100, elite: 17, huaji: { owned: true, stage: 25, awakened: true } } } }] }))
  plannerApi.getStaminaSchedule.mockResolvedValue({ schema_version: 1, rules_version: PLANNER_RULES.version, account_id: 'acc', revision: 0 })
  listRecords.mockResolvedValue({ items: [] })
  const wrapper = renderPage({ attachTo: document.body }, { OperatorGrowthTracker: false, PlannerExactOptimizer: true })
  await vi.dynamicImportSettled(); await flushPromises()
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click')
  await wrapper.get('.growth-details-toggle').trigger('click'); await flushPromises()
  return wrapper
}

it('规划备注默认收起，取消恢复原文与焦点，切换宽度保留编辑节点', async () => {
  const viewport = installViewport(1440)
  const wrapper = await renderTrackingRemark()
  const editor = wrapper.get('.growth-remark-editor')
  const summary = editor.get('summary')
  expect(editor.element.open).toBe(false)
  expect(summary.text()).toBe('原备注')
  await summary.trigger('click'); await flushPromises()
  const input = editor.get('textarea')
  expect(editor.element.open).toBe(true)
  await input.setValue('未保存的备注')
  const outerToggle = wrapper.get('.growth-details-toggle')
  await outerToggle.trigger('click')
  expect(wrapper.get('.growth-row-detail').isVisible()).toBe(false)
  expect(outerToggle.attributes('aria-label')).toBe('测试密探详情与编辑，备注未保存')
  await outerToggle.trigger('click')
  expect(editor.get('textarea').element).toBe(input.element)
  expect(input.element.value).toBe('未保存的备注')
  expect(wrapper.find('.tracker-remove').exists()).toBe(false)
  await summary.trigger('click'); await flushPromises()
  expect(editor.element.open).toBe(false)
  expect(summary.text()).toBe('备注未保存')
  await summary.trigger('click'); await flushPromises()
  expect(input.element.value).toBe('未保存的备注')
  viewport.resize(390); await flushPromises()
  expect(editor.get('textarea').element).toBe(input.element)
  expect(input.element.value).toBe('未保存的备注')
  await editor.get('.ledger-card-cancel').trigger('click'); await flushPromises()
  expect(editor.element.open).toBe(false)
  expect(summary.text()).toBe('原备注')
  expect(input.element.value).toBe('原备注')
  expect(document.activeElement).toBe(summary.element)
  expect(operatorApi.putOperatorAnnotation).not.toHaveBeenCalled()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('规划备注保存仅提交当前账号标注，成功收起并回到入口', async () => {
  operatorApi.putOperatorAnnotation.mockResolvedValueOnce({ operator_id: 'op', revision: 8, growth_state: 'active', note: '新备注' })
  const wrapper = await renderTrackingRemark('')
  const editor = wrapper.get('.growth-remark-editor')
  expect(editor.get('summary').text()).toBe('添加备注')
  await editor.get('summary').trigger('click'); await flushPromises()
  expect(editor.get('.ledger-card-save').element.disabled).toBe(true)
  await editor.get('textarea').setValue('新备注')
  await editor.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(operatorApi.putOperatorAnnotation).toHaveBeenCalledExactlyOnceWith({ accountId: 'acc', operatorId: 'op', annotation: { note: '新备注', expected_revision: 7 } })
  expect(editor.element.open).toBe(false)
  expect(editor.get('summary').text()).toBe('新备注')
  expect(wrapper.get('.growth-remark-notice').text()).toBe('已保存')
  expect(document.activeElement).toBe(editor.get('summary').element)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('规划备注失败保留输入且可重试', async () => {
  operatorApi.putOperatorAnnotation.mockRejectedValueOnce(new Error('备注保存失败')).mockResolvedValueOnce({ operator_id: 'op', revision: 8, note: '保留草稿' })
  const wrapper = await renderTrackingRemark()
  const editor = wrapper.get('.growth-remark-editor')
  await editor.get('summary').trigger('click'); await flushPromises()
  await editor.get('textarea').setValue('保留草稿')
  await editor.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(editor.element.open).toBe(true)
  expect(editor.get('textarea').element.value).toBe('保留草稿')
  expect(wrapper.get('.growth-remark-error').text()).toContain('备注保存失败')
  await editor.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(operatorApi.putOperatorAnnotation).toHaveBeenCalledTimes(2)
  expect(editor.element.open).toBe(false)
  expect(editor.get('summary').text()).toBe('保留草稿')
})

it('规划备注保存中禁止关闭，切账号后迟到响应不回填或抢焦点', async () => {
  const task = deferred()
  operatorApi.putOperatorAnnotation.mockReturnValueOnce(task.promise)
  const wrapper = await renderTrackingRemark()
  const editor = wrapper.get('.growth-remark-editor')
  await editor.get('summary').trigger('click'); await flushPromises()
  await editor.get('textarea').setValue('旧账号草稿')
  await editor.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(editor.get('.ledger-card-save').element.disabled).toBe(true)
  await editor.get('summary').trigger('click')
  expect(editor.element.open).toBe(true)
  expect(wrapper.get('.growth-details-toggle').element.disabled).toBe(true)
  await wrapper.get('.growth-details-toggle').trigger('click')
  expect(wrapper.get('.growth-row-detail').isVisible()).toBe(true)
  activeAccount.id = 'other'; await flushPromises()
  const focused = document.activeElement
  expect(editor.element.isConnected).toBe(false)
  task.resolve({ operator_id: 'op', revision: 8, note: '旧账号草稿' }); await flushPromises()
  expect(wrapper.get('#operator-panel-tracking').text()).not.toContain('旧账号草稿')
  expect(document.activeElement).toBe(focused)
  expect(operatorApi.putOperatorAnnotation).toHaveBeenCalledTimes(1)
  expect(operatorApi.putOperatorAnnotation.mock.lastCall[0].accountId).toBe('acc')
})

function deferred() {
  let resolve
  const promise = new Promise(done => { resolve = done })
  return { promise, resolve }
}

async function openTrackingLedger(current) {
  navigation.query = { tab: 'tracking' }
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: current } }])
  const wrapper = renderPage()
  await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click')
  await flushPromises()
  return wrapper
}

async function refreshFromTracker(wrapper) {
  wrapper.getComponent({ name: 'OperatorGrowthTracker' }).vm.$emit('refresh-operators')
  await flushPromises()
}

const snapshotCurrent = () => ({
  level: 50, elite: 7, revision: 3, huaji: { owned: true, stage: 19, awakened: false },
  discs: [{ ot_name: '旧命盘' }], combat_stats: { manual_attack: 111, manual_hp: 1111 },
})
const refreshedCurrent = () => ({
  level: 55, elite: 8, revision: 4, huaji: { owned: true, stage: 20, awakened: false },
  disc_loadouts: [
    { id: 'disc_1', discs: [{ ot_name: '新命盘甲' }] },
    { id: 'disc_2', discs: [{ ot_name: '新命盘乙' }] },
  ], combat_stats: { manual_attack: 222, manual_hp: 2222 },
})

it('清单触发全量刷新时，干净草稿采用最新独立化极、双命盘与手动面板', async () => {
  const wrapper = await openTrackingLedger(snapshotCurrent())
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('50')
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: refreshedCurrent() } }])
  await refreshFromTracker(wrapper)
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('55')
  expect(wrapper.get('input[aria-label="修为"]').element.value).toBe('8')
  expect(wrapper.get('.ledger-huaji-value').attributes('aria-label')).toBe('化极：4 星 · 1 节点')
  expect(wrapper.get('[aria-label="编辑命盘一"] .disc-term').text()).toBe('新命盘甲')
  expect(wrapper.get('[aria-label="编辑命盘二"] .disc-term').text()).toBe('新命盘乙')
  expect(wrapper.get('input[aria-label="测试密探攻击力"]').element.value).toBe('222')
  expect(wrapper.get('input[aria-label="测试密探生命力"]').element.value).toBe('2,222')
  expect(wrapper.find('.agent-ledger-card .ledger-card-save').exists()).toBe(false)
  await wrapper.get('input[aria-label="等级"]').setValue('56')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic failure'))
  await wrapper.get('.agent-ledger-card .ledger-card-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).toMatchObject({
    expected_revision: 4, level: 56, elite: 8,
    disc_loadouts: [{ discs: [{ ot_name: '新命盘甲' }] }, { discs: [{ ot_name: '新命盘乙' }] }],
    combat_stats: { manual_attack: 222, manual_hp: 2222 },
  })
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats).not.toHaveProperty('observed_inputs')
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats).not.toHaveProperty('combat_input_signature')
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).not.toHaveProperty('huaji')
})

it('全量刷新保留真正未保存编辑，并用编辑开始时的 revision 防止旧字段覆盖新档案', async () => {
  const wrapper = await openTrackingLedger(snapshotCurrent())
  await wrapper.get('input[aria-label="等级"]').setValue('60')
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: refreshedCurrent() } }])
  await refreshFromTracker(wrapper)
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('60')
  expect(wrapper.get('[aria-label="编辑命盘一"] .disc-term').text()).toBe('旧命盘')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('档案版本已更新'))
  await wrapper.get('.agent-ledger-card .ledger-card-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).toMatchObject({ expected_revision: 3, level: 60 })
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('60')
  expect(wrapper.find('.agent-ledger-card .ledger-card-save').exists()).toBe(true)
  await wrapper.get('.agent-ledger-card .ledger-card-cancel').trigger('click')
  await flushPromises()
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('55')
  expect(wrapper.get('[aria-label="编辑命盘一"] .disc-term').text()).toBe('新命盘甲')
  expect(wrapper.find('.agent-ledger-card .ledger-card-save').exists()).toBe(false)
})

it('档案删除后重新出现时不复用之前的编辑草稿或面板', async () => {
  const wrapper = await openTrackingLedger(snapshotCurrent())
  await wrapper.get('input[aria-label="等级"]').setValue('60')
  operatorApi.getOperatorCurrent.mockResolvedValue([])
  await refreshFromTracker(wrapper)
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: refreshedCurrent() } }])
  await refreshFromTracker(wrapper)
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('55')
  expect(wrapper.get('input[aria-label="测试密探攻击力"]').element.value).toBe('222')
  expect(wrapper.find('.agent-ledger-card .ledger-card-save').exists()).toBe(false)
})

it.each([false, true])('化极 SSE 同步独立 huaji 且保留未保存编辑与版本保护：dirty=%s', async dirty => {
  const wrapper = await openTrackingLedger(snapshotCurrent())
  if (dirty) await wrapper.get('input[aria-label="等级"]').setValue('60')
  const event = { event: 'operator-upgrade', data: { account_id: 'acc', transaction_id: 'huaji-tx',
    operator_id: 'op', dimension: 'huaji', from: 19, to: 20, operator_revision: 4 } }
  const handler = subscribeAccountEvents.mock.calls.at(-1)[0]
  handler(event)
  await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').attributes('aria-label')).toBe(dirty ? '化极：4 星 · 0 节点' : '化极：4 星 · 1 节点')
  const current = wrapper.getComponent({ name: 'OperatorGrowthTracker' }).props('currentEntries')[0]
  expect(current).toMatchObject({ starLevel: 20, revision: 4, huaji: { owned: true, stage: 20, awakened: false } })
  handler(event)
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  if (!dirty) await wrapper.get('input[aria-label="等级"]').setValue('51')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic failure'))
  await wrapper.get('.agent-ledger-card .ledger-card-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.expected_revision).toBe(dirty ? 3 : 4)
})

it.each(['快照', '装配'])('较早星石快照迟到时不能覆盖较新的%s结果或关闭编辑器', async kind => {
  const wrapper = await openTrackingLedger(snapshotCurrent())
  const oldState = deferred()
  const oldLoadout = deferred()
  getCurrentStarState.mockReturnValueOnce(oldState.promise)
  getCurrentStarLoadout.mockReturnValueOnce(oldLoadout.promise)
  await refreshFromTracker(wrapper)
  expect(wrapper.get('.agent-ledger-card').isVisible()).toBe(true)
  const stone = { instance_id: 'new-stone', kind: 'main', name: '新星石', level: 10, quality: 'orange', breakthrough_stage: 1 }
  getCurrentStarState.mockResolvedValue({ generation: 2, entries: [stone] })
  getCurrentStarLoadout.mockResolvedValue({ generation: 2, revision: 5, loadouts: { op: { main1: 'new-stone' } } })
  if (kind === '装配') {
    await wrapper.get('.ledger-stones .stone-slot').trigger('click')
    await flushPromises()
  } else await refreshFromTracker(wrapper)
  const modal = wrapper.getComponent({ name: 'StarLoadoutModal' })
  expect(modal.props('open')).toBe(kind === '装配')
  expect(wrapper.get('.ledger-stones .stone-slot').text()).toContain('新星石')
  oldState.resolve({ generation: 1, entries: [{ ...stone, breakthrough_stage: null }] })
  oldLoadout.resolve({ generation: 1, revision: 0, loadouts: {} })
  await flushPromises()
  expect(modal.props('open')).toBe(kind === '装配')
  expect(modal.props('inventoryEntries')).toEqual([stone])
  expect(modal.props('draftLoadouts').op.main1).toBe('new-stone')
  expect(wrapper.get('.ledger-stones .stone-slot').text()).toContain('新星石')
})

it('星石装配保存成功后，保存前发出的快照不能恢复旧佩戴', async () => {
  const stone = { instance_id: 'stone-a', kind: 'main', name: '已保存星石', level: 10 }
  getCurrentStarState.mockResolvedValue({ generation: 0, entries: [stone] })
  const wrapper = await openTrackingLedger(snapshotCurrent())
  await wrapper.get('.ledger-stones .stone-slot').trigger('click')
  await flushPromises()
  const modal = wrapper.getComponent({ name: 'StarLoadoutModal' })
  modal.vm.$emit('update:draft-loadouts', { op: { main1: 'stone-a' } })
  const oldState = deferred()
  const oldLoadout = deferred()
  getCurrentStarState.mockReturnValueOnce(oldState.promise)
  getCurrentStarLoadout.mockReturnValueOnce(oldLoadout.promise)
  await refreshFromTracker(wrapper)
  putCurrentStarLoadout.mockResolvedValueOnce({ generation: 0, revision: 1, loadouts: { op: { main1: 'stone-a' } } })
  modal.vm.$emit('request-close')
  await flushPromises()
  expect(putCurrentStarLoadout).toHaveBeenCalledWith('acc', expect.objectContaining({
    expected_revision: 0, expected_generation: 0, loadouts: expect.objectContaining({ op: expect.objectContaining({ main1: 'stone-a' }) }),
  }))
  expect(modal.props('open')).toBe(false)
  oldState.resolve({ generation: 0, entries: [stone] })
  oldLoadout.resolve({ generation: 0, revision: 0, loadouts: {} })
  await flushPromises()
  expect(wrapper.get('.ledger-stones .stone-slot').text()).toContain('已保存星石')
})

it.each([390, 1440])('真实密探完整编辑器跨双端布局保留草稿、焦点和唯一面板：%ipx', async width => {
  const viewport = installViewport(width)
  const wrapper = await openEditor(undefined, operator, {}, { attachTo: document.body })
  await wrapper.get('.own-switch input').setValue(true)
  const panel = wrapper.get('.agent-editor').element
  const input = wrapper.findAll('.level-grid input[type="number"]')[0]
  await input.setValue('37')
  input.element.focus()
  const reads = operatorApi.getOperatorCurrent.mock.calls.length
  for (const next of [640, 641, 767, 768, 900, 1080, 1081, 320, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.findAll('.agent-editor')).toHaveLength(1)
    expect(wrapper.get('.agent-editor').element).toBe(panel)
    expect(input.element.value).toBe('37')
    expect(document.activeElement).toBe(input.element)
    expect(operatorApi.getOperatorCurrent).toHaveBeenCalledTimes(reads)
    expect(operatorApi.importOperator).not.toHaveBeenCalled()
    expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  }
})

it('空档案直接显示图鉴和录入入口，养成总览只提示去图鉴录入', async () => {
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  expect(wrapper.find('.operator-entry-guide').exists()).toBe(false)
  expect(wrapper.get('.operator-tabs').isVisible()).toBe(true)
  expect(wrapper.get('.catalog-tools input[type="search"]').isVisible()).toBe(true)
  expect(wrapper.get('.catalog-record-note [to="/operator/quick?account=acc"]').exists()).toBe(true)
  expect(wrapper.get('.catalog-tools').getComponent({ name: 'OperatorFilterDossier' }).props('showGrowthFilters')).toBe(false)
  const slot = wrapper.get('.slot.is-missing')
  expect(slot.get('button.edit-icon-btn').element.parentElement).toBe(slot.get('button.favorite-btn').element.parentElement)
  expect(slot.get('.slot-count').text()).toBe('未招募')
  await wrapper.get('#operator-tab-current').trigger('click')
  expect(wrapper.find('.growth-overview-filters').exists()).toBe(false)
  await wrapper.get('.current-record-note button').trigger('click')
  expect(wrapper.get('#operator-panel-catalog').isVisible()).toBe(true)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('工作区方向键不切换视图，即将上线仍只打开说明', async () => {
  vi.spyOn(features, 'isFeatureEnabled').mockReturnValue(false)
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  const catalog = wrapper.get('#operator-tab-catalog')
  const current = wrapper.get('#operator-tab-current')
  catalog.element.focus()
  await catalog.trigger('keydown', { key: 'ArrowRight' })
  expect(document.activeElement).toBe(current.element)
  expect(catalog.attributes('aria-selected')).toBe('true')
  expect(wrapper.get('#operator-panel-catalog').isVisible()).toBe(true)
  const preview = wrapper.get('.tool-workspace-tabs [aria-haspopup="dialog"]')
  expect(preview.attributes('role')).toBeUndefined()
  await preview.trigger('click')
  expect(dialog.alert).toHaveBeenCalledWith(expect.objectContaining({ title: '养成规划' }))
  expect(catalog.attributes('aria-selected')).toBe('true')
  await current.trigger('click')
  await flushPromises()
  expect(current.attributes('aria-selected')).toBe('true')
  expect(current.attributes('aria-controls')).toBe('operator-panel-current')
  expect(wrapper.get('#operator-panel-current').attributes('aria-labelledby')).toBe('operator-tab-current')
  expect(wrapper.get('#operator-panel-current').isVisible()).toBe(true)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('图鉴工具栏显示筛选结果，搜索不改变招募统计', async () => {
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [operator, { ...operator, id: 'other', name: '另一位密探' }] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  const wrapper = renderPage()
  await flushPromises()
  const tools = wrapper.get('.catalog-tools')
  expect(tools.getComponent({ name: 'OperatorFilterDossier' }).props('statusLabel')).toBe('招募状态')
  const counts = () => tools.findAll('[aria-label="按招募状态筛选密探图鉴"] small').map(item => item.text())
  expect(tools.get('.current-filter-result').text()).toBe('2 / 2 位')
  expect(counts()).toEqual(['2', '1', '1'])
  await tools.get('input[type="search"]').setValue('另一位')
  expect(tools.get('.current-filter-result').text()).toBe('1 / 2 位')
  expect(counts()).toEqual(['2', '1', '1'])
  await tools.get('[aria-label="按招募状态筛选密探图鉴"] button:nth-child(2)').trigger('click')
  expect(tools.get('.current-filter-result').text()).toBe('0 / 2 位')
  expect(tools.get('[aria-label="按招募状态筛选密探图鉴"] button:nth-child(2)').attributes('aria-pressed')).toBe('true')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each(['2026-10-17T03:04:05Z', ''])('目录版本 %s 不影响页头账号与分享、备份入口', async version => {
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [operator], catalog_version: version })
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  const header = wrapper.get('.roster-header')
  expect(header.getComponent({ name: 'DataAccountContextBar' }).props('accountId')).toBe('acc')
  expect(header.get('.roster-share').attributes('title')).toContain('测试账号')
  expect(header.get('.archive-toggle').element.disabled).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('分享状态统一在顶部入口，弹窗保留复制且状态仍跟随当前账号', async () => {
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  const writeText = vi.fn().mockResolvedValue()
  vi.stubGlobal('navigator', { clipboard: { writeText } })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  operatorApi.listOperatorAccounts.mockResolvedValue([
    { id: 'acc', name: '测试账号', game: '如鸢' },
    { id: 'other-acc', name: '另一个账号', game: '如鸢' },
  ])
  accountShareApi.getAccountShare.mockImplementation(async id => active(id, id === 'acc' ? ['operator'] : [], codeA))
  const wrapper = renderPage({ attachTo: document.body }, { AccountWorkspace: false, OperatorShareManager: false })
  await flushPromises()
  const header = wrapper.get('.roster-header')
  const share = header.get('.roster-share')
  expect(share.text()).toContain('分享 BOX')
  expect(share.text()).toContain('已开启')
  expect(share.get('small').classes()).toContain('is-sharing')
  expect(share.attributes('aria-expanded')).toBe('false')
  expect(header.get('.roster-view-box').element.tagName).toBe('BUTTON')
  expect(header.get('.roster-view-box').attributes('aria-haspopup')).toBe('dialog')
  expect(header.get('.tool-more-content').text()).not.toContain('分享')
  expect(header.get('.tool-more-content').text()).toContain('查看他人 BOX')
  expect(header.text()).not.toContain('管理当前账号的密探档案')
  const content = wrapper.get('#operator-panel-catalog').html()
  const modal = new DOMWrapper(document.getElementById('operator-share-dialog'))
  expect(modal.isVisible()).toBe(false)
  share.element.focus()
  await share.trigger('click')
  expect(modal.isVisible()).toBe(true)
  expect(modal.text()).toContain('测试账号')
  expect(modal.get('.box-image-share').isVisible()).toBe(false)
  await modal.findAll('button').find(button => button.text() === '图片分享').trigger('click')
  expect(modal.get('.box-image-share').isVisible()).toBe(true)
  expect(modal.get('.box-image-share').text()).toContain('当前筛选（1 位）')
  await modal.findAll('button').find(button => button.text() === '链接分享').trigger('click')
  expect(document.querySelector('.data-exchange-dialog')).toBeNull()
  expect(share.attributes('aria-expanded')).toBe('true')
  await modal.get('[aria-label="复制密探 BOX链接"]').trigger('click'); await flushPromises()
  expect(writeText).toHaveBeenCalledExactlyOnceWith(window.location.origin + '/operator/share#code=' + codeA)
  await modal.get('[aria-label="关闭分享弹窗"]').trigger('click'); await flushPromises()
  expect(modal.isVisible()).toBe(false)
  expect(share.attributes('aria-expanded')).toBe('false')
  expect(document.activeElement).toBe(share.element)
  expect(wrapper.get('#operator-panel-catalog').html()).toBe(content)
  expect(accountShareApi.getAccountShare).toHaveBeenCalledTimes(1)
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  expect(wrapper.get('.current-status-summary').text()).toContain('养成中')
  expect(wrapper.get('#operator-panel-current').text()).not.toMatch(/分享中|未开启|未分享/)
  await share.trigger('click')
  expect(accountShareApi.getAccountShare).toHaveBeenCalledTimes(1)
  await modal.get('[aria-label="关闭分享弹窗"]').trigger('click')
  activeAccount.id = 'other-acc'
  await flushPromises()
  expect(accountShareApi.getAccountShare).toHaveBeenLastCalledWith('other-acc')
  expect(share.text()).toContain('未开启')
  expect(share.get('small').classes()).not.toContain('is-sharing')
  expect(share.text()).not.toContain('已开启')
  await share.trigger('click')
  expect(modal.text()).toContain('另一个账号')
  expect(modal.find('input[readonly]').exists()).toBe(false)
  expect(accountShareApi.setAccountShareScope).not.toHaveBeenCalled()
  expect(accountShareApi.regenerateAccountShare).not.toHaveBeenCalled()
  expect(accountShareApi.revokeAccountShare).not.toHaveBeenCalled()
})

it('BOX 图片只取已保存养成与双命盘，不带入卡片草稿或私人内容', async () => {
  const wrapper = await openTrackingLedger({
    ...snapshotCurrent(), remark: '私人备注',
    disc_loadouts: [
      { id: 'disc_1', name: '私人命盘名', discs: [{ ot_name: '已保存词条甲' }], target_discs: [{ ot_name: '私人目标' }] },
      { id: 'disc_2', discs: [{ ot_name: '已保存词条乙' }] },
    ],
  })
  await wrapper.get('input[aria-label="等级"]').setValue('60')
  await wrapper.get('input[aria-label="测试密探攻击力"]').setValue('999')
  await wrapper.get('.roster-share').trigger('click'); await flushPromises()
  const share = wrapper.getComponent({ name: 'OperatorShareManager' })
  expect(share.props('imageReady')).toBe(true)
  expect(share.props('imageFilteredIds')).toEqual(['op'])
  expect(share.props('imageEntries')).toEqual([expect.objectContaining({
    id: 'op', level: 50, elite: 7, attack: '111', hp: '1111',
    loadouts: [[{ name: '已保存词条甲', color: '' }], [{ name: '已保存词条乙', color: '' }]],
  })])
  expect(JSON.stringify(share.props('imageEntries'))).not.toContain('私人')
  expect(wrapper.get('input[aria-label="等级"]').element.value).toBe('60')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(accountShareApi.setAccountShareScope).not.toHaveBeenCalled()
})

it('页头打开备份弹窗，分享不改写草稿，关闭先确认且重新打开默认完整备份', async () => {
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  accountShareApi.getAccountShare.mockResolvedValue({ active: false, scopes: [] })
  const wrapper = renderPage({ attachTo: document.body }, { AccountWorkspace: false, OperatorShareManager: false })
  await flushPromises()
  await wrapper.get('.archive-toggle').trigger('click'); await flushPromises()
  const workspace = new DOMWrapper(document.body).get('.data-exchange-dialog')
  expect(workspace.isVisible()).toBe(true)
  expect(wrapper.find('.archive-workspace').exists()).toBe(false)
  const input = workspace.get('.backup-import textarea')
  await input.setValue('{"draft":"保留"}')
  const before = workspace.html()
  await wrapper.get('.roster-share').trigger('click')
  expect(document.querySelector('#operator-share-dialog .archive-workspace')).toBeNull()
  await new DOMWrapper(document.querySelector('#operator-share-dialog [aria-label="关闭分享弹窗"]')).trigger('click')
  expect(workspace.html()).toBe(before)
  expect(input.element.value).toBe('{"draft":"保留"}')
  dialog.confirm.mockResolvedValueOnce(false)
  await workspace.get('[aria-label="关闭导入/导出"]').trigger('click'); await flushPromises()
  expect(input.element.value).toBe('{"draft":"保留"}')
  expect(document.querySelector('.data-exchange-dialog')).not.toBeNull()
  dialog.confirm.mockResolvedValueOnce(true)
  await workspace.get('[aria-label="关闭导入/导出"]').trigger('click'); await flushPromises()
  expect(document.querySelector('.data-exchange-dialog')).toBeNull()
  await wrapper.get('.archive-toggle').trigger('click'); await flushPromises()
  const reopened = new DOMWrapper(document.body).get('.data-exchange-dialog')
  expect(reopened.get('textarea').element.value).toBe('')
  await reopened.get('[role="tab"][id$="-export-tab"]').trigger('click')
  expect(reopened.get('.data-exchange-footer-actions button').text()).toBe('下载备份')
  await reopened.get('[aria-label="关闭导入/导出"]').trigger('click'); await flushPromises()
  await wrapper.get('.archive-toggle').trigger('click'); await flushPromises()
  const nextExchange = new DOMWrapper(document.body).get('.data-exchange-dialog')
  await nextExchange.get('[role="tab"][id$="-export-tab"]').trigger('click')
  expect(nextExchange.get('.data-exchange-footer-actions button').text()).toBe('下载备份')
})

it('更多筛选仅统计高级条件，关闭面板仍保留条件与结果', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  await wrapper.get('#operator-tab-catalog').trigger('click')
  const panel = wrapper.get('.catalog-tools')
  const more = panel.get('.dossier-more')
  expect(more.text()).toBe('更多筛选')
  await wrapper.get('.catalog-tools input[type="search"]').setValue('不存在')
  expect(more.text()).toBe('更多筛选')
  await more.trigger('click')
  expect(more.attributes('aria-expanded')).toBe('true')
  expect(panel.get('.dossier-extra').isVisible()).toBe(true)
  await panel.get('.rarity-filter button:last-child').trigger('click')
  await panel.get('[aria-label="启用等级筛选"]').setValue(true)
  expect(more.text()).toBe('更多筛选 · 2')
  const before = wrapper.get('.catalog-tools').element.nextElementSibling.textContent
  await more.trigger('click')
  expect(panel.get('.dossier-extra').isVisible()).toBe(false)
  expect(more.text()).toBe('更多筛选 · 2')
  expect(panel.get('[aria-label="启用等级筛选"]').element.checked).toBe(true)
  expect(wrapper.get('.catalog-tools').element.nextElementSibling.textContent).toBe(before)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each([
  ['logged-out', 'status', 1],
  ['no-account', 'status', 1],
  ['error', 'alert', 1],
])('录入引导区分%s', async (state, role, actionCount) => {
  if (state === 'logged-out') auth.isLoggedIn = false
  if (state === 'no-account') operatorApi.listOperatorAccounts.mockResolvedValue([])
  if (state === 'error') operatorApi.getOperatorCurrent.mockRejectedValue(new Error('synthetic read error'))
  const wrapper = renderPage()
  await flushPromises()
  expect(wrapper.get('.operator-entry-guide').attributes('role')).toBe(role)
  expect(wrapper.findAll('.operator-entry-guide .tool-empty-btn')).toHaveLength(actionCount)
  if (state === 'error') {
    operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 0 } } }])
    await wrapper.findAll('.operator-entry-guide button').find(button => button.text() === '重试').trigger('click')
    await flushPromises()
    expect(wrapper.find('.operator-entry-guide').exists()).toBe(false)
    expect(wrapper.get('.catalog-record-note').isVisible()).toBe(true)
  }
})

it('未完成读取时显示加载，不显示空档案录入动作', async () => {
  let resolve
  operatorApi.getOperatorCurrent.mockImplementation(() => new Promise(done => { resolve = done }))
  const wrapper = renderPage()
  await flushPromises()
  expect(wrapper.find('.catalog-record-note:not([aria-hidden="true"])').exists()).toBe(false)
  expect(wrapper.findAll('.operator-main [role="status"]').some(status => status.text().includes('正在读取'))).toBe(true)
  resolve([])
  await flushPromises()
})

it('已有密探但没有页签记录时打开图鉴，筛选无结果不会误报空档案', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 7 } } }])
  const wrapper = renderPage()
  await flushPromises()
  expect(wrapper.find('.operator-entry-guide').exists()).toBe(false)
  expect(wrapper.get('#operator-tab-catalog').attributes('aria-selected')).toBe('true')
  expect(localStorage.getItem('operator-tabs')).toBeNull()
  expect(wrapper.get('.catalog-tools .catalog-entry').attributes('to')).toContain('mode=supplement')
  expect(wrapper.get('.catalog-record-note').text()).toBe('已录入 1 / 1 位密探')
  await wrapper.get('.catalog-tools input[type="search"]').setValue('不存在的角色')
  expect(wrapper.find('.operator-entry-guide').exists()).toBe(false)
  expect(wrapper.text()).toContain('没有符合条件的密探')
  await wrapper.findAll('button').find(button => button.text() === '清除筛选').trigger('click')
  await flushPromises()
  expect(wrapper.get('.catalog-tools input[type="search"]').element.value).toBe('')
  expect(wrapper.findAll('.slot')).toHaveLength(1)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('已有密探时恢复养成总览，切换页签后保存新选择', async () => {
  localStorage.setItem('operator-tabs', 'current')
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 7 } } }])
  const wrapper = renderPage(); await flushPromises()
  expect(wrapper.get('#operator-tab-current').attributes('aria-selected')).toBe('true')
  expect(wrapper.find('.growth-overview-filters').exists()).toBe(true)
  await wrapper.get('#operator-tab-catalog').trigger('click')
  expect(localStorage.getItem('operator-tabs')).toBe('catalog')
})

it('空账号回到图鉴时保留原来的养成规划选择', async () => {
  localStorage.setItem('operator-tabs', 'tracking')
  const wrapper = renderPage(); await flushPromises()
  expect(wrapper.get('#operator-tab-catalog').attributes('aria-selected')).toBe('true')
  expect(localStorage.getItem('operator-tabs')).toBe('tracking')
})

it('未建游戏账号时图鉴入口仍聚焦搜索', async () => {
  operatorApi.listOperatorAccounts.mockResolvedValue([])
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [operator] })
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  await wrapper.get('.operator-catalog-entry').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(wrapper.get('.catalog-tools input[type="search"]').element)
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

const decimalCatalog = { ...operator, oddity_schema: {
  attack: { name: '攻击力', max: 300 }, hp: { name: '生命值', max: 1560 }, special: { name: '增伤值', max: 9 },
} }
const decimalEntry = { level: 90, elite: 15, starLevel: 8, revision: 3,
  combat_stats: { oddities: { attack: { current: 10 }, hp: { current: 20 }, special: { current: 3.2 } } },
}

it.each(['攻击力', '生命值'])('卡片%s奇闻快捷入口仍拒绝小数并保留草稿', async label => {
  const wrapper = await openEditor(decimalEntry, decimalCatalog)
  await wrapper.get('.btn-cancel').trigger('click')
  await flushPromises()
  await wrapper.findAll('[role="tab"]').find(tab => tab.text() === '养成总览').trigger('click')
  await flushPromises()
  const input = wrapper.get('[aria-label="测试密探奇闻属性' + label + '"]')
  await input.setValue('0.5')
  await wrapper.get('.agent-ledger-card .ledger-card-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(input.element.value).toBe('0.5')
  expect(wrapper.get('.agent-ledger-card').text()).toContain('必须填写整数')
  wrapper.unmount()
})

it('后端字段错误保留第三项草稿并关联错误提示', async () => {
  const wrapper = await openEditor(decimalEntry, decimalCatalog)
  const input = wrapper.findAll('.odd-row input')[2]
  await input.setValue('0.5')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(Object.assign(new Error('超过图鉴上限'), {
    payload: { error: { code: 'invalid_combat_stats', field_path: 'combat_stats.oddities.special.current' } },
  }))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(input.element.value).toBe('0.5')
  expect(input.attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('#operator-oddity-error').text()).toContain('超过图鉴上限')
  wrapper.unmount()
})

it('第三项小数回显、逐步输入与粘贴提交，接口拒绝保留草稿', async () => {
  const wrapper = await openEditor(decimalEntry, decimalCatalog)
  const input = wrapper.findAll('.odd-row input')[2]
  expect(input.element.value).toBe('3.2')
  await input.setValue('0')
  await input.setValue('0.')
  await input.setValue('0.5')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('最多一位小数'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledWith(expect.objectContaining({ patch: expect.objectContaining({
    expected_revision: 3, combat_stats: expect.objectContaining({ oddities: {
      attack: { current: 10 }, hp: { current: 20 }, special: { current: 0.5 },
    } }),
  }) }))
  expect(input.element.value).toBe('0.5')
  expect(wrapper.get('.foot-status').text()).toContain('最多一位小数')
  await input.setValue('0.50')
  expect(Number(input.element.value)).toBe(0.5)
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.combat_stats.oddities.special.current).toBe(0.5)
  wrapper.unmount()
})

it('保存后关闭重开和重新读取仍保留第三项小数', async () => {
  const saved = { ...decimalEntry, revision: 4, combat_stats: { oddities: {
    attack: { current: 10 }, hp: { current: 20 }, special: { current: 0.5 },
  } } }
  const wrapper = await openEditor(decimalEntry, decimalCatalog)
  await wrapper.findAll('.odd-row input')[2].setValue('0.5')
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce(saved)
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(wrapper.get('.foot-status').text()).toContain('养成资料已保存')
  await wrapper.get('.btn-cancel').trigger('click')
  await flushPromises()
  await wrapper.get('[aria-label="编辑测试密探"]').trigger('click')
  await flushPromises()
  expect(wrapper.findAll('.odd-row input')[2].element.value).toBe('0.5')
  wrapper.unmount()
  const reopened = await openEditor(saved, decimalCatalog)
  expect(reopened.findAll('.odd-row input')[2].element.value).toBe('0.5')
  reopened.unmount()
})

it.each([
  [2, '0.55', '最多一位小数'], [2, '-0.5', '非负'], [2, '9.1', '上限'],
  [0, '0.5', '整数'], [1, '0.5', '整数'],
])('非法奇闻输入保留草稿并定位字段 %#', async (index, value, message) => {
  const wrapper = await openEditor(decimalEntry, decimalCatalog, {}, { attachTo: document.body })
  const input = wrapper.findAll('.odd-row input')[index]
  await input.setValue(value)
  await wrapper.get('[aria-controls="operator-editor-discs"]').trigger('click')
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(wrapper.get('#operator-editor-odd').isVisible()).toBe(true)
  expect(document.activeElement).toBe(input.element)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(input.element.value).toBe(value)
  expect(input.attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('.foot-status').text()).toContain(message)
  wrapper.unmount()
})

it('新草稿默认1级1修为且未拥有，打开不写云端，保存才提交默认值', async () => {
  const wrapper = await openEditor()
  expect(growthValues(wrapper)).toEqual(['1', '1'])
  expect(wrapper.get('.own-switch input').element.checked).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
  await pickStar(wrapper, '1星')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledWith(expect.objectContaining({
    accountId: 'acc', operatorId: 'op', patch: expect.objectContaining({ level: 1, elite: 1, huaji: { owned: true, stage: 1, awakened: null } }),
  }))
})

it.each(['1星', '5星'])('已有零值保留到选择%s，切回未拥有不清空养成', async label => {
  const wrapper = await openEditor({ level: 0, elite: 0, starLevel: 0 }, { ...operator, rarity: 4 })
  expect(growthValues(wrapper)).toEqual(['0', '0'])
  await pickStar(wrapper, label)
  expect(growthValues(wrapper)).toEqual(['1', '1'])
  await pickStar(wrapper, '未拥有')
  expect(growthValues(wrapper)).toEqual(['1', '1'])
  expect(wrapper.get('.own-switch input').element.checked).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each([
  [{ level: 80, elite: 12, starLevel: 0 }, { ...operator, sp_of: 'base' }, ['80', '12']],
  [{ level: 0, elite: 0, starLevel: 0 }, { ...operator, sp_of: 'base' }, ['1', '1']],
  [{ level: 80, elite: 0, starLevel: 0 }, operator, ['80', '1']],
  [{ level: 80, elite: 12, starLevel: 7 }, operator, ['80', '12']],
])('选择星级保留已有/SP养成值，只补零值 %#', async (existing, catalog, expected) => {
  const original = { ...existing }
  const wrapper = await openEditor(existing, catalog)
  await pickStar(wrapper, '2星')
  expect(growthValues(wrapper)).toEqual(expected)
  expect(existing).toEqual(original)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each([
  ['奇闻全部拉满', [90, 15]],
  ['一键拉满等级/修为/漆园蝶', [100, 17]],
])('%s 按图鉴填充奇闻，保存前不写入，保留化极', async (label, expectedGrowth) => {
  const schema = { attack: { max: 350 }, hp: { max: 1820 }, special: { name: '增伤值', max: 11 } }
  const wrapper = await openEditor({
    level: 90, elite: 15, starLevel: 8,
    combat_stats: { oddities: { attack: { current: 10 }, hp: { current: 20 }, special: { current: 7 } } },
  }, { ...operator, rarity: 4, oddity_schema: schema })
  const odditiesOnly = label === '奇闻全部拉满'
  await wrapper.get(odditiesOnly ? '#operator-editor-odd .mini-chip' : '#operator-editor-level .mod-head .fill-all').trigger('click')
  await flushPromises()
  expect(wrapper.get('.foot-status').text()).toBe(odditiesOnly ? '有改动，未保存' : '已填满（含奇闻），未保存')
  expect(growthValues(wrapper)).toEqual(expectedGrowth.map(String))
  expect(wrapper.findAll('.odd-row input').map(input => input.element.value)).toEqual(['350', '1820', '11'])
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledWith(expect.objectContaining({
    accountId: 'acc', operatorId: 'op', patch: expect.objectContaining({
      level: expectedGrowth[0], elite: expectedGrowth[1],
      combat_stats: expect.objectContaining({ oddities: {
        attack: { current: 350 }, hp: { current: 1820 }, special: { current: 11 },
      } }),
    }),
  }))
  wrapper.unmount()
})

it('奇闻独立拉满保留图鉴缺少上限的原值，并提示确认后保存', async () => {
  const wrapper = await openEditor({
    level: 90, elite: 15, starLevel: 8,
    combat_stats: { oddities: { special: { current: 7 } } },
  }, { ...operator, oddity_schema: {
    attack: { max: 300 }, hp: { max: 1560 }, special: { name: '增伤值', max: null },
  } })
  await wrapper.get('#operator-editor-odd .mini-chip').trigger('click')
  expect(growthValues(wrapper)).toEqual(['90', '15'])
  expect(wrapper.findAll('.odd-row input').map(input => input.element.value)).toEqual(['300', '1560', '7'])
  expect(wrapper.get('#operator-editor-odd .mod-value').text()).toBe('图鉴待维护')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  wrapper.unmount()
})

it.each([[100, 17], [90, 15]])('单个密探练度预设 %i+%i 可切换，只填草稿且保留奇闻与化极', async (level, elite) => {
  const oddities = { attack: { current: 10 }, hp: { current: 20 }, special: { current: 7 } }
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 8, combat_stats: { oddities } })
  const preset = targetLevel => wrapper.findAll('.quick .mini-chip').find(button => button.text().startsWith(targetLevel + '/'))
  await preset(level === 100 ? 90 : 100).trigger('click')
  await preset(level).trigger('click')
  await flushPromises()
  expect(growthValues(wrapper)).toEqual([String(level), String(elite)])
  expect(wrapper.findAll('.odd-row input').map(input => input.element.value)).toEqual(['10', '20', '7'])
  expect(wrapper.get('.foot-status').text()).toContain('未保存')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledWith(expect.objectContaining({
    patch: expect.objectContaining({ level, elite, combat_stats: expect.objectContaining({ oddities }) }),
  }))
  wrapper.unmount()
})

it('隐密不展示五星或觉醒按钮，历史异常可以仅编辑其它字段', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 31, huaji: { owned: true, stage: null, awakened: null } }, { ...operator, rarity: 3 })
  expect(wrapper.findAll('.seg-star button').map(button => button.text())).not.toContain('5星')
  expect(wrapper.findAll('.seg-star button').map(button => button.text())).not.toContain('觉醒')
  expect(wrapper.text()).toContain('历史化极待复核')
  await wrapper.findAll('.level-grid input[type="number"]')[0].setValue('90')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledTimes(1)
  const patch = operatorApi.patchOperatorCurrent.mock.calls[0][0].patch
  expect(patch.level).toBe(90)
  expect(patch).not.toHaveProperty('star_level')
  expect(patch).not.toHaveProperty('huaji')
})

it('五星默认未选觉醒，主动选择觉醒才提交觉醒事实', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 25, huaji: { owned: true, stage: 25, awakened: null } }, { ...operator, rarity: 4 })
  const awakening = wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒')
  expect(wrapper.find('.seg-star [role="switch"]').exists()).toBe(false)
  expect(wrapper.get('.seg-star .on').text()).toBe('5星')
  expect(awakening.attributes('aria-pressed')).toBe('false')
  await awakening.trigger('click')
  expect(awakening.attributes('aria-pressed')).toBe('true')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click')
  await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.calls[0][0].patch
  expect(patch.huaji).toEqual({ owned: true, stage: 25, awakened: true })
  expect(patch).not.toHaveProperty('star_level')
})

it('低星可直接选择觉醒，历史觉醒保持选中且保存其它字段不改写', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 19, huaji: { owned: true, stage: 19, awakened: null } }, { ...operator, rarity: 4 })
  expect(wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒').attributes('aria-pressed')).toBe('false')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  wrapper.unmount()
  const old = await openEditor({ level: 80, elite: 12, starLevel: 31, revision: 3, huaji: { owned: true, stage: null, awakened: true } }, { ...operator, rarity: 4 })
  expect(old.findAll('.seg-star .on').map(pill => pill.text())).toEqual(['觉醒'])
  expect(old.findAll('.seg-star button').find(button => button.text() === '觉醒').attributes('aria-pressed')).toBe('true')
  await old.findAll('.level-grid input[type="number"]')[0].setValue('90')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await old.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.level).toBe(90)
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).not.toHaveProperty('huaji')
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).not.toHaveProperty('star_level')
})

it.each([null, false, true])('星级选择保留已存觉醒%s，打开或保存其它字段不改写觉醒事实', async awakened => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 25, huaji: { owned: true, stage: 25, awakened } }, { ...operator, rarity: 4 })
  expect(wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒').attributes('aria-pressed')).toBe(String(awakened === true))
  expect(wrapper.find('.star-card select').exists()).toBe(false)
  await wrapper.findAll('.level-grid input[type="number"]')[0].setValue('90')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).not.toHaveProperty('huaji')
})

it('新档案默认未拥有，可直接选择觉醒，再选五星只保存stage25+false', async () => {
  const wrapper = await openEditor(null, { ...operator, rarity: 4 })
  expect(wrapper.get('.own-switch input').element.checked).toBe(false)
  await pickStar(wrapper, '1星')
  expect(wrapper.get('.seg-star .on').text()).toBe('1星')
  await pickStar(wrapper, '5星')
  const awakening = wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒')
  expect(awakening.element.disabled).toBe(false)
  expect(awakening.attributes('aria-pressed')).toBe('false')
  await awakening.trigger('click')
  expect(awakening.attributes('aria-pressed')).toBe('true')
  await pickStar(wrapper, '5星')
  expect(awakening.attributes('aria-pressed')).toBe('false')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji).toEqual({ owned: true, stage: 25, awakened: false })
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

it('降星时清除新开启及历史觉醒事实', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 25, huaji: { owned: true, stage: 25, awakened: null } }, { ...operator, rarity: 4 })
  await wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒').trigger('click')
  await pickStar(wrapper, '4星')
  expect(wrapper.get('.seg-star .on').text()).toBe('4星')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji).toEqual({ owned: true, stage: 19, awakened: false })
  wrapper.unmount()
  const old = await openEditor({ level: 80, elite: 12, starLevel: 31, huaji: { owned: true, stage: null, awakened: true } }, { ...operator, rarity: 4 })
  await pickStar(old, '4星')
  expect(old.get('.seg-star .on').text()).toBe('4星')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await old.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji).toEqual({ owned: true, stage: 19, awakened: false })
})

it('SP历史觉醒在人工降星时清除', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 2, huaji: { owned: true, stage: 7, awakened: true } }, { ...operator, rarity: 5, spOf: 'base' })
  await pickStar(wrapper, '3星')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji).toEqual({ owned: true, stage: 13, awakened: false })
})

it('觉醒衔接：补录stage与觉醒后的面板观测使用同一组独立事实', async () => {
  const wrapper = await openEditor({ level: 80, elite: 12, starLevel: 31, huaji: { owned: true, stage: null, awakened: true } }, { ...operator, rarity: 4 })
  await pickStar(wrapper, '觉醒')
  await wrapper.get('[aria-label="填写攻击校正值"]').trigger('click')
  await wrapper.get('[aria-label="攻击校正值"]').setValue('1000')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch
  expect(patch.combat_stats.observed_inputs.huaji).toEqual({ owned: true, stage: 25, awakened: true })
  expect(patch.combat_stats.combat_input_signature).toContain('"stage":25')
})

it.each([
  [25, 25, null, '5'],
  [25, 25, false, '5'],
  [25, 25, true, '觉醒'],
  [31, null, true, '觉醒'],
])('五星/觉醒卡片直接显示已录入状态，不重复要求确认：%s/%s/%s', async (starLevel, stage, awakened, label) => {
  const current = { level: 100, elite: 17, starLevel, revision: 3, huaji: { owned: true, stage, awakened } }
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [{ ...operator, rarity: 4 }] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: current } }])
  const wrapper = renderPage(); await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  const value = wrapper.get('.ledger-huaji-value')
  const row = value.element.parentElement
  expect(row.querySelector('.ledger-grow-label').textContent).toContain('化极')
  expect(row.querySelector('.ledger-grow-label button').textContent).toBe('历程')
  expect(value.text()).toBe(label)
  expect(value.attributes('aria-label')).toBe('化极：' + (awakened ? '觉醒' : '5 星'))
  expect(row.querySelector('.ledger-next-action:not(.ledger-heart-stock)')).toBeNull()
  expect(row.querySelector('.ledger-heart-stock') !== null).toBe(!awakened && stage === 25)
  expect(row.textContent).not.toContain('觉醒待确认')
  await value.trigger('click')
  expect(wrapper.find('.ledger-star-popover').exists()).toBe(true)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  expect(current.huaji).toEqual({ owned: true, stage, awakened })
})

it.each([
  [390, null, 39], [1440, false, 120], [390, false, 0], [1440, null, 100],
])('五星未觉醒保留本密探心纸库存与参考需求：%ipx/%s/%i', async (width, awakened, count) => {
  installViewport(width)
  getInventoryCurrent.mockImplementation(async ({ entityType }) => entityType === 'agent'
    ? [{ entity_type: 'agent', entries: { op: { count }, other: { count: 999 } } }] : [])
  const wrapper = await openCardStarEditor({ level: 100, elite: 17, starLevel: 25,
    huaji: { owned: true, stage: 25, awakened } })
  const stock = wrapper.get('.ledger-heart-stock')
  expect(stock.text()).toBe(count >= 100 ? '觉醒' : '缺' + (100 - count))
  expect(stock.attributes('aria-label')).toContain(`${count}/100`)
  expect(stock.attributes('aria-label')).toContain('心纸库存/觉醒参考需求')
  expect(getInventoryCurrent).toHaveBeenCalledWith({ accountId: 'acc', entityType: 'agent' }, { onRevalidated: expect.any(Function) })
  await wrapper.get('.ledger-huaji-value').trigger('click')
  expect(stock.attributes('aria-expanded')).toBe('false')
  await stock.trigger('click')
  expect(stock.attributes('aria-expanded')).toBe('true')
  expect(wrapper.get('.ledger-star-popover').text()).toContain('觉醒需 100 心纸')
  expect(wrapper.get('.ledger-star-popover').text()).toContain('1 个装金玻璃')
  expect(wrapper.get('.ledger-star-popover').text()).toContain('不扣库存')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

it.each([
  [{ rarity: 4 }, 24, null], [{ rarity: 4 }, 25, true], [{ rarity: 4 }, null, null],
  [{ rarity: 3 }, 24, null], [{ rarity: 5, spOf: 'base' }, 25, null],
  [{ rarity: 4, huajiCapabilities: { awakening_supported: false } }, 25, null],
])('心纸觉醒参考不用于低星、已觉醒、未知或不支持的密探 %#', async (catalog, stage, awakened) => {
  const wrapper = await openCardStarEditor({ level: 100, elite: 17, starLevel: stage ?? 31,
    huaji: { owned: true, stage, awakened } }, { ...operator, ...catalog })
  expect(wrapper.find('.ledger-heart-stock').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

it('五星心纸加载中显示未知，库存返回后更新数量', async () => {
  let resolve
  const pending = new Promise(yes => { resolve = yes })
  getInventoryCurrent.mockImplementation(({ entityType }) => entityType === 'agent' ? pending : Promise.resolve([]))
  const wrapper = await openCardStarEditor({ level: 100, elite: 17, starLevel: 25,
    huaji: { owned: true, stage: 25, awakened: false } })
  expect(wrapper.get('.ledger-heart-stock').text()).toBe('—')
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('—/100')
  resolve([{ entity_type: 'agent', entries: { op: { count: 39 } } }])
  await flushPromises()
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('39/100')
})

it('五星心纸读取失败保留未知，不显示为零库存', async () => {
  getInventoryCurrent.mockRejectedValue(new Error('库存读取失败'))
  const wrapper = await openCardStarEditor({ level: 100, elite: 17, starLevel: 25,
    huaji: { owned: true, stage: 25, awakened: false } })
  expect(wrapper.get('.ledger-heart-stock').text()).toBe('—')
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('—/100')
})

it.each([false, null])('觉醒衔接：五星卡片%s通过完整编辑的星级入口记录觉醒，不预览扣库', async awakened => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened } }
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [{ ...operator, rarity: 4 }] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: current } }])
  const wrapper = renderPage({ attachTo: document.body }); await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  await wrapper.get('.ledger-full-edit').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒').attributes('aria-pressed')).toBe('false')
  await wrapper.findAll('.seg-star button').find(button => button.text() === '觉醒').trigger('click')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ ...current, revision: 4, huaji: { ...current.huaji, awakened: true } })
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).toMatchObject({ expected_revision: 3, reason: 'manual_correction', huaji: { owned: true, stage: 25, awakened: true } })
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.get('.ledger-huaji-value').element.parentElement.querySelector('.ledger-next-action')).toBeNull()
})

it('觉醒衔接：stage24→25沿用原扣库预览与执行，五星后不追加确认入口', async () => {
  const current = { level: 100, elite: 17, starLevel: 24, revision: 3, huaji: { owned: true, stage: 24, awakened: null } }
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [{ ...operator, rarity: 4 }] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: current } }])
  operatorApi.previewOperatorUpgrade.mockResolvedValueOnce({ available: true, from: 24, to: 25, operator_revision: 3, inventory_revision: 8, preview_token: 'synthetic-preview',
    requirements: [{ entity_type: 'agent', id: 'op', required: 80, balance_after: 0 }] })
  operatorApi.executeOperatorUpgrade.mockResolvedValueOnce({ operator: { ...current, star_level: 25, revision: 4, huaji: { ...current.huaji, stage: 25 } }, consumed: [{ entity_type: 'agent', id: 'op', balance_after: 0 }] })
  const wrapper = renderPage(); await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  wrapper.get('.ledger-huaji-value').element.nextElementSibling.click(); await flushPromises()
  expect(operatorApi.previewOperatorUpgrade).toHaveBeenCalledWith(expect.objectContaining({ dimension: 'huaji', target: 25, expectedOperatorRevision: 3 }))
  const execute = wrapper.findAll('.ledger-upgrade-popover button').find(button => button.text().includes('确认提升并扣除库存'))
  await execute.trigger('click'); await flushPromises()
  expect(operatorApi.executeOperatorUpgrade).toHaveBeenCalledTimes(1)
  expect(operatorApi.executeOperatorUpgrade.mock.lastCall[0]).toMatchObject({ dimension: 'huaji', target: 25 })
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(wrapper.get('.ledger-huaji-value').element.parentElement.querySelector('.ledger-next-action:not(.ledger-heart-stock)')).toBeNull()
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('0/100')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each([
  [25, 25, null],
  [25, 25, false],
  [19, 19, null],
  [31, null, true],
])('快捷觉醒：保存stage25+true且不重写既有面板观测：%s/%s/%s', async (starLevel, stage, awakened) => {
  const current = { level: 100, elite: 17, starLevel, revision: 3, huaji: { owned: true, stage, awakened }, combat_stats: { manual_attack: 1000 } }
  const wrapper = await openCardStarEditor(current)
  await wrapper.get('[aria-label="快捷设置星级与觉醒"]').setValue('awakening')
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.get('.ledger-huaji-value').attributes('aria-label')).toBe('化极：觉醒')
  expect(wrapper.get('.ledger-huaji-value').element.parentElement.querySelector('.ledger-next-action')).toBeNull()
  expect(wrapper.find('.awakening-panel').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  if (awakened === true) {
    expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
    expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
    expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
    return
  }
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ ...current, starLevel: 25, revision: 4, huaji: { owned: true, stage: 25, awakened: true } })
  await wrapper.get('.ledger-card-save').trigger('click'); await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch
  expect(patch).toMatchObject({ expected_revision: 3, reason: 'manual_correction', level: 100, elite: 17, huaji: { owned: true, stage: 25, awakened: true } })
  expect(patch).not.toHaveProperty('star_level')
  expect(patch.combat_stats.manual_attack).toBe(1000)
  expect(patch.combat_stats).not.toHaveProperty('observed_inputs')
  expect(patch.combat_stats).not.toHaveProperty('combat_input_signature')
  expect(operatorApi.previewOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
  await wrapper.get('.ledger-huaji-value').trigger('click')
  expect(wrapper.get('[aria-label="快捷设置星级与觉醒"]').element.value).toBe('awakening')
})

it.each([null, true])('快捷觉醒：主动选择五星明确记录未觉醒，原值%s', async awakened => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened } }
  const wrapper = await openCardStarEditor(current)
  await wrapper.get('[aria-label="快捷设置星级与觉醒"]').setValue('5')
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  operatorApi.patchOperatorCurrent.mockResolvedValueOnce({ ...current, revision: 4, huaji: { owned: true, stage: 25, awakened: false } })
  await wrapper.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji).toEqual({ owned: true, stage: 25, awakened: false })
  await wrapper.get('.ledger-huaji-value').trigger('click')
  expect(wrapper.get('[aria-label="快捷设置星级与觉醒"]').element.value).toBe('5')
  expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
})

it.each([null, true])('快捷觉醒：取消恢复原星级与觉醒三态，不写入%s', async awakened => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened } }
  const wrapper = await openCardStarEditor(current)
  await wrapper.get('[aria-label="快捷设置星级与觉醒"]').setValue(awakened ? '5' : 'awakening')
  await wrapper.get('.ledger-card-cancel').trigger('click')
  expect(wrapper.get('.ledger-huaji-value').text()).toBe(awakened ? '觉醒' : '5')
  expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  await wrapper.get('.ledger-huaji-value').trigger('click')
  expect(wrapper.get('[aria-label="快捷设置星级与觉醒"]').element.value).toBe(awakened ? 'awakening' : '5')
  expect(current.huaji.awakened).toBe(awakened)
})

it.each([null, false, true])('快捷觉醒：仅打开或修改其它养成字段不改写已存%s', async awakened => {
  const current = { level: 90, elite: 15, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened } }
  const wrapper = await openCardStarEditor(current)
  expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
  await wrapper.get('.ledger-inline-input').setValue('91')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.ledger-card-save').trigger('click'); await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch
  expect(patch.level).toBe(91)
  expect(patch).not.toHaveProperty('huaji')
  expect(current.huaji.awakened).toBe(awakened)
})

it.each([
  [{ ...operator, rarity: 3 }, 7, 7, false],
  [{ ...operator, rarity: 5, sp_of: 'base' }, 2, 7, true],
  [{ ...operator, rarity: 4, huaji_capabilities: { awakening_supported: false } }, 7, 7, true],
])('快捷觉醒：不支持的密探不提供入口，星级校正保留历史事实 %#', async (catalog, starLevel, stage, awakened) => {
  const current = { level: 90, elite: 15, starLevel, revision: 3, huaji: { owned: true, stage, awakened } }
  const wrapper = await openCardStarEditor(current, catalog)
  const select = wrapper.get('[aria-label="快捷设置星级与觉醒"]')
  expect(select.find('option[value="awakening"]').exists()).toBe(false)
  await select.setValue('3')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.ledger-card-save').trigger('click'); await flushPromises()
  const huaji = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.huaji
  expect(huaji.stage).toBe(13)
  if (awakened) expect(huaji).not.toHaveProperty('awakened')
  else expect(huaji.awakened).toBe(false)
})

it.each([500, 409])('快捷觉醒：保存失败%s保留草稿与版本，取消后恢复原记录', async status => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened: null } }
  const wrapper = await openCardStarEditor(current)
  await wrapper.get('[aria-label="快捷设置星级与觉醒"]').setValue('awakening')
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(Object.assign(new Error('synthetic save failure'), { status }))
  await wrapper.get('.ledger-card-save').trigger('click'); await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.find('.ledger-card-save').exists()).toBe(true)
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledTimes(1)
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch.expected_revision).toBe(3)
  expect(current.huaji.awakened).toBeNull()
  expect(wrapper.find('.ledger-submit-overlay.error').exists()).toBe(true)
  await wrapper.get('.ledger-card-cancel').trigger('click')
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(wrapper.find('.ledger-card-save').exists()).toBe(false)
  expect(wrapper.find('.ledger-submit-overlay').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).toHaveBeenCalledTimes(1)
})


it.each([null, false])('快捷扣料觉醒：五星%s预览只读，确认保留stage25并同步扣料，重复点击只执行一次', async awakened => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened } }
  getInventoryCurrent.mockImplementation(async ({ entityType }) => entityType === 'agent'
    ? [{ entity_type: 'agent', entries: { op: { count: 120 } } }]
    : [{ entity_type: 'item', entries: { zhuangjinboli: { count: 1 } } }])
  operatorApi.previewOperatorUpgrade.mockResolvedValueOnce({ dimension: 'awakening', available: true, from: 0, to: 1,
    operator_revision: 3, inventory_revision: 8, preview_token: 'awake-preview', requirements: [
      { entity_type: 'agent', id: 'op', required: 100, owned: 120, balance_after: 20 },
      { entity_type: 'item', id: 'zhuangjinboli', required: 1, owned: 1, balance_after: 0 },
    ] })
  let resolve
  operatorApi.executeOperatorUpgrade.mockImplementationOnce(() => new Promise(yes => { resolve = yes }))
  const wrapper = await openCardStarEditor(current, { ...operator, rarity: 4, huajiCapabilities: { awakening_upgrade_supported: true } })
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('120/100')
  await wrapper.get('.ledger-heart-stock').trigger('click'); await flushPromises()
  expect(operatorApi.previewOperatorUpgrade).toHaveBeenCalledWith(expect.objectContaining({ accountId: 'acc', dimension: 'awakening', target: 1, expectedOperatorRevision: 3 }))
  expect(wrapper.get('.ledger-upgrade-popover').text()).toContain('觉醒')
  expect(wrapper.get('.ledger-upgrade-popover').text()).toContain('装金玻璃')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  const confirm = wrapper.findAll('.ledger-upgrade-popover button').find(button => button.text() === '确认觉醒并扣除库存')
  await confirm.trigger('click')
  await confirm.trigger('click')
  expect(operatorApi.executeOperatorUpgrade).toHaveBeenCalledTimes(1)
  expect(operatorApi.executeOperatorUpgrade.mock.lastCall[0]).toMatchObject({ dimension: 'awakening', target: 1, expectedOperatorRevision: 3, expectedInventoryRevision: 8, previewToken: 'awake-preview' })
  resolve({ transaction_id: 'awake-tx', operator: { ...current, star_level: 25, revision: 4, huaji: { ...current.huaji, awakened: true } }, consumed: [
    { entity_type: 'agent', id: 'op', balance_after: 20 }, { entity_type: 'item', id: 'zhuangjinboli', balance_after: 0 },
  ] })
  await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.find('.ledger-heart-stock').exists()).toBe(false)
  expect(wrapper.find('.ledger-upgrade-popover').exists()).toBe(false)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each(['op', 'zhuangjinboli'])('快捷扣料觉醒：%s不足时展示缺口且不能确认', async missing => {
  const current = { level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened: false } }
  operatorApi.previewOperatorUpgrade.mockResolvedValueOnce({ dimension: 'awakening', available: false, from: 0, to: 1,
    operator_revision: 3, inventory_revision: 8, preview_token: 'lack-preview', requirements: [
      { entity_type: 'agent', id: 'op', required: 100, owned: missing === 'op' ? 99 : 100, balance_after: missing === 'op' ? -1 : 0 },
      { entity_type: 'item', id: 'zhuangjinboli', required: 1, owned: missing === 'zhuangjinboli' ? 0 : 1, balance_after: missing === 'zhuangjinboli' ? -1 : 0 },
    ] })
  const wrapper = await openCardStarEditor(current, { ...operator, rarity: 5, huajiCapabilities: { awakeningUpgradeSupported: true } })
  await wrapper.get('.ledger-heart-stock').trigger('click'); await flushPromises()
  expect(wrapper.get('.ledger-upgrade-popover .is-lack').text()).toContain(missing === 'op' ? '心纸' : '装金玻璃')
  expect(wrapper.findAll('.ledger-upgrade-popover button').some(button => button.text().includes('确认'))).toBe(false)
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})


const awakeningCurrent = () => ({ level: 100, elite: 17, starLevel: 25, revision: 3, huaji: { owned: true, stage: 25, awakened: false } })
const awakeningPreview = () => ({ dimension: 'awakening', available: true, from: 0, to: 1, operator_revision: 3,
  inventory_revision: 8, preview_token: 'awake-preview', requirements: [
    { entity_type: 'agent', id: 'op', required: 100, owned: 100, balance_after: 0 },
    { entity_type: 'item', id: 'zhuangjinboli', required: 1, owned: 1, balance_after: 0 },
  ] })
const awakeningCatalog = { ...operator, rarity: 4, huajiCapabilities: { awakening_upgrade_supported: true } }
const awakeningConfirm = wrapper => wrapper.findAll('.ledger-upgrade-popover button').find(button => button.text() === '确认觉醒并扣除库存')

it.each(['operator_state_stale', 'inventory_state_stale'])('快捷扣料觉醒：%s刷新预览后要求再次确认，不自动重扣', async code => {
  const current = awakeningCurrent()
  operatorApi.previewOperatorUpgrade.mockResolvedValue(awakeningPreview())
  operatorApi.executeOperatorUpgrade.mockRejectedValueOnce(Object.assign(new Error('stale'), { code }))
  const wrapper = await openCardStarEditor(current, awakeningCatalog)
  await wrapper.get('.ledger-heart-stock').trigger('click'); await flushPromises()
  await awakeningConfirm(wrapper).trigger('click'); await flushPromises()
  expect(operatorApi.executeOperatorUpgrade).toHaveBeenCalledTimes(1)
  expect(operatorApi.previewOperatorUpgrade).toHaveBeenCalledTimes(2)
  expect(awakeningConfirm(wrapper).exists()).toBe(true)
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('快捷扣料觉醒：服务错误保留状态，重试沿用同一幂等键', async () => {
  const current = awakeningCurrent()
  operatorApi.previewOperatorUpgrade.mockResolvedValue(awakeningPreview())
  operatorApi.executeOperatorUpgrade.mockRejectedValue(new Error('synthetic failure'))
  const wrapper = await openCardStarEditor(current, awakeningCatalog)
  await wrapper.get('.ledger-heart-stock').trigger('click'); await flushPromises()
  await awakeningConfirm(wrapper).trigger('click'); await flushPromises()
  await awakeningConfirm(wrapper).trigger('click'); await flushPromises()
  expect(operatorApi.executeOperatorUpgrade.mock.calls[1][0].idempotencyKey).toBe(operatorApi.executeOperatorUpgrade.mock.calls[0][0].idempotencyKey)
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('5')
  expect(wrapper.find('.ledger-upgrade-popover').exists()).toBe(true)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it.each(['preview', 'execute'])('快捷扣料觉醒：%s响应迟到不更新新账号', async phase => {
  operatorApi.listOperatorAccounts.mockResolvedValue([{ id: 'acc', game: '如鸢' }, { id: 'account-b', game: '如鸢' }])
  const current = awakeningCurrent()
  let resolve
  const pending = new Promise(yes => { resolve = yes })
  operatorApi.previewOperatorUpgrade.mockResolvedValue(awakeningPreview())
  if (phase === 'preview') operatorApi.previewOperatorUpgrade.mockReturnValueOnce(pending)
  else operatorApi.executeOperatorUpgrade.mockReturnValueOnce(pending)
  const wrapper = await openCardStarEditor(current, awakeningCatalog)
  await wrapper.get('.ledger-heart-stock').trigger('click'); await flushPromises()
  if (phase === 'execute') await awakeningConfirm(wrapper).trigger('click')
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 20, elite: 2, star_level: 1 } } }])
  activeAccount.id = 'account-b'; await flushPromises()
  resolve(phase === 'preview' ? awakeningPreview() : { transaction_id: 'old-account',
    operator: { ...current, huaji: { ...current.huaji, awakened: true }, revision: 4 }, consumed: [{ entity_type: 'agent', id: 'op', balance_after: 0 }] })
  await flushPromises()
  expect(wrapper.find('.ledger-upgrade-popover').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('已提升并扣除库存')
  expect(wrapper.get('.ledger-huaji-value').attributes('aria-label')).toContain('1 星')
  expect(operatorApi.executeOperatorUpgrade).toHaveBeenCalledTimes(phase === 'execute' ? 1 : 0)
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})


it.each([24, 25])('快捷觉醒通知：同步stage%s的状态与两种库存，重复通知不写库，其他账号通知忽略', async stage => {
  const current = { ...awakeningCurrent(), starLevel: stage, huaji: { owned: true, stage, awakened: false } }
  getInventoryCurrent.mockImplementation(async ({ entityType }) => entityType === 'agent'
    ? [{ entity_type: 'agent', entries: { op: { count: 120 } } }]
    : [{ entity_type: 'item', entries: { zhuangjinboli: { count: 1 } } }])
  const wrapper = await openCardStarEditor(current, awakeningCatalog)
  const event = { event: 'operator-upgrade', data: { account_id: 'acc', transaction_id: 'other-tab-awake',
    operator_id: 'op', dimension: 'awakening', from: 0, to: 1, operator_revision: 4, inventory_revision: 9,
    consumed: [{ entity_type: 'agent', id: 'op', balance_after: 20 }, { entity_type: 'item', id: 'zhuangjinboli', balance_after: 0 }],
  } }
  const handler = subscribeAccountEvents.mock.calls.at(-1)[0]
  handler({ ...event, data: { ...event.data, account_id: 'account-b' } }); await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').text()).not.toBe('觉醒')
  handler(event); await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(wrapper.find('.ledger-heart-stock').exists()).toBe(false)
  handler(event); await flushPromises()
  expect(wrapper.get('.ledger-huaji-value').text()).toBe('觉醒')
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  // 人工校正回五星不扣料，库存应保留事件回传余额。
  await wrapper.get('[aria-label="快捷设置星级与觉醒"]').setValue('5')
  expect(wrapper.get('.ledger-heart-stock').attributes('aria-label')).toContain('20/100')
})


it.each(['catalog', 'current', 'tracking'])('查看他人 BOX 全流程后保留名册 %s 标签、筛选、实例、账号及滚动', async tab => {
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  vi.spyOn(window, 'scrollY', 'get').mockReturnValue(560)
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  operatorApi.viewOperatorShare.mockResolvedValue({ game: '如鸢', entries: { op: { level: 50 } } })
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  const search = wrapper.get('.catalog-tools input[type="search"]')
  await search.setValue('测试密探')
  await wrapper.get('.catalog-tools .dossier-more').trigger('click')
  await wrapper.get('.catalog-tools .rarity-filter button:last-child').trigger('click')
  await wrapper.get('#operator-tab-' + tab).trigger('click'); await flushPromises()
  const catalog = wrapper.get('#operator-panel-catalog').element
  const before = catalog.innerHTML
  const selected = wrapper.get('#operator-tab-' + tab)
  const menu = wrapper.get('.roster-header .tool-more')
  await menu.get('summary').trigger('click')
  expect(menu.element.open).toBe(true)
  const entry = menu.get('.roster-view-box')
  entry.element.focus()
  navigation.push.mockClear(); navigation.replace.mockClear()
  await entry.trigger('click'); await flushPromises()
  expect(entry.attributes('aria-expanded')).toBe('true')
  const modal = new DOMWrapper(document.getElementById('operator-box-viewer'))
  await modal.get('input').setValue('/operator/share#code=' + codeA)
  await modal.get('form').trigger('submit'); await flushPromises()
  expect(modal.get('article[role="listitem"]').text()).toContain('测试密探')
  await modal.get('[aria-label="关闭查看他人 BOX"]').trigger('click'); await flushPromises()
  expect(document.getElementById('operator-box-viewer')).toBeNull()
  expect(entry.attributes('aria-expanded')).toBe('false')
  expect(selected.attributes('aria-selected')).toBe('true')
  expect(wrapper.get('#operator-panel-catalog').element).toBe(catalog)
  expect(catalog.innerHTML).toBe(before)
  expect(search.element.value).toBe('测试密探')
  expect(document.activeElement).toBe(menu.get('summary').element)
  expect(window.scrollTo).toHaveBeenLastCalledWith(0, 560)
  expect(activeAccount.id).toBe('acc')
  expect(activeAccount.set).not.toHaveBeenCalled()
  expect(navigation.push).not.toHaveBeenCalled(); expect(navigation.replace).not.toHaveBeenCalled()
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(operatorApi.importOperator).not.toHaveBeenCalled()
  expect(operatorApi.putOperatorGrowthTarget).not.toHaveBeenCalled()
})


it('90级突破独立读回，改等级再返回保留明确选择，不重签旧观测', async () => {
  const wrapper = await openEditor({ level: 90, elite: 15, revision: 7, level_breakthrough_stage: 9,
    huaji: { owned: true, stage: 1, awakened: false }, combat_stats: { observed_attack: 1234,
      observed_status: 'unverified', observed_inputs: { level: 90, level_breakthrough_stage: null } } })
  const checkbox = () => wrapper.get('.agent-editor .level-breakthrough-check input')
  expect(checkbox().element.checked).toBe(true)
  await checkbox().setValue(false)
  await wrapper.get('.agent-editor .level-grid input[max="100"]').setValue(91)
  expect(wrapper.find('.agent-editor .level-breakthrough-check').exists()).toBe(false)
  await wrapper.get('.agent-editor .level-grid input[max="100"]').setValue(90)
  expect(checkbox().element.checked).toBe(false)
  expect(checkbox().element.indeterminate).toBe(false)
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  const patch = operatorApi.patchOperatorCurrent.mock.lastCall[0].patch
  expect(patch).toMatchObject({ level: 90, level_breakthrough_stage: 8, expected_revision: 7 })
  expect(patch.combat_stats).not.toHaveProperty('observed_inputs')
  expect(patch.combat_stats).not.toHaveProperty('combat_input_signature')
  expect(operatorApi.executeOperatorUpgrade).not.toHaveBeenCalled()
})

it.each([undefined, 'base'])('历史未知突破在分区/等级切换后默认未突破，普通/SP保存默认值且不推断化极', async spOf => {
  const wrapper = await openEditor({ level: 90, elite: 15, revision: 3, level_breakthrough_stage: null,
    huaji: { owned: true, stage: null, awakened: null } }, { ...operator, sp_of: spOf })
  const level = wrapper.get('.agent-editor .level-grid input[max="100"]')
  expect(wrapper.get('.level-breakthrough-check input').element.checked).toBe(false)
  await level.setValue(89)
  expect(wrapper.find('.level-breakthrough-check').exists()).toBe(false)
  await level.setValue(90)
  await wrapper.get('[aria-controls="operator-editor-discs"]').trigger('click')
  await wrapper.get('[aria-controls="operator-editor-level"]').trigger('click')
  expect(wrapper.get('.level-breakthrough-check').text()).toBe('已突破')
  expect(wrapper.get('.level-breakthrough-check input').element.checked).toBe(false)
  operatorApi.patchOperatorCurrent.mockRejectedValueOnce(new Error('synthetic save failure'))
  await wrapper.get('.btn-save').trigger('click'); await flushPromises()
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).toMatchObject({ level: 90, level_breakthrough_stage: 8 })
  expect(operatorApi.patchOperatorCurrent.mock.lastCall[0].patch).not.toHaveProperty('huaji')
})

it('只修改星石也会在取消时确认，拒绝放弃保留原草稿', async () => {
  getCurrentStarState.mockResolvedValue({ generation: 0, entries: [{ instance_id: 'stone-a', kind: 'main', name: '天府', level: 10 }] })
  const wrapper = await openEditor({ level: 90, elite: 15, star_level: 1 })
  expect(wrapper.get('.btn-save').element.disabled).toBe(true)
  const starEditor = wrapper.getComponent({ name: 'StarLoadoutEditor' })
  starEditor.vm.$emit('update:draft-loadouts', { op: { main1: 'stone-a' } })
  await flushPromises()
  expect(wrapper.get('.btn-save').element.disabled).toBe(false)
  dialog.confirm.mockResolvedValueOnce(false)
  await wrapper.get('.btn-cancel').trigger('click'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledOnce()
  expect(wrapper.find('.agent-editor').exists()).toBe(true)
  expect(starEditor.props('draftLoadouts').op.main1).toBe('stone-a')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
  expect(putCurrentStarLoadout).not.toHaveBeenCalled()
})


it('信赖与传闻在名册内懒加载，草稿阻止取消的页签切换', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ account_id: 'acc', game: '如鸢', entries: { op: { elite: 1, level: 1, star_level: 1, huaji: { owned: true, stage: 1, awakened: false } } } }])
  relationshipApi.getRelationshipCatalog.mockResolvedValue({ game: '如鸢', version: 'test', operators: {} })
  relationshipApi.getRelationships.mockResolvedValue({ account_id: 'acc', game: '如鸢', catalog_version: 'test', revision: 0, entries: {} })
  const wrapper = renderPage(); await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  expect(relationshipApi.getRelationships).not.toHaveBeenCalled()
  await wrapper.get('#operator-tab-relationships').trigger('click')
  await vi.dynamicImportSettled(); await flushPromises()
  expect(wrapper.get('#operator-tab-relationships').attributes('aria-selected')).toBe('true')
  expect(wrapper.get('#operator-panel-relationships').text()).toContain('信赖与传闻')
  expect(relationshipApi.getRelationships).toHaveBeenCalledWith('acc')
  const panel = wrapper.get('#operator-panel-relationships')
  expect(panel.findAll('.operator-filter-dossier')).toHaveLength(1)
  expect(panel.find('.relationships-summary').exists()).toBe(false)
  expect(panel.find('.relationships-filters').exists()).toBe(false)
  await panel.get('input[type="search"]').setValue('不存在的密探')
  expect(panel.findAll('.rel-card')).toHaveLength(0)
  expect(panel.text()).toContain('没有符合当前筛选条件的密探')
  expect(wrapper.get('#operator-panel-current input[type="search"]').element.value).toBe('不存在的密探')
  await panel.get('.current-filter-reset').trigger('click')
  expect(panel.findAll('.rel-card')).toHaveLength(1)
  expect(panel.find('.relationships-exchange').exists()).toBe(false)
  const backupEntry = wrapper.findAll('.tool-more button').find(button => button.text() === '信赖与传闻备份')
  expect(backupEntry).toBeTruthy()
  await backupEntry.trigger('click'); await flushPromises()
  const backupDialog = new DOMWrapper(document.body)
  expect(backupDialog.get('[role="dialog"]').text()).toContain('信赖与传闻备份')
  await backupDialog.get('[aria-label="关闭信赖与传闻备份"]').trigger('click'); await flushPromises()
  const edit = panel.find('.rel-card-trigger')
  expect(edit).toBeTruthy()
  await edit.trigger('click'); await flushPromises()
  await new DOMWrapper(document.body).get('.rel-rumor-input').setValue('100')
  dialog.confirm.mockResolvedValueOnce(false)
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  expect(wrapper.get('#operator-tab-relationships').attributes('aria-selected')).toBe('true')
  dialog.confirm.mockResolvedValueOnce(true)
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  expect(wrapper.get('#operator-tab-current').attributes('aria-selected')).toBe('true')
})


it.each([
  ['普通用户', true, []],
  ['内测用户', true, ['unrelated:beta']],
  ['历史使用角色', true, []],
  ['未登录的旧权限缓存', false, ['operator_relationship:use']],
])('%s 的旧页签和链接不会挂载信赖与传闻或发起请求', async (_, loggedIn, permissions) => {
  auth.isLoggedIn = loggedIn
  auth.adminAccess = { roles: ['ARCHIVE_USER', 'OPERATOR_PANEL_USER'], permissions }
  localStorage.setItem('operator-tabs', 'relationships')
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 7 } } }])
  navigation.query = { tab: 'relationships' }
  const wrapper = renderPage(); await flushPromises()
  expect(localStorage.getItem('operator-tabs')).toBe('relationships')
  expect(wrapper.find('#operator-tab-relationships').exists()).toBe(false)
  expect(wrapper.find('#operator-panel-relationships').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('信赖与传闻备份')
  if (loggedIn) expect(wrapper.get('#operator-tab-catalog').attributes('aria-selected')).toBe('true')
  else expect(wrapper.get('.operator-entry-guide').text()).toContain('登录后使用密探名册')
  expect(relationshipApi.getRelationshipCatalog).not.toHaveBeenCalled()
  expect(relationshipApi.getRelationships).not.toHaveBeenCalled()
  expect(relationshipApi.patchRelationships).not.toHaveBeenCalled()
})

it('管理员信赖权限撤销时卸载面板并返回图鉴', async () => {
  relationshipApi.getRelationshipCatalog.mockResolvedValue({ game: '如鸢', version: 'test', operators: {} })
  relationshipApi.getRelationships.mockResolvedValue({ account_id: 'acc', game: '如鸢', revision: 0, entries: {} })
  const wrapper = renderPage(); await flushPromises()
  await wrapper.get('#operator-tab-relationships').trigger('click')
  await vi.dynamicImportSettled(); await flushPromises()
  expect(relationshipApi.getRelationships).toHaveBeenCalledWith('acc')
  auth.adminAccess = { permissions: [] }
  await flushPromises()
  expect(wrapper.find('#operator-tab-relationships').exists()).toBe(false)
  expect(wrapper.find('#operator-panel-relationships').exists()).toBe(false)
  expect(wrapper.get('#operator-tab-catalog').attributes('aria-selected')).toBe('true')
  expect(localStorage.getItem('operator-tabs')).toBe('relationships')
  expect(relationshipApi.patchRelationships).not.toHaveBeenCalled()
})

it('手机筛选弹层预览数量与应用后图鉴一致，取消标签恢复结果', async () => {
  installViewport(390)
  operatorApi.getOperatorCatalog.mockResolvedValue({ operators: [{ ...operator, prof: '阳' }, { ...operator, id: 'other', name: '另一位密探', prof: '阴' }] })
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  const tools = wrapper.get('.catalog-tools')
  await tools.get('.catalog-filter-trigger').trigger('click')
  const sheet = new DOMWrapper(document.querySelector('.catalog-filter-sheet'))
  await sheet.findAll('.pf-prof-row button').find(button => button.text() === '阳').trigger('click')
  expect(sheet.get('.apply').text()).toBe('查看 1 位密探')
  expect(tools.get('.current-filter-result').text()).toBe('2 / 2 位')
  await sheet.get('.apply').trigger('click')
  expect(tools.get('.current-filter-result').text()).toBe('1 / 2 位')
  await tools.get('[aria-label="取消属性 阳筛选"]').trigger('click')
  expect(tools.get('.current-filter-result').text()).toBe('2 / 2 位')
  expect(operatorApi.patchOperatorCurrent).not.toHaveBeenCalled()
})

it('信赖与传闻不展示快捷预设或命盘，也不继承养成命盘筛选结果', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  relationshipApi.getRelationshipCatalog.mockResolvedValue({ game: '如鸢', version: 'test', operators: {} })
  relationshipApi.getRelationships.mockResolvedValue({ account_id: 'acc', game: '如鸢', catalog_version: 'test', revision: 0, entries: {} })
  const wrapper = renderPage()
  await flushPromises()
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  const growth = wrapper.get('.growth-overview-filters').getComponent({ name: 'OperatorFilterDossier' })
  growth.vm.$emit('update:discStatusFilter', 'perfect'); await flushPromises()
  expect(growth.props('resultCount')).toBe(0)
  await wrapper.get('#operator-tab-relationships').trigger('click')
  await vi.dynamicImportSettled(); await flushPromises()
  const relationships = wrapper.get('#operator-panel-relationships')
  expect(relationships.find('.pf-disc-row').exists()).toBe(false)
  expect(relationships.find('.growth-filter-presets').exists()).toBe(false)
  expect(relationships.find('.current-growth-filter').exists()).toBe(true)
  expect(relationships.getComponent({ name: 'OperatorFilterDossier' }).props('resultCount')).toBe(1)
  expect(relationships.getComponent({ name: 'OperatorFilterDossier' }).props('hasFilters')).toBe(false)
  expect(growth.props('discStatusFilter')).toBe('perfect')
})

it('三页使用统一工具区，信赖弹层不含命盘或预设且确认不清空养成命盘选择', async () => {
  operatorApi.getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 1 } } }])
  relationshipApi.getRelationshipCatalog.mockResolvedValue({ game: '如鸢', version: 'test', operators: {} })
  relationshipApi.getRelationships.mockResolvedValue({ account_id: 'acc', game: '如鸢', catalog_version: 'test', revision: 0, entries: {} })
  const wrapper = renderPage({ attachTo: document.body })
  await flushPromises()
  expect(wrapper.get('.catalog-tools .operator-mobile-toolbar').exists()).toBe(true)
  await wrapper.get('#operator-tab-current').trigger('click'); await flushPromises()
  const growth = wrapper.get('.growth-overview-filters').getComponent({ name: 'OperatorFilterDossier' })
  expect(wrapper.get('.growth-overview-filters').classes()).toContain('operator-mobile-toolbar')
  growth.vm.$emit('update:discStatusFilter', 'perfect'); await flushPromises()
  await wrapper.get('#operator-tab-relationships').trigger('click')
  await vi.dynamicImportSettled(); await flushPromises()
  const tools = wrapper.get('.relationship-filters')
  expect(tools.classes()).toContain('operator-mobile-toolbar')
  await tools.get('.catalog-filter-trigger').trigger('click'); await flushPromises()
  const sheet = new DOMWrapper(document.querySelector('.catalog-filter-sheet'))
  expect(sheet.find('.pf-disc-row').exists()).toBe(false)
  expect(sheet.find('.growth-filter-presets').exists()).toBe(false)
  expect(sheet.find('.current-growth-filter').exists()).toBe(true)
  expect(sheet.get('.apply').text()).toBe('查看 1 位密探')
  await sheet.get('.apply').trigger('click'); await flushPromises()
  expect(growth.props('discStatusFilter')).toBe('perfect')
  expect(tools.getComponent({ name: 'OperatorFilterDossier' }).props('resultCount')).toBe(1)
})

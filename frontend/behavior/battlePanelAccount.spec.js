import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import BattlePanel from '../src/pages/tools/battle-panel.vue'
import { battlePanelAccountEntries } from '../src/utils/battlePanelAccount.js'
import { auth } from '../src/store/auth.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { listAccounts } from '../src/api/accounts.js'
import { getOperatorCatalog, getOperatorCurrent, getCurrentOperatorPanels, getBattlePanelCatalog, previewBattlePanel } from '../src/api/operator.js'
import { getCurrentStarState } from '../src/api/starState.js'
import { getCurrentStarLoadout } from '../src/api/starLoadout.js'
import { panelCloud } from '../test-support/battlePanelCloud.js'
import { dialog } from '../src/utils/dialog.js'

vi.mock('../src/store/auth.js', async () => ({ auth: (await import('vue')).reactive({ isLoggedIn: false, userInfo: null, adminAccess: null }) }))
vi.mock('../src/api/accounts.js', () => ({ listAccounts: vi.fn() }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn(), getOperatorCurrent: vi.fn(), getCurrentOperatorPanels: vi.fn(), getBattlePanelCatalog: vi.fn(), previewBattlePanel: vi.fn() }))
vi.mock('../src/api/starState.js', () => ({ getCurrentStarState: vi.fn() }))
vi.mock('../src/api/starLoadout.js', () => ({ getCurrentStarLoadout: vi.fn() }))
vi.mock('../src/api/battlePanelDrafts.js', async () => (await import('../test-support/battlePanelCloud.js')).panelCloud.api)
vi.mock('vue-router', () => ({ onBeforeRouteLeave: vi.fn() }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))

const operatorId = 'char_001_yangxiu'
const operators = [{ id: operatorId, name: '杨修', rarity: 5, prof: '阳', subProf: '神纪', games: ['代号鸢'] }]
const rule = { id: 1, name: '杨修', profession_label: '神纪', element_label: '阳', stone_elements: ['阳'], stages: [1, 7, 13, 19, 25], can_awaken: true,
  oddity_max: { 101: 2600, 102: 500, 103: 1500 }, discs: { 2: '最大生命中幅提升', 6: '攻击中幅提升' } }
const rules = {
  version: '测试', base_fields: [], operators: [rule], stones: [{ id: 9, slot: 'main', name: '武曲', quality: 5, max_level: 60 }],
  preview_options: { enemy_max: 5, counter_max: 4, counter_default: 2, entry_energy_default: 1 },
  oddity_fields: {
    101: { source: 'hp', scale: 1, label: '生命奇闻' },
    102: { source: 'attack', scale: 1, label: '攻击奇闻' },
    103: { source: 'special', scale: 100, label: '特殊奇闻' },
  },
}
const rawEntry = () => ({ level: 80, level_breakthrough_stage: 8, elite: 12, huaji: { owned: true, stage: 25, awakened: true },
  disc_loadouts: [{ discs: [{ ot_name: '最大生命中幅提升' }] }, { discs: [{ ot_name: '攻击中幅提升' }] }],
  star_stones: [{ type: 'main1', name: '天府', rarity: 'orange', level: 59 }],
  combat_stats: { manual_hp: 99999, manual_attack: 88888, oddities: { hp: { current: 2600 }, attack: { current: 450 }, special: { current: 12.5 } } } })
const current = id => [{ account_id: id, game: '代号鸢', entries: { [operatorId]: { ...rawEntry(), ...(id === 'b' ? { level: 60, level_breakthrough_stage: 6, elite: 10 } : {}) } } }]
const state = id => ({ account_id: id, generation: 7, inventory: [{ instance_id: 'stone-1', kind: 'main', name: '武曲', quality: 'orange', level: 36, breakthrough_stage: 3 }] })
const loadout = id => ({ account_id: id, generation: 7, loadouts: { [operatorId]: { main1: 'stone-1' } } })
const source = () => ({ catalog: operators, current: current('a'), state: state('a'), loadout: loadout('a'), account: { id: 'a', game: '代号鸢' } })
let wrapper
const page = () => wrapper = mount(BattlePanel, { global: { stubs: { IslandSidebar: true, CompactToolHeader: true } } })
// 选人面板改成挂在 body 上的弹层：先打开当前站位的选人弹层，再在弹层里挑人。
const picker = () => new DOMWrapper(document.body.querySelector('.bp-picker'))
const openPicker = () => wrapper.get('.bp-panel-empty').trigger('click')
const chooseMember = () => picker().get('.battle-picker-grid button').trigger('click')
const pick = async () => { await openPicker(); await chooseMember() }
const discButtons = () => wrapper.findAll('[aria-label="图鉴命盘"] button')
const level = () => wrapper.get('.bp-panel-build input[type=number]')
async function setPlansOpen(open) {
  const button = wrapper.get('.bp-panel-plan-btn')
  if (button.attributes('aria-expanded') !== String(open)) await button.trigger('click')
  expect(button.attributes('aria-expanded')).toBe(String(open))
}
const settle = async () => { await vi.advanceTimersByTimeAsync(300); await flushPromises() }

beforeEach(() => {
  vi.clearAllMocks()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  localStorage.clear(); panelCloud.reset()
  dialog.confirm.mockResolvedValue(false)
  auth.isLoggedIn = true; auth.userInfo = { id: 'user-1' }; activeAccount.set('a')
  listAccounts.mockResolvedValue([{ id: 'a', game: '代号鸢' }, { id: 'b', game: '代号鸢' }])
  getOperatorCatalog.mockResolvedValue({ operators })
  getOperatorCurrent.mockImplementation(async ({ accountId }) => current(accountId))
  getCurrentStarState.mockImplementation(async id => state(id))
  getCurrentStarLoadout.mockImplementation(async id => loadout(id))
  getBattlePanelCatalog.mockResolvedValue(rules)
  previewBattlePanel.mockResolvedValue([{ branch: 'none', notes: [], shared_shield: 0, members: [] }])
})
afterEach(() => { wrapper?.unmount(); wrapper = null; vi.useRealTimers() })

it('从已招募头像带入真实养成、奇闻和装备，切换两套图鉴命盘，不把名册攻血重复计入', async () => {
  const rows = current('a'), before = structuredClone(rows)
  getOperatorCurrent.mockResolvedValue(rows)
  page(); await flushPromises(); vi.useFakeTimers()
  await openPicker(); await flushPromises()
  expect(picker().get('.slot-count').text()).toBe('Lv80')
  await chooseMember(); await settle()
  expect(previewBattlePanel.mock.lastCall[0].members[0]).toMatchObject({ id: 1, pos: 1, level: 80, breakthrough: 8, potential: 12, star: 25, awakened: true,
    discs: [2], oddities: { 101: 2600, 102: 450, 103: 1250 }, stones: [{ id: 9, level: 36, breakthrough: 3 }], base_override: null })
  expect(JSON.stringify(previewBattlePanel.mock.lastCall[0])).not.toContain('99999')
  expect(getCurrentOperatorPanels).not.toHaveBeenCalled()
  await discButtons()[1].trigger('click'); await settle()
  expect(previewBattlePanel.mock.lastCall[0].members[0].discs).toEqual([6])
  expect(rows).toEqual(before)
})

it('各账号保留独立试算草稿，返回旧账号不会覆盖手动修改，退出登录清掉私有草稿', async () => {
  page(); await flushPromises(); vi.useFakeTimers(); await pick()
  await level().setValue(81); await settle()
  activeAccount.set('b'); await flushPromises()
  expect(wrapper.find('.bp-panel-card').exists()).toBe(false)
  await pick(); await settle()
  expect(previewBattlePanel.mock.lastCall[0].members[0].level).toBe(60)
  activeAccount.set('a'); await flushPromises(); await settle()
  expect(level().element.value).toBe('81')
  expect(previewBattlePanel.mock.lastCall[0].members[0].level).toBe(81)
  await wrapper.get('.bp-panel-source .bp-panel-link').trigger('click'); await settle()
  expect(previewBattlePanel.mock.lastCall[0].members[0].level).toBe(80)
  auth.isLoggedIn = false; await flushPromises()
  expect(wrapper.find('.bp-panel-card').exists()).toBe(false)
  expect(wrapper.find('.bp-row-detail').exists()).toBe(false)
  await openPicker()
  expect(picker().find('.slot-count').exists()).toBe(false)
})

it('延迟返回的账号数据不能进入另一个账号，错误归属的响应拒绝带入', async () => {
  let finish
  getOperatorCurrent.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  page(); await flushPromises()
  await openPicker(); await flushPromises()
  expect(picker().get('.battle-picker-grid button').attributes('disabled')).toBeDefined()
  activeAccount.set('b'); await flushPromises()
  finish(current('a')); await flushPromises(); vi.useFakeTimers(); await pick(); await settle()
  expect(previewBattlePanel.mock.lastCall[0].members[0].level).toBe(60)
  getOperatorCurrent.mockResolvedValueOnce(current('a'))
  await setPlansOpen(true)
  await wrapper.get('.bp-panel-plan-footer button').trigger('click'); await flushPromises()
  expect(wrapper.get('.bp-panel-notice[role=alert]').text()).toContain('当前账号')
  expect(wrapper.find('.bp-panel-source .bp-panel-link').exists()).toBe(false)
  expect(level().element.value).toBe('60')
})

it('缺失养成和整十级突破保持待确认，未对应命盘不会静默漏算', async () => {
  const rows = current('a'), entry = rows[0].entries[operatorId]
  delete entry.level_breakthrough_stage
  entry.huaji.awakened = null
  delete entry.combat_stats.oddities.hp
  entry.disc_loadouts[0].discs = [{ ot_name: '资料未对应的词条' }]
  getOperatorCurrent.mockResolvedValue(rows)
  page(); await flushPromises(); vi.useFakeTimers(); await pick(); await settle()
  expect(previewBattlePanel).not.toHaveBeenCalled()
  expect(discButtons().map(button => button.attributes('aria-pressed'))).toEqual(['true', 'false'])
  expect(wrapper.get('.bp-panel-build [role=alert]').text()).toContain('资料未对应的词条')
  const snapshot = source()
  snapshot.current = rows
  snapshot.state.inventory[0].level = 40
  snapshot.state.inventory[0].breakthrough_stage = null
  const imported = battlePanelAccountEntries(snapshot, rules)[0]
  expect(imported.member).toMatchObject({ breakthrough: null, awakened: null, oddities: { 101: null }, stones: [{ breakthrough: null }] })
  expect(imported.discLoadouts[0].missing).toEqual(['资料未对应的词条'])
})

it('拒绝跨账号与跨版本星石，显式卸装不回退到旧星石，其他游戏不套用港服规则', () => {
  const a = source()
  a.loadout.loadouts[operatorId] = {}
  expect(battlePanelAccountEntries(a, rules)[0].member.stones).toEqual([])
  a.loadout.account_id = 'b'
  expect(() => battlePanelAccountEntries(a, rules)).toThrow('当前账号')
  a.loadout.account_id = 'a'; a.loadout.generation = 8
  expect(() => battlePanelAccountEntries(a, rules)).toThrow('版本')
  a.account.game = '如鸢'
  expect(battlePanelAccountEntries(a, rules)).toEqual([])
})

it('读取验收文件期间切换账号，旧文件不能进入新账号工作区', async () => {
  page(); await flushPromises()
  let finish
  await wrapper.get('.bp-panel-foot summary').trigger('click')
  const input = wrapper.get('.bp-panel-foot input[type=file]')
  Object.defineProperty(input.element, 'files', { value: [{ size: 200, text: () => new Promise(resolve => { finish = resolve }) }] })
  await input.trigger('change')
  activeAccount.set('b'); await flushPromises()
  finish(JSON.stringify({ format: 'yuanhub-battle-cases-v1', cases: [{ title: 'A 的验收数据', input: { members: [{ id: 1, pos: 1, discs: [], stones: [], oddities: {} }] } }] }))
  await flushPromises()
  expect(wrapper.find('.bp-panel-foot select').exists()).toBe(false)
  expect(wrapper.find('.bp-panel-card').exists()).toBe(false)
})

it('草稿箱复制和切换恢复完整配队，清除设备缓存后仍从云端恢复，删除需要确认', async () => {
  page(); await flushPromises(); vi.useFakeTimers(); await pick()
  const action = name => wrapper.findAll('.bp-panel-plan-actions button').find(button => button.text() === name)
  const plans = () => wrapper.findAll('.bp-panel-plan-list button')
  await setPlansOpen(true)
  await wrapper.get('.bp-panel-rename input').setValue('张角验算队')
  await setPlansOpen(false)
  await level().setValue(81)
  await discButtons()[1].trigger('click')
  await wrapper.get('[aria-label="增加敌方人数"]').trigger('click')
  await wrapper.get('[aria-label="增加敌方人数"]').trigger('click')
  await vi.advanceTimersByTimeAsync(1600); await flushPromises()
  await setPlansOpen(true)
  expect(wrapper.get('.bp-panel-plan-list [aria-current="true"]').text()).toBe('张角验算队')
  await action('复制').trigger('click'); await flushPromises()
  expect(wrapper.get('.bp-panel-plan-btn strong').text()).toBe('张角验算队（副本）')
  await setPlansOpen(false)
  await level().setValue(91)
  await setPlansOpen(true)
  expect(plans().map(button => button.text()).sort()).toEqual(['张角验算队', '张角验算队（副本）'])
  await plans().find(button => button.text() === '张角验算队').trigger('click'); await flushPromises(); await settle()
  expect(previewBattlePanel.mock.lastCall[0]).toMatchObject({ enemies: 3, members: [{ level: 81, discs: [6], stones: [{ id: 9, level: 36, breakthrough: 3 }] }] })
  wrapper.unmount(); await flushPromises(); localStorage.clear()
  page(); await flushPromises(); await settle()
  expect(level().element.value).toBe('81')
  await setPlansOpen(true)
  await action('删除').trigger('click'); await flushPromises()
  expect(panelCloud.rows.size).toBe(2)
  expect(dialog.confirm).toHaveBeenCalledOnce()
  dialog.confirm.mockResolvedValueOnce(true)
  await setPlansOpen(true)
  await action('删除').trigger('click'); await flushPromises()
  expect(panelCloud.rows.size).toBe(1)
  expect(level().element.value).toBe('91')
})

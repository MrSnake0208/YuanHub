import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import BattlePanel from '../src/pages/tools/battle-panel.vue'
import BattleMemberPicker from '../src/components/work/BattleMemberPicker.vue'
import { getBattlePanelCatalog, previewBattlePanel } from '../src/api/operator.js'

vi.mock('../src/api/operator.js', () => ({ getBattlePanelCatalog: vi.fn(), previewBattlePanel: vi.fn() }))
vi.mock('vue-router', () => ({ onBeforeRouteLeave: vi.fn() }))
beforeEach(() => {
  localStorage.clear()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
})
vi.mock('../src/composables/useBattleAccountSource.js', async () => {
  const { ref } = await import('vue')
  return { useBattleAccountSource: () => ({ userId: ref(''), account: ref(null), accounts: ref([]), accountsLoading: ref(false), accountError: ref(''), loadAccounts: vi.fn(),
    catalog: ref([]), catalogError: ref(''), loadCatalog: vi.fn(), snapshot: ref(null), scope: ref('["","",""]'), loading: ref(false), loaded: ref(false), error: ref(''), readAccount: vi.fn() }) }
})
const catalog = {
  version: '测试', base_fields: [], oddity_fields: {}, stones: [],
  preview_options: { enemy_max: 5, counter_max: 4, counter_default: 2, entry_energy_default: 1 },
  operators: [
    { id: 1, name: '甲', profession_label: '破军', element_label: '地', stone_elements: ['地'], stages: [1, 7], discs: { 2: '最大生命中幅提升' }, oddity_max: {} },
    { id: 2, name: '乙', profession_label: '龙盾', element_label: '水', stone_elements: ['水'], stages: [1, 7], discs: {}, oddity_max: {} },
  ],
}
const mountPanel = () => mount(BattlePanel, { global: { stubs: { IslandSidebar: true, CompactToolHeader: true, teleport: true } } })
const pick = (wrapper, name) => wrapper.findAll('.bp-picker .battle-picker-grid button').find(button => button.get('.slot-name').text() === name).trigger('click')
it('摘要同时呈现当前生命与上限，未知和零值各自保留', async () => {
  const operators = [1, 2, 3].map(id => ({ ...catalog.operators[0], id, name: '密探' + id }))
  getBattlePanelCatalog.mockResolvedValue({ ...catalog, operators })
  previewBattlePanel.mockImplementation(async input => [{
    branch: 'none', notes: [], shared_shield: 0,
    members: input.members.map(m => ({ ...m, name: '密探' + m.id, max_hp: m.id * 101, attack: 300,
      current_hp: [12, null, 0][m.id - 1], shield: 0, energy_gain: 0, attributes: {}, statuses: [], contributions: [], talents: [] })),
  }])
  const wrapper = mountPanel()
  try {
    await flushPromises()
    vi.useFakeTimers()
    for (let i = 0; i < 3; i++) {
      await wrapper.findAll('.bp-panel-rail button')[i].trigger('click')
      await pick(wrapper, '密探' + (i + 1))
    }
    await vi.advanceTimersByTimeAsync(300)
    await flushPromises()
    const hp = wrapper.findAll('.bp-row-stats .bp-row-stat:first-child')
    expect(hp.map(cell => cell.get('strong').text())).toEqual(['12', '待实测', '0'])
    expect(hp.map(cell => cell.get('small:last-child').text())).toEqual(['上限 101', '上限 202', '上限 303'])
  } finally { wrapper.unmount(); vi.useRealTimers() }
})

it('选择、换位、命盘与整十级突破使用最新输入自动预测', async () => {
  getBattlePanelCatalog.mockResolvedValue(catalog)
  previewBattlePanel.mockImplementation(async input => [{
    branch: 'none', notes: [], shared_shield: 0,
    members: input.members.map(m => ({ ...m, name: catalog.operators.find(o => o.id === m.id).name, max_hp: 1234, attack: 300,
      current_hp: 1234, shield: 0, energy_gain: 0, attributes: {}, statuses: [], contributions: [], talents: [] })),
  }])
  const wrapper = mountPanel()
  try {
    await flushPromises()
    vi.useFakeTimers()
    const settle = async () => { await vi.advanceTimersByTimeAsync(300); await flushPromises() }
    await wrapper.get('.bp-workbench-add').trigger('click')
    await pick(wrapper, '甲')
    await wrapper.get('.bp-panel-discs input').setValue(true)
    await wrapper.findAll('.bp-panel-rail button')[1].trigger('click')
    await pick(wrapper, '乙')
    await wrapper.get('[aria-label="与目标站位互换"]').setValue('1')
    await settle()
    const last = () => previewBattlePanel.mock.lastCall[0].members
    expect(last().map(m => [m.id, m.pos, m.discs])).toEqual([[2, 1, []], [1, 2, [2]]])
    expect(wrapper.findAll('.bp-row-detail')).toHaveLength(2)
    await wrapper.get('.bp-panel-build input[type=number]').setValue(10)
    expect(wrapper.text()).toContain('请选择等级突破次数')
    expect(wrapper.find('.bp-row-detail').exists()).toBe(false)
    await wrapper.get('.bp-panel-build select').setValue('1')
    await settle()
    expect(last()[0]).toMatchObject({ level: 10, breakthrough: 1 })
  } finally { wrapper.unmount(); vi.useRealTimers() }
})

it('载入验收文件仅发送所选队伍输入，历史观测不参与预测', async () => {
  getBattlePanelCatalog.mockResolvedValue(catalog)
  previewBattlePanel.mockResolvedValue([{ branch: 'none', members: [], shared_shield: 0, notes: [] }])
  const m = { id: 2, pos: 1, level: 1, breakthrough: 0, potential: 1, star: 1, awakened: false, discs: [], stones: [], oddities: {} }
  const ally = { ...m, id: 1, pos: 2 }
  const file = { format: 'yuanhub-battle-cases-v1', cases: [
    { title: '旧跳位队', input: { members: [m, { ...ally, pos: 3 }] } },
    { title: '实录队', input: { members: [ally, m], enemies: 3 }, observed: [{ attack: 9999 }] },
  ] }
  const wrapper = mountPanel()
  try {
    await flushPromises()
    vi.useFakeTimers()
    await wrapper.get('.bp-panel-foot summary').trigger('click')
    const input = wrapper.get('.bp-panel-foot input[type=file]')
    Object.defineProperty(input.element, 'files', { value: [{ size: 400, text: async () => JSON.stringify(file) }] })
    await input.trigger('change')
    await flushPromises()
    expect(wrapper.get('.bp-panel-notice[role=alert]').text()).toContain('旧跳位队')
    expect(wrapper.findAll('.bp-panel-foot option').map(el => el.text())).toEqual(['实录队'])
    await wrapper.get('.bp-panel-foot button').trigger('click')
    await vi.advanceTimersByTimeAsync(300)
    await flushPromises()
    const body = previewBattlePanel.mock.lastCall[0]
    expect(body.members).toHaveLength(2)
    expect(body.members[0]).toMatchObject(m)
    expect(body.members[1]).toMatchObject(ally)
    expect(body.enemies).toBe(3)
    expect(JSON.stringify(body)).not.toContain('9999')
  } finally { wrapper.unmount(); vi.useRealTimers() }
})

it('按队尾逐位上阵，撤下中间成员和队长后依次前移', async () => {
  const operators = Array.from({ length: 5 }, (_, i) => ({ ...catalog.operators[0], id: i + 1, name: '密探' + (i + 1) }))
  getBattlePanelCatalog.mockResolvedValue({ ...catalog, operators })
  previewBattlePanel.mockResolvedValue([{ branch: 'none', notes: [], shared_shield: 0, members: [] }])
  const wrapper = mountPanel()
  try {
    await flushPromises()
    vi.useFakeTimers()
    const buttons = () => wrapper.findAll('.bp-panel-rail button')
    for (let i = 0; i < 5; i++) {
      expect(buttons()).toHaveLength(i + 1)
      await buttons()[i].trigger('click')
      await pick(wrapper, '密探' + (i + 1))
      if (i === 2) await wrapper.get('.bp-panel-discs input').setValue(true)
    }
    expect(buttons()).toHaveLength(5)
    await buttons()[1].trigger('click')
    await wrapper.get('.bp-panel-actions [aria-label^="撤下"]').trigger('click')
    expect(wrapper.get('.bp-panel-card h3').text()).toBe('密探3')
    expect(wrapper.findAll('.bp-panel-swap option')).toHaveLength(4)
    await buttons()[0].trigger('click')
    await wrapper.get('.bp-panel-actions [aria-label^="撤下"]').trigger('click')
    await vi.advanceTimersByTimeAsync(300)
    await flushPromises()
    expect(previewBattlePanel.mock.lastCall[0].members.map(m => [m.id, m.pos, m.discs])).toEqual([[3, 1, [2]], [4, 2, []], [5, 3, []]])
    expect(buttons()).toHaveLength(4)
  } finally { wrapper.unmount(); vi.useRealTimers() }
})

it('头像选择器支持筛选和拼音，换人、移至队尾和重新上阵保留养成且不留空位', async () => {
  const operators = ['杨修', '阿蝉', '新增密探'].map((name, i) => ({ ...catalog.operators[0], id: i + 1, name }))
  getBattlePanelCatalog.mockResolvedValue({ ...catalog, operators })
  previewBattlePanel.mockResolvedValue([{ branch: 'none', notes: [], shared_shield: 0, members: [] }])
  const wrapper = mountPanel()
  try {
    await flushPromises()
    vi.useFakeTimers()
    await wrapper.get('.bp-workbench-add').trigger('click')
    const names = () => wrapper.findAll('.bp-picker .slot-name').map(item => item.text())
    const settle = async () => { await vi.advanceTimersByTimeAsync(300); await flushPromises() }
    const last = () => previewBattlePanel.mock.lastCall[0].members.map(m => [m.id, m.pos, m.level, m.discs])
    expect(names().sort()).toEqual(['杨修', '阿蝉', '新增密探'].sort())
    expect(wrapper.find('.battle-custom-toggle').exists()).toBe(false)
    await wrapper.get('.battle-picker-source > button').trigger('click')
    await wrapper.get('[aria-label="按品质筛选"]').findAll('button').find(button => button.text() === '绝密').trigger('click')
    expect(names()).toEqual(['杨修'])
    await wrapper.findAll('.bp-picker button').find(button => button.text() === '清除').trigger('click')
    expect(names().sort()).toEqual(['杨修', '阿蝉', '新增密探'].sort())
    await wrapper.get('[aria-label="搜索密探"]').setValue('不存在的密探')
    expect(names()).toEqual([])
    expect(wrapper.find('.battle-picker-empty button').exists()).toBe(false)
    await wrapper.get('[aria-label="搜索密探"]').setValue('yx')
    expect(names()).toEqual(['杨修'])
    await pick(wrapper, '杨修')
    await wrapper.get('.bp-panel-build input[type=number]').setValue(9)
    await wrapper.get('.bp-panel-discs input').setValue(true)
    await wrapper.findAll('.bp-panel-rail button')[1].trigger('click')
    await pick(wrapper, '阿蝉')
    await wrapper.get('.bp-panel-build input[type=number]').setValue(19)
    await wrapper.findAll('.bp-panel-rail button')[0].trigger('click')
    await wrapper.get('.bp-panel-actions [aria-haspopup="dialog"]').trigger('click')
    await pick(wrapper, '阿蝉')
    await settle()
    expect(last()).toEqual([[2, 1, 19, []], [1, 2, 9, [2]]])
    await wrapper.get('.bp-panel-actions [aria-haspopup="dialog"]').trigger('click')
    await wrapper.get('.bp-panel-sheet [aria-label="关闭"]').trigger('click')
    expect(wrapper.get('.bp-panel-build input[type=number]').element.value).toBe('19')
    await wrapper.findAll('.bp-panel-rail button')[2].trigger('click')
    await pick(wrapper, '阿蝉')
    await settle()
    expect(last()).toEqual([[1, 1, 9, [2]], [2, 2, 19, []]])
    expect(wrapper.findAll('.bp-panel-rail button')).toHaveLength(3)
    await wrapper.get('.bp-panel-actions [aria-label^="撤下"]').trigger('click')
    await wrapper.get('.bp-workbench-add').trigger('click')
    await pick(wrapper, '阿蝉')
    await settle()
    expect(last()).toEqual([[1, 1, 9, [2]], [2, 2, 19, []]])
  } finally { wrapper.unmount(); vi.useRealTimers() }
})

it('配队与操作表沿用的选择器默认保留账号筛选和自定义名称', async () => {
  const wrapper = mount(BattleMemberPicker, { props: { agents: [], filters: { recruit: 'all', rarity: 'all', prof: 'all', subProf: 'all' }, slot: 0 } })
  try {
    expect(wrapper.find('.battle-recruit-filter').exists()).toBe(true)
    await wrapper.get('.battle-custom-name input').setValue('自定义密探')
    await wrapper.get('.battle-custom-name').trigger('submit')
    expect(wrapper.emitted('choose')).toEqual([['自定义密探']])
  } finally { wrapper.unmount() }
})

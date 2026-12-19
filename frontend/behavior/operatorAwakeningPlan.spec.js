import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { ChevronUp, CircleAlert } from '@lucide/vue'
import Tracker from '../src/components/operator/OperatorGrowthTracker.vue'
import * as plannerApi from '../src/api/operatorPlanner.js'
import { getOperatorGrowthTargets, putOperatorGrowthTarget } from '../src/api/operator.js'
import { getCurrent, listRecords } from '../src/api/inventory.js'
import { PLANNER_RULES } from '../src/data/cultivationPlanner.js'
import { installViewport } from '../test-support/viewport.js'
import { calculateXiuweiRequirements } from '../src/data/operatorRequirements.js'

vi.mock('../src/api/operatorPlanner.js', async importOriginal => {
  const actual = await importOriginal(); return Object.fromEntries(Object.keys(actual).map(key => [key, vi.fn()]))
})
vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: true } }))
vi.mock('../src/api/operator.js', () => ({
  getOperatorGrowthTargets: vi.fn(), putOperatorGrowthTarget: vi.fn(), putOperatorReserveWorkspace: vi.fn(),
  getOperatorReserveWorkspace: vi.fn(async account => ({ schema_version: 1, account_id: account, revision: 0, active_plan_id: null, plans: [] }))
}))
vi.mock('../src/api/inventory.js', () => ({ getCatalog: async () => ({ entities: [] }), getCurrent: vi.fn(), listRecords: vi.fn() }))
vi.mock('../src/store/accountEvents.js', () => ({ subscribeAccountEvents: () => () => {} }))
const wrappers = []
const huaji = (stage = 25, awakened = null) => ({ owned: true, stage, awakened })
const target = facts => ({ level: 100, elite: 17, huaji: facts })
const workspace = (source = 'custom', facts = huaji()) => ({ schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: source === 'custom' ? 'plan' : 'favorites',
  plans: [{ id: source === 'custom' ? 'plan' : 'favorites', name: '测试清单', source, operator_ids: ['op'], excluded_operator_ids: [], targets: source === 'custom' ? { op: target(facts) } : {} }] })
beforeEach(() => {
  vi.resetAllMocks()
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace())
  plannerApi.putTrainingWorkspace.mockImplementation(async (account, body) => ({ ...body, account_id: account, revision: 2 }))
  plannerApi.getStaminaSchedule.mockResolvedValue({ schema_version: 1, rules_version: PLANNER_RULES.version, account_id: 'acc', revision: 0 })
  getOperatorGrowthTargets.mockResolvedValue({ items: [{ operator_id: 'op', revision: 3, ...target(huaji()) }] })
  putOperatorGrowthTarget.mockImplementation(async ({ operatorId, target: body }) => ({ ...body, operator_id: operatorId, revision: 4 }))
  getCurrent.mockResolvedValue([]); listRecords.mockResolvedValue({ items: [] })
})
afterEach(() => { wrappers.splice(0).forEach(wrapper => wrapper.unmount()) })
async function render(facts = huaji(), catalog = {}, extra = {}) {
  const wrapper = mount(Tracker, { attachTo: document.body, props: { accountId: 'acc', isLoggedIn: true, reserveAllowed: true, favoriteIds: new Set(['op']), quickUpgrade: vi.fn(),
    catalogEntries: [{ id: 'op', name: '测试密探', rarity: 4, prof: '风', subProf: '神纪', ...catalog }],
    currentEntries: [{ id: 'op', level: 100, elite: 17, starLevel: 25, huaji: facts }], ...extra },
    global: { stubs: { PlannerExactOptimizer: true, teleport: true } } })
  wrappers.push(wrapper); await flushPromises()
  const rosterView = wrapper.find('[aria-controls="planner-roster-view"]')
  if (rosterView.exists()) {
    await rosterView.trigger('click')
    await flushPromises()
    if (wrapper.find('.gp-done-fold').exists()) await wrapper.get('.gp-done-fold').trigger('click')
  }
  return wrapper
}
async function choose(wrapper, value) {
  await wrapper.get('.tracker-star-trigger').trigger('click'); await flushPromises()
  await wrapper.get('[aria-label="目标星级"]').setValue(value)
}
async function save(wrapper) {
  await wrapper.findAll('.tracker-popover-actions button').find(button => /保存目标/.test(button.text())).trigger('click')
  await flushPromises()
}

it('多密探紧凑列表保留独立目标和完整材料，切换宽度不重建输入', async () => {
  const viewport = installViewport(1440)
  const catalogEntries = ['陈登', '阿蝉', '史子眇', '夏侯惇'].map((name, index) => ({ id: index ? 'op' + index : 'op', name, rarity: 4, prof: '风', subProf: '神纪' }))
  const ids = catalogEntries.map(row => row.id)
  const plan = workspace()
  plan.plans[0].operator_ids = ids
  plan.plans[0].targets = Object.fromEntries(ids.map(id => [id, target(huaji())]))
  plannerApi.getTrainingWorkspace.mockResolvedValue(plan)
  const wrapper = await render(huaji(), {}, { catalogEntries,
    currentEntries: ids.map(id => ({ id, level: 90, elite: 15, starLevel: 25, huaji: huaji() })),
  })
  expect(wrapper.get('[aria-controls="planner-roster-view"]').text()).toBe('密探 4')
  const rows = wrapper.findAll('.growth-card')
  expect(rows).toHaveLength(4)
  expect(rows.map(row => row.get('h3').text())).toEqual(catalogEntries.map(row => row.name))
  expect(rows[0].findAll('.growth-overview-progress .growth-track i').slice(0, 2).map(bar => bar.element.style.width)).toEqual(['90%', '88%'])
  expect(rows[0].get('.growth-overview-huaji').text()).toContain('化极')
  expect(rows[0].get('.growth-row-detail').isVisible()).toBe(false)
  await rows[0].get('.growth-details-toggle').trigger('click')
  expect(rows[0].get('.growth-row-detail').isVisible()).toBe(true)
  const input = rows[0].get('[aria-label="陈登的目标等级"]')
  await input.setValue('95'); await flushPromises()
  const targets = plannerApi.putTrainingWorkspace.mock.lastCall[1].plans[0].targets
  expect(targets.op.level).toBe(95)
  expect(targets.op1.level).toBe(100)
  const details = rows[0].get('.growth-row-materials')
  details.element.open = true
  await details.trigger('toggle')
  expect(details.get('tbody tr').text()).toContain('经验')
  expect(details.get('tbody tr .shortage').text()).not.toBe('0')
  viewport.resize(390); await flushPromises()
  const tools = wrapper.get('[aria-controls="planner-tools-actions"]')
  await tools.trigger('click')
  expect(tools.attributes('aria-expanded')).toBe('true')
  expect(wrapper.get('#planner-tools-actions').isVisible()).toBe(true)
  await tools.trigger('keydown', { key: 'Escape' })
  expect(tools.attributes('aria-expanded')).toBe('false')
  expect(document.activeElement).toBe(tools.element)
  await wrapper.get('[aria-controls="planner-reserve-view"]').trigger('click')
  await flushPromises()
  expect(wrapper.get('#planner-reserve-view .capacity-panel').isVisible()).toBe(true)
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click')
  await flushPromises()
  expect(rows[0].get('[aria-label="陈登的目标等级"]').element).toBe(input.element)
  expect(input.element.value).toBe('95')
  expect(details.element.open).toBe(true)
  await wrapper.get('[aria-controls="planner-daily-view"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#planner-roster-view').isVisible()).toBe(false)
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-controls="planner-roster-view"]').attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('#planner-roster-view').isVisible()).toBe(true)
  expect(input.element.value).toBe('95')
  expect(rows[1].get('[aria-label="阿蝉的目标等级"]').element.value).toBe('100')
  await rows[0].get('.growth-details-toggle').trigger('click')
  expect(rows[0].get('.growth-row-detail').isVisible()).toBe(false)
  await rows[0].get('.growth-details-toggle').trigger('click')
  expect(rows[0].get('[aria-label="陈登的目标等级"]').element).toBe(input.element)
  expect(details.element.open).toBe(true)
})

it.each([
  [90, 15, '升到 Lv91 缺材料'],
  [70, 10, '升到 Lv71 缺材料'],
  [100, 17, '已达目标'],
])('清单按真实进度给出下一步：等级%i／修为%i', async (level, elite, title) => {
  const quickUpgrade = vi.fn()
  const wrapper = await render(huaji(25, true), {}, {
    quickUpgrade, currentEntries: [{ id: 'op', level, elite, starLevel: 25, huaji: huaji(25, true) }],
  })
  expect(wrapper.get('.growth-next-step strong').text()).toBe(title)
  if (level < 100) expect(wrapper.get('.growth-next-step p').text()).toContain('经验')
  expect(wrapper.get('.growth-overview-progress').findAll('.growth-track')).toHaveLength(3)
  const input = wrapper.get('[aria-label="测试密探的目标等级"]')
  await wrapper.get('.growth-overview-actions .ledger-popover-trigger').trigger('click')
  if (level < 100) {
    expect(quickUpgrade).toHaveBeenCalledWith(expect.objectContaining({ id: 'op' }), 'level', level + 1)
    await wrapper.get('.growth-details-toggle').trigger('click')
  }
  expect(wrapper.get('.growth-row-detail').isVisible()).toBe(true)
  expect(wrapper.get('[aria-label="测试密探的目标等级"]').element).toBe(input.element)
  if (level < 100) expect(wrapper.get('.growth-row-materials summary').text()).toContain('缺')
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
})

it('主操作复用修为升级预览，备注或提升保存期间不能收起详情', async () => {
  const quickUpgrade = vi.fn()
  const items = calculateXiuweiRequirements(15, 17, 'fh').items
  getCurrent.mockImplementation(async ({ entityType }) => entityType === 'item'
    ? [{ account_id: 'acc', entity_type: 'item', entries: Object.fromEntries(Object.entries(items).map(([id, count]) => [id, { count }])) }]
    : [])
  const wrapper = await render(huaji(25, true), {}, {
    currentEntries: [{ id: 'op', level: 100, elite: 15, starLevel: 25, huaji: huaji(25, true) }],
    quickUpgrade, quickUpgradeState: (_row, _field, _target, label) => ({ visible: true, disabled: false, className: 'is-ready', label }),
  })
  expect(wrapper.get('.growth-next-step strong').text()).toBe('可提升修为')
  await wrapper.get('.growth-overview-actions .ledger-popover-trigger').trigger('click')
  expect(wrapper.get('.growth-row-detail').isVisible()).toBe(true)
  expect(quickUpgrade).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: 'op' }), 'elite', 17)
  await wrapper.setProps({ isRemarkSaving: () => true })
  expect(wrapper.get('.growth-details-toggle').element.disabled).toBe(true)
  await wrapper.setProps({ isRemarkSaving: () => false, growthActionExecuteBusy: () => true })
  expect(wrapper.get('.growth-details-toggle').element.disabled).toBe(true)
  await wrapper.setProps({ growthActionExecuteBusy: () => false, game: '如鸢' })
  expect(wrapper.get('.growth-details-toggle').attributes('aria-expanded')).toBe('false')
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
})

it('库存失败和待补齐的觉醒材料均不显示已备齐', async () => {
  getCurrent.mockRejectedValueOnce(new Error('库存读取失败'))
  const wrapper = await render(huaji(), {}, {
    currentEntries: [{ id: 'op', level: 100, elite: 15, starLevel: 25, huaji: huaji() }],
    quickUpgradeState: (_row, _field, _step, label) => ({ visible: true, disabled: false, className: 'is-ready', label }),
  })
  expect(wrapper.get('.planner-state.is-error').text()).toContain('库存读取失败')
  expect(wrapper.find('.growth-next-step.is-ready').exists()).toBe(false)
  getCurrent.mockResolvedValue([])
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('custom', huaji(25, true)))
  const missing = await render()
  expect(missing.get('.growth-next-step strong').text()).toContain('缺装金玻璃')
  expect(missing.get('.growth-next-step').classes()).not.toContain('is-ready')
})

it('库存读取未完成时不把材料缺口当作已备齐', async () => {
  let resolveInventory
  getCurrent.mockReturnValue(new Promise(resolve => { resolveInventory = resolve }))
  const wrapper = await render(huaji(), {}, { currentEntries: [{ id: 'op', level: 100, elite: 15, starLevel: 25, huaji: huaji() }] })
  expect(wrapper.get('.growth-row-actions').text()).toContain('库存同步中')
  expect(wrapper.get('.growth-row-actions').text()).not.toContain('材料已备齐')
  resolveInventory([]); await flushPromises()
  expect(wrapper.get('.growth-row-materials').text()).toContain('材料缺口')
})

it('已备齐材料的修为总需求仍保留完整数量，不伪装成库存缺口', async () => {
  const items = calculateXiuweiRequirements(16, 17, 'fh').items
  getCurrent.mockImplementation(async ({ entityType }) => entityType === 'item'
    ? [{ account_id: 'acc', entity_type: 'item', entries: Object.fromEntries(Object.entries(items).map(([id, count]) => [id, { count }])) }]
    : [])
  const wrapper = await render(huaji(), {}, { currentEntries: [{ id: 'op', level: 100, elite: 16, starLevel: 25, huaji: huaji() }] })
  const requirements = wrapper.get('.growth-row-materials')
  expect(requirements.get('summary').text()).toContain('已备齐')
  expect(requirements.findAll('tbody tr').map(row => row.findAll('td').map(cell => cell.text()))).toEqual(
    Object.values(items).filter(count => count > 0).map(count => [count.toLocaleString('zh-CN'), count.toLocaleString('zh-CN'), '0']))
})

it('特别关注清单仍可添加其他密探', async () => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('favorites'))
  const wrapper = await render()
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click')
  const add = wrapper.get('.roster-heading button')
  expect(add.text()).toBe('添加密探')
  await add.trigger('click'); await flushPromises()
  expect(wrapper.get('dialog').element.open).toBe(true)
  expect(wrapper.get('.plan-picker-help').text()).toContain('不会改变特别关注或养成状态')

})

it('材料备齐独立于实际目标完成，零缺口仍可查看已够的用料', async () => {
  const items = calculateXiuweiRequirements(16, 17, 'fh').items
  getCurrent.mockImplementation(async ({ entityType }) => entityType === 'item'
    ? [{ account_id: 'acc', entity_type: 'item', entries: Object.fromEntries(Object.entries(items).map(([id, count]) => [id, { count }])) }]
    : [])
  const wrapper = await render(huaji(25, true), {}, { currentEntries: [{ id: 'op', level: 100, elite: 16, starLevel: 25, huaji: huaji(25, true) }] })
  expect(wrapper.get('.growth-card').classes()).not.toContain('complete')
  expect(wrapper.get('.growth-row-materials summary').text()).toContain('已备齐')
  expect(wrapper.find('.growth-row-materials .shortage').exists()).toBe(false)
  expect(wrapper.get('.member-material-group summary').text()).toContain('已够')
  expect(wrapper.find('.heart-progress-note').exists()).toBe(false)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
})

it.each(['custom', 'favorites'])('%s连续目标在保存前不写云端，保存stage25+true并可回读', async source => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace(source))
  const wrapper = await render()
  await choose(wrapper, 'awakening')
  expect(wrapper.text()).toContain('规划会计入觉醒所需的心纸和装金玻璃，五铢钱为估算')
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  await save(wrapper)
  if (source === 'custom') {
    const body = plannerApi.putTrainingWorkspace.mock.lastCall[1]
    expect(body.plans[0].targets.op).toEqual(target(huaji(25, true)))
    expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
    plannerApi.getTrainingWorkspace.mockResolvedValue({ ...body, account_id: 'acc', revision: 2 })
  } else {
    expect(putOperatorGrowthTarget).toHaveBeenCalledExactlyOnceWith({ accountId: 'acc', operatorId: 'op', target: { expected_revision: 3, huaji: huaji(25, true) } })
    getOperatorGrowthTargets.mockResolvedValue({ items: [{ operator_id: 'op', revision: 4, ...target(huaji(25, true)) }] })
  }
  expect(wrapper.get('.tracker-star-trigger').text()).toBe('觉醒')
  expect(wrapper.get('.growth-track.rose i').attributes('style')).toContain('96%')
  expect(wrapper.get('.growth-card').classes()).not.toContain('complete')
  expect(wrapper.get('.gp-summary-ready').text()).toContain('%')
  expect(wrapper.get('.gp-summary-ready').text()).not.toContain('部分规则未知')
  wrapper.unmount()
  const reopened = await render()
  expect(reopened.get('.tracker-star-trigger').text()).toBe('觉醒')
})

it.each([null, false, true])('stage25+%s只有要求觉醒且已确认时显示完成', async awakened => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('custom', huaji(25, true)))
  const quickUpgrade = vi.fn()
  const wrapper = await render(huaji(25, awakened), {}, { quickUpgrade })
  expect(wrapper.get('.growth-current-star').text()).toBe(awakened === true ? '觉醒' : '5 星')
  expect(wrapper.text()).not.toContain('觉醒待确认')
  expect(wrapper.get('.growth-card').classes().includes('complete')).toBe(awakened === true)
  expect(wrapper.get('.growth-card').text().includes('觉醒需心纸 100')).toBe(awakened !== true)
  if (awakened === true) {
    expect(wrapper.get('.growth-overview-progress .growth-track.rose i').attributes('style')).toContain('100%')
    expect(wrapper.find('.growth-row-detail .growth-track.rose').exists()).toBe(false)
    expect(wrapper.find('[aria-label*="快捷提升化极"]').exists()).toBe(false)
    expect(wrapper.get('.tracker-star-trigger').text()).toBe('觉醒')
  } else {
    expect(wrapper.get('.growth-track.rose i').attributes('style')).toContain('96%')
    const button = wrapper.get('[aria-label*="快捷提升化极"]')
    expect(button.text()).toBe('记录已觉醒')
    expect(button.find('svg').exists()).toBe(true)
    expect(button.element.disabled).toBe(false)
    await button.trigger('click')
    expect(quickUpgrade).toHaveBeenCalledWith(expect.objectContaining({ id: 'op' }), 'star', 1)
  }
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
})

it.each(['up', 'alert'])('五星觉醒入口使用父页面的%s图标状态和动作说明', async icon => {
  const quickUpgrade = vi.fn()
  const wrapper = await render(huaji(), {}, { quickUpgrade, quickUpgradeState: () => ({
    visible: true, disabled: false, icon, label: '觉醒', title: '查看觉醒材料并确认扣除库存',
  }) })
  const button = wrapper.get('[aria-label="测试密探的后续觉醒：觉醒"]')
  expect(button.text()).toBe('后续觉醒 · 查看材料')
  expect(button.attributes('title')).toBe('查看觉醒材料并确认扣除库存')
  expect(button.findComponent(icon === 'up' ? ChevronUp : CircleAlert).exists()).toBe(true)
  await button.trigger('click')
  expect(quickUpgrade).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: 'op', huaji: huaji() }), 'star', 1)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
})

it('只选五星可完成，觉醒目标切回五星不会把未知自动记成false', async () => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('custom', huaji(25, true)))
  const wrapper = await render()
  await choose(wrapper, '5'); await save(wrapper)
  expect(plannerApi.putTrainingWorkspace.mock.lastCall[1].plans[0].targets.op.huaji).toEqual(huaji())
  expect(wrapper.get('.growth-card').classes()).toContain('complete')
  expect(wrapper.get('.tracker-star-trigger').text()).toBe('5 星')
})

it('觉醒目标叠加24→25费用，汇总标出估算五铢钱', async () => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('custom', huaji(25, true)))
  const wrapper = await render(huaji(24))
  expect(wrapper.get('.growth-card').text()).toContain('心纸 0 / 180')
  expect(wrapper.get('.growth-card').text()).toContain('装金玻璃 1，估算五铢钱 300,000')
  expect(wrapper.get('.growth-row-materials').text()).toContain('装金玻璃')
  expect(wrapper.get('.overall-stats').text()).toContain('五铢钱共需460,000')
  expect(wrapper.get('.overall-note').text()).toContain('觉醒估算')
  expect(wrapper.get('.gp-summary-ready').text()).not.toContain('100%')
  expect(wrapper.get('.growth-card').text()).not.toContain('当前目标材料已备齐')
})

it('旧31目标与当前旧31都表示五星后的觉醒', async () => {
  const old = workspace(); old.plans[0].targets.op = { level: 100, elite: 17, star_level: 31 }
  plannerApi.getTrainingWorkspace.mockResolvedValue(old)
  const wrapper = await render(huaji(null, true), {}, { currentEntries: [{ id: 'op', level: 100, elite: 17, starLevel: 31 }] })
  expect(wrapper.get('.growth-card').text()).toContain('觉醒')
  expect(wrapper.find('.growth-row-detail .growth-track.rose').exists()).toBe(false)
  await wrapper.get('.tracker-star-trigger').trigger('click')
  expect(wrapper.get('[aria-label="目标星级"]').element.value).toBe('awakening')
  expect(wrapper.findAll('[aria-label="目标星级"] option').map(option => option.element.value)).toContain('5')
  await wrapper.findAll('.tracker-popover-actions button')[0].trigger('click')
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
})

it('目标409保留弹层、同步云端且不自动重试', async () => {
  plannerApi.getTrainingWorkspace.mockResolvedValue(workspace('favorites'))
  putOperatorGrowthTarget.mockRejectedValueOnce(Object.assign(new Error('目标冲突'), { status: 409 }))
  const wrapper = await render()
  await choose(wrapper, 'awakening'); await save(wrapper)
  expect(wrapper.find('.tracker-star-controls').exists()).toBe(true)
  expect(wrapper.text()).toContain('读取云端目标')
  expect(putOperatorGrowthTarget).toHaveBeenCalledTimes(1)
})

it('自建计划409保留觉醒草稿，不自动覆盖云端或重试', async () => {
  plannerApi.putTrainingWorkspace.mockRejectedValueOnce(Object.assign(new Error('云端计划冲突'), { status: 409, code: 'training_workspace_revision_conflict' }))
  const wrapper = await render()
  await choose(wrapper, 'awakening'); await save(wrapper)
  expect(wrapper.find('.tracker-star-controls').exists()).toBe(true)
  expect(wrapper.get('[aria-label="目标星级"]').element.value).toBe('awakening')
  expect(wrapper.text()).toContain('冲突')
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(1)
})

it.each(['custom', 'favorites'])('%s保存期间切账号，旧响应不能覆盖新账号目标', async source => {
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ ...workspace(source), account_id: account }))
  let resolve
  const pending = new Promise(yes => { resolve = yes })
  if (source === 'custom') plannerApi.putTrainingWorkspace.mockReturnValueOnce(pending)
  else putOperatorGrowthTarget.mockReturnValueOnce(pending)
  const wrapper = await render()
  await choose(wrapper, 'awakening')
  await wrapper.findAll('.tracker-popover-actions button').find(button => /保存目标/.test(button.text())).trigger('click')
  await wrapper.setProps({ accountId: 'other' }); await flushPromises()
  expect(wrapper.find('.tracker-star-controls').exists()).toBe(false)
  resolve(source === 'custom' ? workspace('custom', huaji(25, true)) : { operator_id: 'op', revision: 4, ...target(huaji(25, true)) })
  await flushPromises()
  expect(wrapper.get('.tracker-star-trigger').text()).toBe('5 星')
  expect(source === 'custom' ? plannerApi.putTrainingWorkspace : putOperatorGrowthTarget).toHaveBeenCalledTimes(1)
})

it.each([{ rarity: 3 }, { rarity: 5, spOf: 'base' }])('隐密和SP不提供普通觉醒目标 %#', async catalog => {
  const wrapper = await render(huaji(24), catalog)
  if (catalog.spOf) expect(wrapper.find('.tracker-star-trigger').exists()).toBe(false)
  else {
    await wrapper.get('.tracker-star-trigger').trigger('click')
    expect(wrapper.findAll('[aria-label="目标星级"] option').map(option => option.element.value)).not.toContain('awakening')
  }
  expect(wrapper.findAll('[aria-label*="快捷提升化极"]').map(button => button.text()).join('')).not.toContain('记录已觉醒')
})

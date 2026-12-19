import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { installViewport } from '../test-support/viewport.js'
import { h } from 'vue'
import { mount, flushPromises } from '@vue/test-utils'
import Tracker from '../src/components/operator/OperatorGrowthTracker.vue'
import * as plannerApi from '../src/api/operatorPlanner.js'
import { getOperatorGrowthTargets } from '../src/api/operator.js'
import { getCurrent, listRecords } from '../src/api/inventory.js'
import { PLANNER_RULES } from '../src/data/cultivationPlanner.js'
import PlannerDailySources from '../src/components/operator/PlannerDailySources.vue'
import PlannerSelect from '../src/components/operator/PlannerSelect.vue'
import PlannerRoutineSettings from '../src/components/operator/PlannerRoutineSettings.vue'
import { dialog } from '../src/utils/dialog.js'

const originalScrollIntoView = HTMLElement.prototype.scrollIntoView
afterEach(() => { HTMLElement.prototype.scrollIntoView = originalScrollIntoView })

// VTU 的 teleport: true 每次渲染都会重建弹窗子树。用稳定的原位容器保留表单和焦点。
vi.mock('vue', async importOriginal => ({ ...await importOriginal(), Teleport: 'teleport-stub' }))

vi.mock('../src/api/operatorPlanner.js', async importOriginal => {
  const actual = await importOriginal()
  return Object.fromEntries(Object.keys(actual).map(key => [key, vi.fn()]))
})
vi.mock('../src/api/operator.js', () => ({ getOperatorGrowthTargets: vi.fn(), putOperatorGrowthTarget: vi.fn() }))
vi.mock('../src/api/inventory.js', () => ({ getCatalog: async () => ({ entities: [] }), getCurrent: vi.fn(), listRecords: vi.fn() }))
vi.mock('../src/store/accountEvents.js', () => ({ subscribeAccountEvents: () => () => {} }))

// 仅模拟拖拽库边界；真实节点移动、Vue 更新和保存仍由挂载的组件完成。
const rosterSortables = vi.hoisted(() => [])
vi.mock('sortablejs', () => ({ default: class {
  constructor(element, options) {
    this.el = element; this.options = options; rosterSortables.push(this)
    this.drop = event => options.onEnd({ ...this.indices, originalEvent: event })
    document.addEventListener('mouseup', this.drop)
  }
  option(key, value) { this.options[key] = value }
  destroy() { document.removeEventListener('mouseup', this.drop) }
} }))

beforeEach(() => {
  vi.clearAllMocks()
  rosterSortables.length = 0
  // jsdom 不实现布局滚动；这里仅验证步骤切换和原有数据事件。
  HTMLElement.prototype.scrollIntoView = vi.fn()
  plannerApi.putTrainingWorkspace.mockReset()
  plannerApi.putStaminaSchedule.mockReset()
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [],
      targets: { op: { level: 1, elite: 1, star_level: 0 } } }],
  })
  plannerApi.getStaminaSchedule.mockResolvedValue({
    schema_version: 1, rules_version: PLANNER_RULES.version, account_id: 'acc', revision: 0,
  })
  getOperatorGrowthTargets.mockResolvedValue({ items: [] })
  getCurrent.mockResolvedValue([])
  listRecords.mockResolvedValue({ items: [] })
})

async function openStrategy(wrapper) {
  await wrapper.get('[aria-controls="planner-tools-actions"]').trigger('click')
  await wrapper.get('#planner-tools-actions button').trigger('click')
  await flushPromises()
}

async function editDay(wrapper) {
  await wrapper.get('.gp-run-head button').trigger('click')
  await wrapper.findAll('.gp-quick-adds button').find(button => button.text() === '其他支出或获取').trigger('click')
  await flushPromises()
}
async function saveDay(wrapper) {
  await wrapper.get('.overlay-footer .gp-primary').trigger('click')
  await flushPromises()
}

async function mountRoster() {
  const ids = ['op', 'op2', 'op3']
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ids, excluded_operator_ids: [], targets: {} }],
  })
  plannerApi.putStaminaSchedule.mockImplementation(async (_account, _plan, body) => ({ ...body, account_id: 'acc', plan_id: 'plan', revision: 1 }))
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true,
      currentEntries: ids.map(id => ({ id, level: 1, elite: 1, starLevel: 1 })),
      catalogEntries: ids.map(id => ({ id, name: id, rarity: 3 })),
    },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await openStrategy(wrapper)
  return wrapper
}
const rosterIds = wrapper => wrapper.findAll('[data-roster-id]').map(row => row.attributes('data-roster-id'))
it('新建第三张培养清单后仍可切回特别关注和已有自定义清单', async () => {
  const favorites = { id: 'favorites', name: '特别关注', source: 'favorites', operator_ids: [], excluded_operator_ids: [], targets: {} }
  const existing = { ...favorites, id: 'earth', name: '备战地泰山', source: 'custom' }
  plannerApi.getTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: existing.id, plans: [favorites, existing] })
  let revision = 1
  plannerApi.putTrainingWorkspace.mockImplementation(async (_account, body) => ({ ...body, account_id: 'acc', revision: ++revision }))
  const wrapper = mount(Tracker, { attachTo: document.body, props: { accountId: 'acc', isLoggedIn: true }, global: { stubs: { PlannerExactOptimizer: true } } })
  await flushPromises()
  await wrapper.get('.plan-title-trigger').trigger('click')
  await wrapper.findAll('[role="menuitem"]').find(button => button.text() === '新建清单').trigger('click')
  await wrapper.get('#plan-name-input').setValue('备战阴泰山')
  await wrapper.get('.plan-dialog form').trigger('submit')
  await flushPromises()
  expect(wrapper.get('.plan-title-trigger').text()).toBe('备战阴泰山')
  for (const name of ['特别关注', '备战地泰山']) {
    await wrapper.get('.plan-title-trigger').trigger('click')
    const item = wrapper.findAll('[role="menuitemradio"]').find(button => button.get('.plan-switcher-name').text() === name)
    await item.trigger('pointerdown')
    item.element.focus()
    await flushPromises()
    await item.trigger('pointerup')
    await item.trigger('click')
    await flushPromises()
    expect(wrapper.get('.plan-title-trigger').text()).toBe(name)
  }
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(3)
  expect(plannerApi.putTrainingWorkspace.mock.calls[2][1].plans.map(plan => plan.name)).toEqual(['特别关注', '备战地泰山', '备战阴泰山'])
})
function previewRosterMove(from, to) {
  const sortable = rosterSortables.at(-1), item = sortable.el.children[from]
  sortable.indices = { oldDraggableIndex: from, newDraggableIndex: to }
  sortable.options.onStart({ item })
  item.remove()
  sortable.el.insertBefore(item, sortable.el.children[to] || null)
  return sortable
}

it('培养清单拖动中预览位置但不保存，松手保存一次，连续反向移动保持卡片与目标输入对应', async () => {
  const wrapper = await mountRoster()
  const sortable = previewRosterMove(0, 2)
  expect(sortable.options).toMatchObject({ animation: 160, forceFallback: true, ghostClass: 'roster-drag-gap' })
  expect(rosterIds(wrapper)).toEqual(['op2', 'op3', 'op'])
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  sortable.drop(new Event('mouseup'))
  await flushPromises()
  expect(rosterIds(wrapper)).toEqual(['op2', 'op3', 'op'])
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule.mock.calls[0][2].agent_order).toEqual(['op2', 'op3', 'op'])
  previewRosterMove(2, 0).drop(new Event('mouseup'))
  await flushPromises()
  expect(rosterIds(wrapper)).toEqual(['op', 'op2', 'op3'])
  wrapper.findAll('[data-roster-id]').forEach(row => expect(row.get('input').attributes('aria-label')).toBe(row.attributes('data-roster-id') + '目标等级'))
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(2)
})

it.each(['Escape', 'touchcancel', 'unchanged'])('培养清单拖动 %s 不保存且恢复原顺序', async reason => {
  const wrapper = await mountRoster()
  const sortable = previewRosterMove(0, reason === 'unchanged' ? 0 : 2)
  if (reason === 'Escape') document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }))
  else sortable.drop(new Event(reason === 'unchanged' ? 'mouseup' : reason))
  await flushPromises()
  if (reason === 'Escape') {
    expect(wrapper.get('.gp-overlay-panel').isVisible()).toBe(true)
    expect(rosterIds(wrapper)).toEqual(['op', 'op2', 'op3'])
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }))
    await flushPromises()
    expect(wrapper.find('.gp-overlay-panel').exists()).toBe(false)
    await openStrategy(wrapper)
  }
  expect(rosterIds(wrapper)).toEqual(['op', 'op2', 'op3'])
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

it('拖动时离开规划条件会取消；卸载清理拖拽实例', async () => {
  const wrapper = await mountRoster()
  const sortable = previewRosterMove(0, 2)
  const destroy = vi.spyOn(sortable, 'destroy')
  await wrapper.get('[aria-controls="planner-step-comparison"]').trigger('click')
  await flushPromises()
  expect(rosterIds(wrapper)).toEqual(['op', 'op2', 'op3'])
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  wrapper.unmount()
  expect(destroy).toHaveBeenCalledOnce()
})

it('排期策略保留清单与三模块，按需保存策略/偏好/关卡，两种模式均可对比方案', async () => {
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  vi.spyOn(dialog, 'choose').mockResolvedValue({ value: 'discard' })
  plannerApi.putTrainingWorkspace.mockImplementation(async (_account, body) => ({ ...body, account_id: 'acc', revision: body.expected_revision + 1 }))
  plannerApi.putStaminaSchedule.mockImplementation(async (_account, _plan, body) => {
    const saved = { ...body, account_id: 'acc', plan_id: 'plan', revision: body.expected_revision + 1 }
    plannerApi.getStaminaSchedule.mockResolvedValue(saved)
    return saved
  })
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
  })
  await flushPromises()
  const click = async text => { await wrapper.findAll('button').find(button => button.text().includes(text)).trigger('click'); await flushPromises() }
  await openStrategy(wrapper)
  expect(wrapper.findAll('.planner-steps button').map(step => step.attributes('aria-controls'))).toEqual(['planner-step-conditions', 'planner-step-comparison'])
  expect(wrapper.findAll('#core-conditions-title, #routine-settings-title, #daily-sources-title')).toHaveLength(3)
  expect(wrapper.find('.condition-letter').exists()).toBe(false)
  expect(wrapper.find('#pref-luoyang').exists()).toBe(false)
  expect(wrapper.find('[role="radiogroup"][aria-label="月卡档位"]').exists()).toBe(false)
  expect(wrapper.get('.edit-roster').text()).toContain('测试密探')
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  const sources = wrapper.getComponent(PlannerDailySources)
  await sources.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  await sources.get('input[name="monthly-tier"][value="custom"]').setValue()
  await sources.get('[aria-label="月卡每日奖励体力"]').setValue(-1)
  await sources.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  await sources.get('[aria-label="关闭设置"]').trigger('click'); await flushPromises()
  await click('优先完成密探')
  expect(wrapper.get('[aria-label="培养策略"]').findAll('button')[1].attributes('aria-pressed')).toBe('true')
  const routine = wrapper.getComponent(PlannerRoutineSettings)
  await routine.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  await routine.get('#pref-luoyang').setValue(2)
  await routine.get('#pref-shouchun').setValue(1)
  await routine.get('#pref-purchase').setValue(3)
  const writesBeforeSave = plannerApi.putStaminaSchedule.mock.calls.length
  await routine.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(writesBeforeSave)
  await routine.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(writesBeforeSave + 1)
  expect(routine.find('form').exists()).toBe(false)
  await routine.findAll('.condition-summary-card')[1].trigger('click'); await flushPromises()
  const level = routine.findAllComponents(PlannerSelect)[0], option = level.props('options')[0]
  level.vm.$emit('update:modelValue', option.value); await flushPromises()
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(1)
  await routine.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(2)
  expect(routine.findAll('.condition-summary-card')[1].text()).toContain('风火 1 层')
  const settings = sources.vm.$
  await click('按目标天数规划')
  expect(wrapper.find('[aria-label="培养策略"]').exists()).toBe(false)
  expect(wrapper.get('#goal-days').element.value).toBe('10')
  await wrapper.get('#goal-days').setValue(14)
  wrapper.get('.reserve-details').element.open = true
  await wrapper.get('#goal-initial-extra').setValue(42)
  await wrapper.get('[aria-label="添加储备"]').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.reserve-pack-row')).toHaveLength(1)
  expect(wrapper.getComponent(PlannerDailySources).vm.$).toBe(settings)
  expect(sources.find('.source-application-region').exists()).toBe(false)
  await click('下一步：方案对比')
  const goalInput = wrapper.getComponent({ name: 'PlannerExactOptimizer' }).props('input')
  expect(goalInput).toMatchObject({ objective: 'coins', initialExtra: 42 })
  expect(goalInput.dates).toHaveLength(14)
  expect(goalInput.reserveSources).toEqual([expect.objectContaining({ amount: 120, mode: 'flexible' })])
  expect(wrapper.get('#planner-step-comparison').isVisible()).toBe(true)
  await click('上一步')
  await click('常规日程规划')
  await sources.get('[aria-label="固定来源应用开始日期"]').setValue('')
  expect(routine.findAll('.condition-summary-card')[0].text()).toContain('购买体力 3 次')
  await click('下一步：方案对比')
  expect(wrapper.get('#planner-step-conditions').isVisible()).toBe(false)
  expect(plannerApi.putStaminaSchedule.mock.calls.at(-1)[2]).toMatchObject({ strategy: 'priority', preferences: { routine_periods: [expect.objectContaining({ luoyang: 2, shouchun: 1, purchase_count: 3 })] } })
  const current = wrapper.get('input[name="planner-comparison"]:checked')
  expect(current.element.value).toBe('current-routine')
  const writes = plannerApi.putStaminaSchedule.mock.calls.length
  await wrapper.get('input[name="planner-comparison"][value="purchase-0"]').setValue()
  expect(current.element.checked).toBe(false)
  expect(wrapper.get('.comparison-footer .gp-primary').text()).toBe('采用「零额外投入」')
  await current.setValue()
  await click('保持当前方案并关闭')
  expect(wrapper.find('.gp-overlay-panel').exists()).toBe(false)
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(writes)
  await wrapper.get('.gp-run-head button').trigger('click')
  expect(wrapper.get('.gp-edit-foot').isVisible()).toBe(true)
  await click('其他支出或获取')
  expect(wrapper.get('#planner-step-daily').isVisible()).toBe(true)
})

it.each([false, true])('月卡保存直接同步并等待云端确认，目标天数模式=%s', async goalMode => {
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  plannerApi.putTrainingWorkspace.mockImplementation(async (_account, body) => ({ ...body, account_id: 'acc', revision: 2 }))
  let finish, sent
  plannerApi.putStaminaSchedule.mockImplementation((_account, _plan, body) => { sent = body; return new Promise(resolve => { finish = resolve }) })
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, game: '如鸢', currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  await openStrategy(wrapper)
  if (goalMode) { await wrapper.findAll('button').find(b => b.text().includes('按目标天数规划')).trigger('click'); await flushPromises() }
  const settings = wrapper.getComponent(PlannerDailySources)
  await settings.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  await settings.get('input[name="monthly-tier"][value="zhaoyang"]').setValue()
  await settings.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putTrainingWorkspace.mock.calls[0][1].stamina_sources.monthly_card).toMatchObject({ tier: 'zhaoyang', daily_amount: 60, shop_amount: 20 })
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(settings.get('.settings-save').element.disabled).toBe(true)
  const syncNotice = '.daily-sources + .source-note[role="status"]'
  expect(settings.find(syncNotice).exists()).toBe(false)
  expect(plannerApi.putStaminaSchedule.mock.calls[0].slice(0, 2)).toEqual(['acc', 'plan'])
  expect(sent.schedule.result.timeline[0].totals.gains).toBe(488)
  expect(sent.preferences.source_periods[0].sources.monthly_card.tier).toBe('zhaoyang')
  finish({ ...sent, account_id: 'acc', plan_id: 'plan', revision: 1 }); await flushPromises()
  expect(settings.find('form').exists()).toBe(false)
  expect(settings.get(syncNotice).text()).toContain('已同步当前方案')
  expect(dialog.confirm).not.toHaveBeenCalled()
  await settings.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  expect(settings.get('.settings-save').element.disabled).toBe(true)
  await settings.get('.settings-close').trigger('click'); await flushPromises()
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(settings.find('form').exists()).toBe(false)
})

it('偏好云端保存失败后结束忙碌状态，保留草稿并显示可恢复错误', async () => {
  plannerApi.putStaminaSchedule.mockRejectedValue(new Error('网络中断'))
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await openStrategy(wrapper)
  const routine = wrapper.getComponent(PlannerRoutineSettings)
  await routine.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  await routine.get('#pref-purchase').setValue(2)
  await routine.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  await routine.get('form').trigger('submit'); await flushPromises()
  expect(routine.get('[role="alert"]').text()).toContain('保存未成功')
  expect(routine.get('[aria-label="关闭设置"]').element.disabled).toBe(false)
  expect(routine.get('#pref-purchase').element.value).toBe('2')
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
})

it('A→B→A 时旧来源保存完成不能污染新会话的预测', async () => {
  const base = await plannerApi.getTrainingWorkspace('acc')
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ ...base, account_id: account }))
  plannerApi.getStaminaSchedule.mockImplementation(async account => ({ schema_version: 1, rules_version: PLANNER_RULES.version, account_id: account, revision: 0 }))
  let finish, sent
  plannerApi.putTrainingWorkspace.mockImplementation((_account, body) => { sent = body; return new Promise(resolve => { finish = resolve }) })
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await openStrategy(wrapper)
  const sources = wrapper.getComponent(PlannerDailySources)
  await sources.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  await sources.get('input[name="monthly-tier"][value="zhaoyang"]').setValue()
  await sources.get('form').trigger('submit'); await flushPromises()
  await wrapper.setProps({ accountId: 'b' }); await flushPromises()
  await wrapper.setProps({ accountId: 'acc' }); await flushPromises()
  finish({ ...sent, account_id: 'acc', plan_id: 'plan', revision: 2 }); await flushPromises()
  expect(wrapper.find('.gp-overlay-panel').exists()).toBe(false)
  expect(wrapper.vm.workspace.staminaSources).toBeUndefined()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  expect(wrapper.vm.exactPlannerInput.preferences.sourcePeriods).toBeUndefined()
})

it('切换子账号清空未保存的期限与储备独立试算', async () => {
  const base = await plannerApi.getTrainingWorkspace('acc')
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ ...base, account_id: account }))
  plannerApi.getStaminaSchedule.mockImplementation(async account => ({ schema_version: 1, rules_version: PLANNER_RULES.version, account_id: account, revision: 0 }))
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await openStrategy(wrapper)
  const mode = () => wrapper.findAll('button').find(button => button.text() === '按目标天数规划')
  await mode().trigger('click'); await wrapper.get('#goal-days').setValue(21)
  wrapper.get('.reserve-details').element.open = true
  await wrapper.get('#goal-initial-extra').setValue(42)
  await wrapper.get('[aria-label="添加储备"]').trigger('click')
  await wrapper.setProps({ accountId: 'b' }); await flushPromises()
  await openStrategy(wrapper)
  await mode().trigger('click')
  expect(wrapper.get('#goal-days').element.value).toBe('10')
  expect(wrapper.get('#goal-initial-extra').element.value).toBe('0')
  expect(wrapper.findAll('.reserve-pack-row')).toHaveLength(0)
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

it.each([390, 1440])('真实养成追踪父级跨布局保留清单名称草稿和编辑器：%ipx', async width => {
  const viewport = installViewport(width)
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }],
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await wrapper.get('.plan-title-trigger').trigger('click')
  await wrapper.findAll('[role="menuitem"]').find(button => button.text() === '管理当前清单').trigger('click')
  await flushPromises()
  const picker = wrapper.getComponent({ name: 'OperatorTrainingPlanPicker' }).vm.$
  const input = wrapper.get('#plan-name-input')
  await input.setValue('尚未保存的清单'); input.element.focus()
  const reads = plannerApi.getTrainingWorkspace.mock.calls.length
  for (const next of [640, 641, 700, 701, 900, 901, 1080, 1081, 320, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.getComponent({ name: 'OperatorTrainingPlanPicker' }).vm.$).toBe(picker)
    expect(wrapper.get('dialog').element.open).toBe(true)
    expect(input.element.value).toBe('尚未保存的清单')
    expect(document.activeElement).toBe(input.element)
    expect(plannerApi.getTrainingWorkspace).toHaveBeenCalledTimes(reads)
    expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
    expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  }
})

it('追踪页通过密探进度添加密探，并将真实拥有状态传入养成中筛选', async () => {
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true,
      currentEntries: [{ id: 'op', starLevel: 1 }], growthStates: { op: 'growing' },
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }, { id: 'missing', name: '未拥有密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  expect(wrapper.get('.plan-heading').text()).not.toContain('添加密探')
  expect(wrapper.find('.plan-management-actions').exists()).toBe(false)
  await wrapper.get('[aria-controls="planner-tools-actions"]').trigger('click')
  const tools = wrapper.get('#planner-tools-actions')
  expect(tools.isVisible()).toBe(true)
  expect(tools.text()).toContain('排期策略')
  for (const label of ['新建清单', '管理清单']) {
    expect(tools.text()).not.toContain(label)
  }
  await wrapper.get('.plan-title-trigger').trigger('click')
  for (const label of ['新建清单', '管理当前清单']) {
    expect(wrapper.get('#plan-switcher-menu').text()).toContain(label)
  }
  await wrapper.get('.plan-title-trigger').trigger('click')
  expect(wrapper.findAll('button').some(button => button.text() === '查看体力日程')).toBe(false)
  const today = wrapper.get('[aria-controls="planner-daily-view"]')
  expect(wrapper.findAll('.gp-tabs button').map(tab => tab.text())).toEqual(['今日', '密探 1', '总体'])
  await today.trigger('click')
  expect(today.attributes('aria-pressed')).toBe('true')
  expect(wrapper.get('#planner-daily-view').isVisible()).toBe(true)
  expect(wrapper.get('.gp-summary').text()).toContain('材料备齐')
  expect(wrapper.get('.gp-summary').text()).not.toContain('心纸库存')
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#planner-roster-view').isVisible()).toBe(true)
  expect(wrapper.get('.gp-member-meta span').text()).toContain('心纸库存')
  await wrapper.get('.roster-heading button').trigger('click')
  await flushPromises()
  await wrapper.findAll('.plan-selection-tabs button').find(button => button.text().startsWith('养成中')).trigger('click')
  expect(wrapper.get('dialog').element.open).toBe(true)
  expect(wrapper.findAll('input[type="checkbox"]')).toHaveLength(1)
  expect(wrapper.get('.plan-candidates').text()).toContain('测试密探')
  expect(wrapper.get('.plan-candidates').text()).not.toContain('未拥有密探')
  expect(wrapper.findAll('#planner-daily-view button').some(button => button.text().includes('交给 MaaYuan'))).toBe(false)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

it('等级修为非零但星级未拥有时，规划不标完成、不显示快捷提升；更新星级后正常拥有', async () => {
  const current = { id: 'op', level: 1, elite: 1, starLevel: 0 }
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [current], quickUpgrade: vi.fn(),
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    slots: { remark: ({ row }) => h('span', { 'data-testid': 'ownership' }, String(row.owned)) },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  expect(wrapper.get('[data-testid="ownership"]').text()).toBe('false')
  expect(wrapper.get('.growth-card').classes()).not.toContain('complete')
  expect(wrapper.find('.growth-quick-action').exists()).toBe(false)
  expect(wrapper.find('.growth-complete').exists()).toBe(false)
  await wrapper.setProps({ currentEntries: [{ ...current, starLevel: 1 }] })
  expect(wrapper.get('[data-testid="ownership"]').text()).toBe('true')
  expect(wrapper.get('.growth-card').classes()).toContain('complete')
  expect(wrapper.find('.growth-quick-action').exists()).toBe(true)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})


it.each(['level', 'elite', 'star'])('快捷提升弹层仅打开%s时计算内容，关闭后停止读取卡片草稿', async field => {
  const growthActionTargetLabel = vi.fn(() => '测试提升目标')
  const growthActionBreakthrough = vi.fn(() => false)
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true,
      currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }],
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }],
      growthActionTargetLabel, growthActionBreakthrough, growthActionTargetInput: (_row, key) => key === 'level' ? { min: 2, max: 100, value: 2 } : null },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click'); await flushPromises()
  expect(growthActionTargetLabel).not.toHaveBeenCalled()
  expect(growthActionBreakthrough).not.toHaveBeenCalled()
  await wrapper.setProps({ growthActionPopoverKey: 'op:' + field })
  const panel = field === 'level' ? '.level-panel' : '.growth-action-popover'
  expect(wrapper.findAll(panel)).toHaveLength(1)
  expect(wrapper.get(panel).text()).toContain(field === 'level' ? '测试密探在游戏里升到了' : '测试提升目标')
  expect(growthActionTargetLabel).toHaveBeenLastCalledWith(expect.objectContaining({ id: 'op' }), field)
  growthActionTargetLabel.mockClear()
  growthActionBreakthrough.mockClear()
  await wrapper.setProps({ growthActionPopoverKey: '' })
  expect(wrapper.find(panel).exists()).toBe(false)
  expect(growthActionTargetLabel).not.toHaveBeenCalled()
  expect(growthActionBreakthrough).not.toHaveBeenCalled()
})

it('电影目标使用直接星级，不显示普通心纸和节点，并保留共享规划说明', async () => {
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '电影清单', source: 'custom', operator_ids: ['movie'], excluded_operator_ids: [],
      targets: { movie: { level: 100, elite: 17, star_level: 31 } } }],
  })
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true, quickUpgrade: vi.fn(),
      catalogEntries: [{ id: 'base', name: '本体', prof: '风', subProf: '神纪', rarity: 4 },
        { id: 'movie', name: '电影形态', spOf: 'base', prof: '阳', subProf: '神纪', rarity: 5 }],
      currentEntries: [{ id: 'base', level: 90, elite: 16, starLevel: 31 }, { id: 'movie', level: 90, elite: 16, starLevel: 2 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  const card = wrapper.get('.growth-card')
  expect(card.text()).toContain('2 星')
  expect(card.text()).toContain('按本体路径计入')
  expect(card.text()).not.toContain('心纸')
  expect(card.find('.tracker-star-trigger').exists()).toBe(false)
  const input = card.get('[aria-label="电影形态的目标星级"]')
  expect(input.attributes('max')).toBe('5')
  expect(input.element.value).toBe('31')
  expect(card.find('[aria-label*="快捷提升化极"]').exists()).toBe(false)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  wrapper.unmount()
})

it.each([
  ['尚未录入，按 1 星 0 节点估算', null, false],
  ['历史阶段未知', 32, true],
  ['已知且有缺口', 1, false],
  ['已知且无缺口', 7, false],
])('培养卡区分未知心纸需求和已知零缺口：%s', async (_label, starLevel, unknown) => {
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [],
      targets: { op: { level: 100, elite: 17, star_level: 7 } } }],
  })
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true,
      currentEntries: starLevel == null ? [] : [{ id: 'op', level: 1, elite: 1, starLevel }],
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 4 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  const card = wrapper.get('.growth-card')
  const note = card.find('.heart-progress-note')
  expect(card.get('.growth-progress-status').text()).toBe('练度参考')
  if (unknown) {
    expect(note.text()).toBe('化极需求待确认，暂无法完整估算')
    expect(card.find('.heart-gap-number').exists()).toBe(false)
  } else {
    if (starLevel === 7) {
      expect(note.exists()).toBe(false)
      expect(card.find('.heart-gap-number').exists()).toBe(false)
    } else {
      expect(note.text()).toContain('心纸')
      expect(note.text()).not.toContain('待确认')
      const gap = Number(card.get('.heart-gap-number').text())
      if (starLevel == null) expect(gap).toBe(25)
      else expect(gap).toBeGreaterThan(0)
    }
  }
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

it.each([390, 1440])('培养卡化极保留完整数值单位，并解释当前等级修为上限：%ipx', async width => {
  installViewport(width)
  plannerApi.getTrainingWorkspace.mockResolvedValue({
    schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [],
      targets: { op: { level: 100, elite: 17, star_level: 13 } } }],
  })
  const wrapper = mount(Tracker, {
    props: { accountId: 'acc', isLoggedIn: true,
      currentEntries: [{ id: 'op', level: 90, elite: 15, starLevel: 13 }],
      catalogEntries: [{ id: 'op', name: '测试密探', rarity: 4 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  const card = wrapper.get('.growth-card')
  for (const selector of ['.growth-current-star', '.tracker-star-trigger']) {
    expect(card.get(selector).findAll('.growth-stage-unit').map(unit => unit.text())).toEqual(['3 星', '0 节点'])
    expect(card.get(selector).text()).toBe('3 星 · 0 节点')
  }
  expect(card.get('.tracker-star-trigger').attributes('aria-label')).toBe('测试密探的目标化极：3 星 · 0 节点')
  expect(card.get('.growth-limit-note').text()).toBe('先提升等级')
  await wrapper.setProps({ currentEntries: [{ id: 'op', level: 90, elite: 14, starLevel: 13 }] })
  expect(card.find('.growth-limit-note').exists()).toBe(false)
  await wrapper.setProps({ currentEntries: [{ id: 'op', level: 100, elite: 17, starLevel: 13 }] })
  expect(card.find('.growth-limit-note').exists()).toBe(false)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

async function openMonthlyTracker() {
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } },
  })
  await flushPromises()
  await openStrategy(wrapper)
  const settings = wrapper.getComponent(PlannerDailySources)
  await settings.findAll('.condition-summary-card')[0].trigger('click'); await flushPromises()
  return { wrapper, settings }
}

it('月卡设置失败不提交日程，草稿保留', async () => {
  plannerApi.putTrainingWorkspace.mockRejectedValue(new Error('网络中断'))
  const { settings } = await openMonthlyTracker()
  await settings.get('input[name="monthly-tier"][value="zhaoyang"]').setValue()
  await settings.get('form').trigger('submit'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  expect(settings.get('[role="alert"]').text()).toContain('保存未成功')
  expect(settings.get('input[name="monthly-tier"]:checked').element.value).toBe('zhaoyang')
})

it('月卡设置成功但日程失败：提示部分成功，重试后刷新仍为488，未修改时禁止重复保存', async () => {
  let workspace = await plannerApi.getTrainingWorkspace('acc')
  let schedule = await plannerApi.getStaminaSchedule('acc', 'plan')
  plannerApi.getTrainingWorkspace.mockImplementation(async () => workspace)
  plannerApi.getStaminaSchedule.mockImplementation(async () => schedule)
  plannerApi.putTrainingWorkspace.mockImplementation(async (_a, body) => (workspace = { ...body, account_id: 'acc', revision: 2 }))
  plannerApi.putStaminaSchedule.mockRejectedValueOnce(new Error('网络中断'))
    .mockImplementation(async (_a, _p, body) => (schedule = { ...body, account_id: 'acc', plan_id: 'plan', revision: body.expected_revision + 1 }))
  const { wrapper, settings } = await openMonthlyTracker()
  await settings.get('input[name="monthly-tier"][value="zhaoyang"]').setValue()
  await settings.get('form').trigger('submit'); await flushPromises()
  expect(settings.get('[role="alert"]').text()).toContain('月卡设置已保存，方案同步未成功')
  expect(settings.get('[aria-label="关闭设置"]').element.disabled).toBe(false)
  await settings.get('[aria-label="关闭设置"]').trigger('click'); await flushPromises()
  await wrapper.findAll('button').find(b => b.text() === '重试保存').trigger('click'); await flushPromises()
  expect(plannerApi.putTrainingWorkspace).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(2)
  expect(schedule.schedule.result.timeline[0].totals.gains).toBe(488)
  wrapper.unmount()
  const reloaded = await openMonthlyTracker()
  expect(reloaded.settings.get('input[name="monthly-tier"]:checked').element.value).toBe('zhaoyang')
  expect(reloaded.wrapper.vm.currentDay.planned.gains.reduce((sum, g) => sum + g.value, 0)).toBe(488)
  expect(reloaded.settings.get('.settings-save').element.disabled).toBe(true)
  await reloaded.settings.get('.settings-close').trigger('click'); await flushPromises()
  expect(reloaded.settings.find('form').exists()).toBe(false)
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(2)
})

it('日程保存的迟到响应不更新另一个账号，也不显示旧账号同步成功', async () => {
  const base = await plannerApi.getTrainingWorkspace('acc')
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ ...base, account_id: account }))
  plannerApi.getStaminaSchedule.mockImplementation(async account => ({ schema_version: 1, rules_version: PLANNER_RULES.version, account_id: account, revision: 0 }))
  plannerApi.putTrainingWorkspace.mockImplementation(async (_a, body) => ({ ...body, account_id: 'acc', revision: 2 }))
  let finish, sent
  plannerApi.putStaminaSchedule.mockImplementation((_a, _p, body) => { sent = body; return new Promise(resolve => { finish = resolve }) })
  const { wrapper, settings } = await openMonthlyTracker()
  await settings.get('input[name="monthly-tier"][value="zhaoyang"]').setValue()
  await settings.get('form').trigger('submit'); await flushPromises()
  await wrapper.setProps({ accountId: 'b' }); await flushPromises()
  finish({ ...sent, account_id: 'acc', plan_id: 'plan', revision: 1 }); await flushPromises()
  await openStrategy(wrapper)
  expect(wrapper.getComponent(PlannerDailySources).props('accountId')).toBe('b')
  expect(wrapper.getComponent(PlannerDailySources).findAll('.condition-summary-card')[0].text()).toContain('未启用月卡')
  expect(wrapper.text()).not.toContain('已同步当前方案')
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule.mock.calls[0].slice(0, 2)).toEqual(['acc', 'plan'])
})

it('两次保存之间中断后重开月卡，用已保存的原值补同步，不重复写账号设置', async () => {
  const base = await plannerApi.getTrainingWorkspace('acc')
  plannerApi.getTrainingWorkspace.mockResolvedValue({ ...base, stamina_sources: {
    monthly_card: { tier: 'zhaoyang', daily_enabled: true, shop_enabled: true, daily_amount: 60, shop_amount: 20, start_date: '', end_date: '' }, fixed_sources: [],
  } })
  plannerApi.putStaminaSchedule.mockImplementation(async (_a, _p, body) => ({ ...body, account_id: 'acc', plan_id: 'plan', revision: body.expected_revision + 1 }))
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  const { wrapper, settings } = await openMonthlyTracker()
  expect(settings.get('input[name="monthly-tier"]:checked').element.value).toBe('zhaoyang')
  await settings.get('.settings-close').trigger('click'); await flushPromises()
  settings.get('.source-application-region').element.open = true
  await settings.get('.source-actions button').trigger('click'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  await settings.get('.source-primary').trigger('click'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledWith(expect.objectContaining({ confirmText: '确认更新日程' }))
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule.mock.calls[0][2].schedule.result.timeline[0].totals.gains).toBe(488)
  expect(wrapper.get('.planner-save-toast').text()).toContain('已保存到云端')
})

it('每日账本月卡直达已有设置，6-24范围安排走原云端保存并可解除当天固定', async () => {
  let revision = 0
  plannerApi.putStaminaSchedule.mockImplementation(async (_account, _plan, body) => {
    const saved = { ...body, account_id: 'acc', plan_id: 'plan', revision: ++revision }
    plannerApi.getStaminaSchedule.mockResolvedValue(saved)
    return saved
  })
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } } })
  await flushPromises(); await editDay(wrapper)
  const click = async text => { const target = wrapper.findAll('button').find(button => button.text() === text); expect(target).toBeTruthy(); await target.trigger('click'); await flushPromises() }
  const gain = wrapper.get('.add-wrap .add-button')
  gain.element.focus()
  await gain.trigger('click')
  await click('月卡每日奖励')
  await click('设置每日月卡')
  expect(wrapper.find('[role="radiogroup"][aria-label="月卡档位"]').exists()).toBe(true)
  expect(wrapper.get('#planner-step-conditions').isVisible()).toBe(true)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  await wrapper.get('.settings-close').trigger('click'); await flushPromises()
  await click('返回每日记录')
  expect(wrapper.get('#planner-step-daily').isVisible()).toBe(true)
  expect(wrapper.get('.fixed-ledger').element.open).toBe(false)
  await click('添加支出'); await click('6-24')
  await wrapper.get('[aria-label="6-24次数"]').setValue(6); await flushPromises()
  await saveDay(wrapper)
  await editDay(wrapper)
  await click('设为每日安排')
  expect(wrapper.get('[aria-label="每日6-24次数"]').element.value).toBe('6')
  await wrapper.get('.settings-panel-form').trigger('submit'); await flushPromises()
  const body = plannerApi.putStaminaSchedule.mock.calls.at(-1)[2]
  const plans = Object.values(body.manual_plans)
  expect(plans).toHaveLength(7)
  expect(plans.every(plan => plan.spends.filter(spend => spend.kind === 'stage624').length === 1 && plan.spends.find(spend => spend.kind === 'stage624').fixed === true && plan.spends.find(spend => spend.kind === 'stage624').value === 6)).toBe(true)
  expect(wrapper.find('[aria-label="每日6-24次数"]').exists()).toBe(false)
  await click('返回当天')
  await wrapper.get('.gp-edit-foot button:nth-child(2)').trigger('click')
  await editDay(wrapper)
  await click('解除当天固定')
  await saveDay(wrapper)
  const released = Object.values(plannerApi.putStaminaSchedule.mock.calls.at(-1)[2].manual_plans)
  expect(released.filter(plan => plan.spends.some(spend => spend.fixed))).toHaveLength(6)
})


it('编辑当日直达每日步骤，按原账号和日期保存，返回保留日期并恢复编辑入口焦点', async () => {
  let revision = 0
  plannerApi.getTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc', revision: 1, active_plan_id: 'plan',
    plans: [{ id: 'plan', name: '测试清单', source: 'custom', operator_ids: ['op'], excluded_operator_ids: [], targets: {} }] })
  plannerApi.putStaminaSchedule.mockImplementation(async (_account, _plan, body) => ({ ...body, account_id: 'acc', plan_id: 'plan', revision: ++revision }))
  const wrapper = mount(Tracker, { attachTo: document.body,
    props: { accountId: 'acc', isLoggedIn: true, currentEntries: [{ id: 'op', level: 1, elite: 1, starLevel: 1 }], catalogEntries: [{ id: 'op', name: '测试密探', rarity: 3 }] },
    global: { stubs: { PlannerExactOptimizer: true } } })
  await flushPromises()
  const date = wrapper.vm.plannerDates[1]
  expect(date).toBeTruthy()
  await wrapper.get(`#planner-daily-view [data-date="${date}"]`).trigger('click')
  await editDay(wrapper)
  expect(wrapper.get('#planner-step-daily').isVisible()).toBe(true)
  expect(wrapper.get('#planner-step-conditions').isVisible()).toBe(false)
  expect(wrapper.vm.selectedDate).toBe(date)
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  await wrapper.get('#gain-value-0').setValue(300); await flushPromises()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  await saveDay(wrapper)
  const [account, plan, body] = plannerApi.putStaminaSchedule.mock.calls.at(-1)
  expect([account, plan]).toEqual(['acc', 'plan'])
  expect(body.manual_plans[date].gains[0].value).toBe(300)
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(wrapper.vm.selectedDate).toBe(date)
  expect(wrapper.get('#planner-daily-view [data-date][aria-pressed="true"]').attributes('data-date')).toBe(date)
  expect(document.activeElement).toBe(wrapper.get('.gp-run-head button').element)
  await openStrategy(wrapper)
  expect(wrapper.get('#planner-step-conditions').isVisible()).toBe(true)
  await wrapper.get('[aria-controls="planner-step-comparison"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#planner-step-comparison').isVisible()).toBe(true)
  expect(wrapper.vm.selectedDate).toBe(date)
})

it('历史日期仍为回顾模式，编辑每日快捷路径不改写历史或切到其他日期', async () => {
  const wrapper = await mountRoster()
  await wrapper.get('.gp-overlay-head button').trigger('click'); await flushPromises()
  const date = wrapper.vm.plannerToday
  // 建立原有固定快照，再模拟业务日界线跨过当前所选日。
  await editDay(wrapper)
  await wrapper.get('#gain-value-0').setValue(300)
  await saveDay(wrapper)
  expect(wrapper.vm.fixedSchedule).toBeTruthy()
  wrapper.vm.plannerToday = wrapper.vm.plannerDates[1]
  await wrapper.vm.$nextTick()
  expect(wrapper.vm.reviewingHistory).toBe(true)
  expect(wrapper.find('.gp-run-head button').exists()).toBe(false)
  const writes = plannerApi.putStaminaSchedule.mock.calls.length
  wrapper.vm.beginInlineEdit(); await flushPromises()
  expect(wrapper.find('.gp-edit-foot').exists()).toBe(false)
  expect(wrapper.vm.selectedDate).toBe(date)
  expect(wrapper.vm.viewMode).toBe('display')
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(writes)
})


it('同步中的材料及心纸统计明确显示状态，不把未取得的库存显示为零或备齐', async () => {
  let finish
  getCurrent.mockImplementation(({ entityType }) => entityType === 'item' ? new Promise(resolve => { finish = resolve }) : Promise.resolve([]))
  const wrapper = await mountRoster()
  await wrapper.get('.gp-overlay-head button').trigger('click'); await flushPromises()
  await wrapper.get('[aria-controls="planner-roster-view"]').trigger('click'); await flushPromises()
  const material = wrapper.get('.gp-summary-ready')
  const heart = wrapper.get('.gp-member-meta span')
  expect(material.text()).toContain('—')
  expect(material.text()).not.toContain('%')
  expect(heart.text()).toContain('—')
  expect(heart.text()).not.toContain('0 张')
  finish([]); await flushPromises()
  expect(material.text()).toContain('%')
  expect(heart.text()).toContain('0 张')
})


it.each(['display', 'edit'])('首次推荐在 %s 模式不改收支即可保存，重复点击只写一次且等服务器确认', async mode => {
  const wrapper = await mountRoster()
  await wrapper.get('.gp-overlay-head button').trigger('click'); await flushPromises()
  if (mode === 'edit') {
    await wrapper.get('.gp-run-head button').trigger('click')
    await wrapper.get('.gp-edit-foot button:nth-child(2)').trigger('click')
  }
  expect(wrapper.get('.next-step-message').text()).toContain('还没保存')
  let finish, sent
  plannerApi.putStaminaSchedule.mockImplementation((_a, _p, body) => { sent = body; return new Promise(resolve => { finish = resolve }) })
  const save = wrapper.findAll('button').find(b => b.text() === '生成并保存日程')
  expect(save.element.disabled).toBe(false)
  await save.trigger('click'); wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(plannerApi.putStaminaSchedule.mock.calls[0].slice(0, 2)).toEqual(['acc', 'plan'])
  expect(sent.manual_plans).toEqual({})
  expect(sent.schedule.result.timeline.length).toBeGreaterThan(0)
  expect(sent.schedule.context.plan_baselines).toBeTruthy()
  expect(wrapper.get('.planner-save-toast').text()).toContain('正在保存日程')
  expect(wrapper.text()).not.toContain('日程已保存到云端')
  finish({ ...sent, account_id: 'acc', plan_id: 'plan', revision: 1 }); await flushPromises()
  expect(wrapper.find('.cloud-status').exists()).toBe(false)
  expect(wrapper.get('.planner-save-toast').text()).toContain('日程已保存到云端')
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
})

it.each(['network', 'null', 'incomplete', 'wrong-plan', 'old-revision'])('首次保存 %s 失败保留完整草稿，重试确认后才成功', async failure => {
  const wrapper = await mountRoster()
  let sent
  plannerApi.putStaminaSchedule.mockImplementationOnce(async (_a, _p, body) => {
    sent = body
    if (failure === 'network') throw new Error('网络中断')
    return { ...body, account_id: 'acc', plan_id: failure === 'wrong-plan' ? 'other' : 'plan', revision: failure === 'old-revision' ? 0 : 1,
      ...(failure === 'null' ? { schedule: null } : failure === 'incomplete' ? { schedule: {} } : {}) }
  })
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  expect(wrapper.get('#planner-cloud-recovery-schedule').text()).toContain('尚未确认保存')
  expect(wrapper.text()).not.toContain('日程已保存到云端')
  const draft = JSON.parse(localStorage.getItem('yuanhub:planner-cloud-draft:v1:acc:schedule:plan'))
  expect(draft.pending.schedule.result.timeline.length).toBeGreaterThan(0)
  plannerApi.putStaminaSchedule.mockImplementation(async (_a, _p, body) => ({ ...body, account_id: 'acc', plan_id: 'plan', revision: 1 }))
  await wrapper.vm.recover('schedule'); await flushPromises()
  expect(plannerApi.putStaminaSchedule.mock.calls.at(-1)[2].schedule).toEqual(sent.schedule)
  expect(wrapper.find('.cloud-status').exists()).toBe(false)
  expect(localStorage.getItem('yuanhub:planner-cloud-draft:v1:acc:schedule:plan')).toBeNull()
})

it('首次保存失败但服务端已提交，重试读取确认且不重复写入', async () => {
  const wrapper = await mountRoster()
  let saved
  plannerApi.putStaminaSchedule.mockImplementationOnce(async (_a, _p, body) => {
    saved = { ...body, account_id: 'acc', plan_id: 'plan', revision: 1 }
    throw new Error('响应丢失')
  })
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  plannerApi.getStaminaSchedule.mockResolvedValue(saved)
  await wrapper.vm.recover('schedule'); await flushPromises()
  expect(plannerApi.putStaminaSchedule).toHaveBeenCalledTimes(1)
  expect(wrapper.find('.cloud-status').exists()).toBe(false)
})


it.each(['account', 'plan'])('首次保存中切换 %s，迟到成功不能污染新上下文或覆盖新日程', async kind => {
  const wrapper = await mountRoster()
  const base = await plannerApi.getTrainingWorkspace('acc')
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ ...base, account_id: account }))
  plannerApi.getStaminaSchedule.mockImplementation(async (account, plan) => ({ schema_version: 1, rules_version: PLANNER_RULES.version,
    account_id: account, plan_id: plan, revision: 0 }))
  let finish, sent
  plannerApi.putStaminaSchedule.mockImplementationOnce((_a, _p, body) => { sent = body; return new Promise(resolve => { finish = resolve }) })
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  if (kind === 'account') await wrapper.setProps({ accountId: 'b' })
  else wrapper.vm.workspace = { ...wrapper.vm.workspace, activePlanId: 'other', plans: [...wrapper.vm.workspace.plans, { ...wrapper.vm.workspace.plans[0], id: 'other' }] }
  await flushPromises()
  finish({ ...sent, account_id: 'acc', plan_id: 'plan', revision: 1 }); await flushPromises()
  expect(wrapper.vm.fixedSchedule).toBeNull()
  expect(wrapper.get('.next-step-message').text()).toContain('还没保存')
  expect(wrapper.text()).not.toContain('日程已保存到云端')
  plannerApi.putStaminaSchedule.mockImplementation(async (account, plan, body) => ({ ...body, account_id: account, plan_id: plan, revision: 1 }))
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  expect(plannerApi.putStaminaSchedule.mock.calls.at(-1).slice(0, 2)).toEqual(kind === 'account' ? ['b', 'plan'] : ['acc', 'other'])
  expect(wrapper.find('.cloud-status').exists()).toBe(false)
})

it('只保存规划条件仍显示推荐未保存，不弹出日程成功提示', async () => {
  const wrapper = await mountRoster()
  wrapper.vm.persistPlannerSnapshot(false); await flushPromises()
  expect(plannerApi.putStaminaSchedule.mock.calls.at(-1)[2].schedule).toBeNull()
  expect(wrapper.get('.next-step-message').text()).toContain('还没保存')
  expect(wrapper.find('.planner-save-toast.is-saved').exists()).toBe(false)
})

it('必要库存未就绪时禁止首次提交并说明原因', async () => {
  const wrapper = await mountRoster()
  wrapper.vm.inventoryReady = false
  await wrapper.get('.gp-overlay-head button').trigger('click'); await flushPromises()
  const save = wrapper.findAll('button').find(b => b.text() === '生成并保存日程')
  expect(save.element.disabled).toBe(true)
  expect(wrapper.get('#first-schedule-save-hint').text()).toContain('库存尚未准备好')
  wrapper.vm.generateAndSaveSchedule(); await flushPromises()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
})

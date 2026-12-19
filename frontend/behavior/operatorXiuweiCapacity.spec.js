import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import ReserveTab from '../src/components/operator/OperatorReserveTab.vue'
import CapacityPanel from '../src/components/operator/OperatorXiuweiCapacityPanel.vue'
import PlannerSelect from '../src/components/operator/PlannerSelect.vue'
import Tracker from '../src/components/operator/OperatorGrowthTracker.vue'
import * as plannerApi from '../src/api/operatorPlanner.js'
import { getCurrent, listRecords } from '../src/api/inventory.js'
import { getOperatorGrowthTargets, getOperatorReserveWorkspace, putOperatorGrowthTarget, putOperatorReserveWorkspace } from '../src/api/operator.js'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: true, adminAccess: { permissions: [] } }) }
})
vi.mock('../src/api/operatorPlanner.js', async importOriginal => {
  const actual = await importOriginal()
  return Object.fromEntries(Object.keys(actual).map(key => [key, vi.fn()]))
})
vi.mock('../src/api/operator.js', () => ({ getOperatorGrowthTargets: vi.fn(), putOperatorGrowthTarget: vi.fn(), getOperatorReserveWorkspace: vi.fn(), putOperatorReserveWorkspace: vi.fn() }))
vi.mock('../src/api/inventory.js', () => ({ getCatalog: async () => ({ entities: [] }), getCurrent: vi.fn(), listRecords: vi.fn() }))
vi.mock('../src/store/accountEvents.js', () => ({ subscribeAccountEvents: () => () => {} }))

const stock = { baoshijing: 3000, shuijing: 8000, xinghanjing: 5000 }
const inventory = [{ account_id: 'a', entity_type: 'item', entries: Object.fromEntries(Object.entries(stock).map(([id, count]) => [id, { count }])) }]
const wrappers = []
function render(component, options) {
  const wrapper = mount(component, { attachTo: document.body, ...options })
  wrappers.push(wrapper)
  return wrapper
}
const renderPanel = props => render(ReserveTab, {
  props: { accountId: 'a', game: '如鸢', stock, noPlans: true, plans: [], trainingLevels: {}, dailyLimit: 5, ...props },
  global: { stubs: { OperatorReserveWorkspace: true } },
})
const groups = wrapper => wrapper.findAll('.capacity-group')
const button = (wrapper, text) => wrapper.findAll('button').find(node => node.text() === text)
async function selectFrom(wrapper, value) {
  wrapper.findAllComponents(PlannerSelect)[0].vm.$emit('update:modelValue', value)
  await flushPromises()
}
async function openTrial(wrapper) {
  await wrapper.get('[aria-controls="planner-reserve-view"]').trigger('click')
  await flushPromises()
}
const renderTracker = props => render(Tracker, {
  props: { accountId: 'a', reserveSession: 'a', reserveAllowed: true, isLoggedIn: true, game: '如鸢', ...props },
  global: { stubs: { PlannerExactOptimizer: true } }
})
beforeEach(() => {
  vi.clearAllMocks()
  plannerApi.getTrainingWorkspace.mockImplementation(async account => ({ schema_version: 1, account_id: account, revision: 0, active_plan_id: null, plans: [] }))
  getOperatorGrowthTargets.mockResolvedValue({ items: [] })
  getOperatorReserveWorkspace.mockImplementation(async account => ({ schema_version: 1, account_id: account, revision: 0, active_plan_id: null, plans: [] }))
  getCurrent.mockImplementation(async ({ entityType }) => entityType === 'item' ? inventory : [])
  listRecords.mockResolvedValue({ items: [] })
})
afterEach(() => { wrappers.splice(0).forEach(wrapper => wrapper.unmount()) })

it('默认 1→17，即时更新人数、库存和下一人缺口，且选项阻止非法区间', async () => {
  const wrapper = renderPanel()
  expect(wrapper.findAllComponents(PlannerSelect).map(node => node.props('modelValue'))).toEqual([1, 17])
  await selectFrom(wrapper, 13)
  expect(groups(wrapper)[2].get('strong').text()).toBe('2')
  const detail = wrapper.get('.capacity-detail')
  expect(detail.isVisible()).toBe(true)
  expect(detail.attributes('aria-label')).toBe('阴阳用料')
  expect(detail.findAll('tbody tr').map(row => row.findAll('td').map(td => td.text()))).toEqual([
    ['940', '3,000', '够'],
    ['2,760', '8,000', '280'],
    ['2,100', '5,000', '1,300']
  ])
  expect(detail.text()).toContain('再养 1 人还差 2 种材料')
  expect(wrapper.findAllComponents(PlannerSelect)[0].props('options').at(-1).disabled).toBe(true)
  expect(wrapper.findAllComponents(PlannerSelect)[1].props('options').filter(option => !option.disabled).map(option => option.value)).toEqual([14, 15, 16, 17])
  await groups(wrapper)[0].trigger('click')
  expect(groups(wrapper)[0].attributes('aria-expanded')).toBe('true')
  expect(wrapper.get('.capacity-detail').attributes('aria-label')).toBe('风火用料')
  await groups(wrapper)[0].trigger('click')
  expect(groups(wrapper).every(group => group.attributes('aria-expanded') === 'false')).toBe(true)
})

it('刷新中和失败时隐藏旧人数，成功后按新库存重算，已读取空库存才显示零人', async () => {
  const wrapper = renderPanel()
  await selectFrom(wrapper, 13)
  await wrapper.setProps({ loading: true, stock: null })
  expect(groups(wrapper)).toHaveLength(0)
  expect(wrapper.get('.capacity-panel [role="status"]').exists()).toBe(true)
  await wrapper.setProps({ loading: false, error: '库存读取失败' })
  expect(groups(wrapper)).toHaveLength(0)
  await button(wrapper, '重新读取库存').trigger('click')
  expect(wrapper.emitted('refresh')).toHaveLength(1)
  await wrapper.setProps({ error: '', stock: {} })
  expect(groups(wrapper).every(group => group.get('strong').text() === '0')).toBe(true)
  expect(wrapper.findAll('td.shortage').map(cell => cell.text())).toEqual(['940', '2,760', '2,100'])
  await wrapper.setProps({ stock })
  expect(groups(wrapper)[2].get('strong').text()).toBe('2')
})

it('不确定库存可重新读取', async () => {
  const wrapper = renderPanel({ stock: null })
  expect(groups(wrapper)).toHaveLength(0)
  expect(wrapper.get('.capacity-panel [role="status"]').text()).toContain('库存未确认')
  await wrapper.get('.trial-refresh').trigger('click')
  expect(wrapper.emitted('refresh')).toHaveLength(1)
})

it('普通用户无需培养清单即可试算，可切回养成清单，试算不写云端', async () => {
  const wrapper = renderTracker()
  await flushPromises()
  await openTrial(wrapper)
  const workspace = wrapper.get('#planner-reserve-view')
  const panel = wrapper.getComponent(CapacityPanel)
  expect(panel.isVisible()).toBe(true)
  expect(wrapper.get('[aria-controls="planner-reserve-view"]').attributes('aria-pressed')).toBe('true')
  await selectFrom(workspace, 13)
  expect(groups(panel)[2].get('strong').text()).toBe('2')
  expect(workspace.get('.reserve-workspace').isVisible()).toBe(true)
  await wrapper.get('[aria-controls="planner-empty-view"]').trigger('click')
  await flushPromises()
  expect(workspace.isVisible()).toBe(false)
  expect(wrapper.get('#planner-empty-view').isVisible()).toBe(true)
  expect(plannerApi.putTrainingWorkspace).not.toHaveBeenCalled()
  expect(plannerApi.putStaminaSchedule).not.toHaveBeenCalled()
  expect(putOperatorGrowthTarget).not.toHaveBeenCalled()
  expect(putOperatorReserveWorkspace).not.toHaveBeenCalled()
})

it('试算刷新库存与清单占用；账号切换后旧响应不能回填新账号', async () => {
  const wrapper = renderTracker()
  await flushPromises()
  await openTrial(wrapper)
  await selectFrom(wrapper, 13)
  let resolveOld
  getCurrent.mockImplementation(({ accountId, entityType }) => {
    if (accountId === 'a' && entityType === 'item') return new Promise(resolve => { resolveOld = resolve })
    return Promise.resolve([])
  })
  const workspaceReads = plannerApi.getTrainingWorkspace.mock.calls.length
  await wrapper.get('.trial-refresh').trigger('click')
  expect(wrapper.get('.trial-refresh').element.disabled).toBe(true)
  expect(plannerApi.getTrainingWorkspace).toHaveBeenCalledTimes(workspaceReads + 1)
  await wrapper.setProps({ accountId: 'b', reserveSession: 'b' })
  await flushPromises()
  expect(wrapper.get('#planner-reserve-view').isVisible()).toBe(false)
  resolveOld(inventory)
  await flushPromises()
  await openTrial(wrapper)
  const newPanel = wrapper.getComponent(CapacityPanel)
  expect(wrapper.getComponent(ReserveTab).props('accountId')).toBe('b')
  expect(wrapper.findAllComponents(PlannerSelect)[0].props('modelValue')).toBe(1)
  expect(groups(newPanel)).toHaveLength(3)
  expect(groups(newPanel).every(group => group.get('strong').text() === '0')).toBe(true)
  await wrapper.setProps({ active: false })
  expect(wrapper.getComponent(ReserveTab).props('active')).toBe(false)
})

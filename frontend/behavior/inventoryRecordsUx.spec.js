import { createPinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import InventoryPage from '../src/pages/inventory/index.vue'
import * as inventoryApi from '../src/api/inventory.js'
import { loadMailboxResourceReport } from '../src/api/mailboxReserve.js'
import { getOperatorCatalog, previewOperatorUpgradeUndo, undoOperatorUpgrade } from '../src/api/operator.js'
import { dialog } from '../src/utils/dialog.js'
import { activeAccount } from '../src/store/activeAccount.js'
import { markItemCatalogNavigation } from '../src/store/itemCatalog.js'
import { auth } from '../src/store/auth.js'
import { subscribeAccountEvents } from '../src/store/accountEvents.js'
import { installViewport } from '../test-support/viewport.js'
import InventoryRecordsWorkspace from '../src/components/inventory/InventoryRecordsWorkspace.vue'
import RewardEntryWorkspace from '../src/components/inventory/RewardEntryWorkspace.vue'
import ResourceBalanceReport from '../src/components/inventory/ResourceBalanceReport.vue'
import BaseHarvestReport from '../src/components/inventory/BaseHarvestReport.vue'
import InventoryLayout from '../src/components/inventory/InventoryLayout.vue'
import InventoryWorkspaceTabs from '../src/components/inventory/InventoryWorkspaceTabs.vue'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: true, userInfo: { id: 'synthetic-user' } }) }
})
vi.mock('vue-router', async original => ({ ...await original(), onBeforeRouteLeave: () => {}, onBeforeRouteUpdate: () => {} }))
vi.mock('../src/api/inventory.js', () => ({
  readInventoryMailbox: vi.fn(async () => null),
  getCatalog: vi.fn(), getCurrent: vi.fn(), getAcquired: vi.fn(), exportInventory: vi.fn(),
  importInventory: vi.fn(), listRecords: vi.fn(), deleteRecord: vi.fn(), restoreRecord: vi.fn(),
  changeRewardCounts: vi.fn(),
  listAccounts: vi.fn(), listAgentFavorites: vi.fn(), addAgentFavorite: vi.fn(), removeAgentFavorite: vi.fn(),
}))
vi.mock('../src/api/mailboxReserve.js', async original => ({ ...await original(), loadMailboxResourceReport: vi.fn() }))
vi.mock('../src/api/rewardCatalog.js', () => ({ getRewardCatalog: vi.fn(async () => [
  { id: 'baijinbi', name: '白金币', entity_type: 'item', rarity: 3 },
]) }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn(), previewOperatorUpgradeUndo: vi.fn(), undoOperatorUpgrade: vi.fn() }))
vi.mock('../src/store/accountEvents.js', () => ({
  hasLiveAccountEvents: () => false,
  captureInventoryToastFavorites: () => vi.fn(), clearInventoryToastFavorites: vi.fn(), subscribeAccountEvents: vi.fn(() => () => {}),
}))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))

const record = {
  record_id: 'reward:1', record_type: 'reward_delta', entity_type: 'item',
  effective_at: '2026-09-27T10:00:00Z', stock_effect: 'applied',
  entries: [{ id: 'baijinbi', name: '白金币', count: 5 }],
}

const pending = () => {
  let resolve, reject
  const promise = new Promise((yes, no) => { resolve = yes; reject = no })
  return { promise, resolve, reject }
}
const history = wrapper => wrapper.get('#inventory-panel-records')
// 明细分页与快捷追踪、跨页当日汇总并发读取，后两者不消费明细的迟到回执。
const listHistory = vi.fn()
const firstPage = {
  items: Array.from({ length: 30 }, (_, index) => ({ ...record, record_id: 'reward:' + (index + 1) })),
  next_cursor: 'next',
}
const readOptions = { fresh: true, expectedUserId: 'synthetic-user' }
const filter = (wrapper, name) => history(wrapper).findAll('.sh-hc-entity button').find(button => button.text() === name)
async function refresh(wrapper) {
  await history(wrapper).get('.sh-hc-more > button').trigger('click')
  await history(wrapper).get('.sh-hc-more .sh-popover-item:last-child').trigger('click')
}
async function selectFilter(wrapper, name) {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  try {
    await filter(wrapper, name).trigger('click')
    await vi.advanceTimersByTimeAsync(180)
  } finally {
    vi.useRealTimers()
  }
  await flushPromises()
}
const undo = wrapper => history(wrapper).findAll('button').find(button => button.text() === '撤销删除')
let viewport

async function removeButton(wrapper) {
  return history(wrapper).get('.sh-btn-danger-ghost')
}

describe.each([1440, 390])('操作历史 %ipx', width => {

function render(stubs = {}, directives = {}) {
  return mount(InventoryPage, { global: { plugins: [createPinia()],
    stubs: {
      RouterLink: RouterLinkStub, IslandSidebar: true, SiteFooter: true,
      MailboxReserve: true, AccountWorkspace: true, DataAccountContextBar: true,
      ResourceBalanceReport: true, AcquiredPeriodReport: true, RewardEntryWorkspace: true,
      ...stubs,
    },
    directives: { reveal: () => {}, ...directives },
  } })
}

beforeEach(() => {
  vi.resetAllMocks()
  viewport = installViewport(width)
  window.scrollTo = vi.fn()
  auth.isLoggedIn = true
  auth.userInfo = { id: 'synthetic-user' }
  localStorage.setItem('inventory-tabs', 'records')
  activeAccount.set('acc-1')
  inventoryApi.getCatalog.mockResolvedValue({ entities: [] })
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char_001_test', name: '测试密探', rarity: 5, games: ['代号鸢'] }] })
  inventoryApi.getCurrent.mockResolvedValue([])
  activeAccount.setGame('代号鸢', 'acc-1')
  activeAccount.setGame('代号鸢', 'acc-2')
  inventoryApi.listAccounts.mockResolvedValue([
    { id: 'acc-1', name: '合成账号 A', game: '代号鸢' }, { id: 'acc-2', name: '合成账号 B', game: '代号鸢' },
  ])
  inventoryApi.listAgentFavorites.mockImplementation(async account => ({ account_id: account, agent_ids: [] }))
  listHistory.mockResolvedValue({ items: [record], next_cursor: null })
  inventoryApi.listRecords.mockImplementation((params, options) =>
    params.includeTotal !== undefined ? listHistory(params, options) : Promise.resolve({ items: [], next_cursor: null }))
  inventoryApi.deleteRecord.mockResolvedValue(true)
  inventoryApi.restoreRecord.mockResolvedValue(true)
  dialog.confirm.mockResolvedValue(true)
  subscribeAccountEvents.mockImplementation(() => () => {})
})

it('从清单进入历史才读取，加载中无可写记录且重复选择同一筛选不重复请求', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  inventoryApi.getCurrent.mockResolvedValue([{ account_id: 'acc-1', entity_type: 'item', full_baseline_at: record.effective_at, entries: {} }])
  const read = pending()
  listHistory.mockReturnValueOnce(read.promise)
  const wrapper = render()
  await flushPromises()
  expect(inventoryApi.listRecords).not.toHaveBeenCalled()
  const tab = wrapper.get('#inventory-tab-records')
  await tab.trigger('click')
  expect(tab.attributes('aria-controls')).toBe('inventory-panel-records')
  expect(history(wrapper).attributes('aria-labelledby')).toBe('inventory-tab-records')
  expect(history(wrapper).isVisible()).toBe(true)
  expect(history(wrapper).find('.sh-split-master [role="status"]').exists()).toBe(true)
  expect(history(wrapper).find('.sh-btn-danger-ghost').exists()).toBe(false)
  await filter(wrapper, '全部').trigger('click')
  expect(listHistory).toHaveBeenCalledTimes(1)
  expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType: undefined, cursor: undefined, limit: 30, details: true }), readOptions)
  read.resolve({ items: [record], next_cursor: null })
  await flushPromises()
  expect(history(wrapper).get('.sh-rec-item:not(.is-deleted)').text()).toContain('白金币+5')
  expect(filter(wrapper, '全部').attributes('aria-pressed')).toBe('true')
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('修改获得数量只提交改动项，刷新后保留选中记录并显示原值', async () => {
  const entries = [...record.entries, { id: 'fuchuan', name: '符传', count: 2 }]
  listHistory.mockResolvedValue({ items: [{ ...record, entries }], next_cursor: null })
  const wrapper = render()
  await flushPromises()
  const panel = history(wrapper)
  await panel.get('.sh-rec-select').trigger('click')
  await panel.get('.sh-count-actions .sh-btn-ghost').trigger('click')
  const save = panel.get('.sh-count-actions .sh-btn-primary')
  expect(save.element.disabled).toBe(true)
  await panel.get('.sh-count-field input').setValue('7')
  const saved = [{ ...entries[0], count: 7, original_count: 5 }, entries[1]]
  inventoryApi.changeRewardCounts.mockResolvedValue({ entries: saved, inventory_revision: 2 })
  listHistory.mockResolvedValue({ items: [{ ...record, entries: saved }], next_cursor: null })
  await save.trigger('click')
  await flushPromises()
  expect(inventoryApi.changeRewardCounts).toHaveBeenCalledTimes(1)
  expect(inventoryApi.changeRewardCounts).toHaveBeenCalledWith('acc-1', record.record_id,
    [{ id: 'baijinbi', count: 7, expected_count: 5 }], 'synthetic-user')
  expect(panel.get('.is-selected .sh-rec-select').attributes('data-record-id')).toBe(record.record_id)
  expect(panel.get('.sh-history-count').text()).toBe('+7')
  expect(panel.get('.sh-history-values small').text()).toContain('+5')
})

it('数量冲突后保留输入，取消后看到重新读取的数量', async () => {
  inventoryApi.changeRewardCounts.mockRejectedValue(Object.assign(new Error(), { status: 409, code: 'entry_count_changed' }))
  const wrapper = render()
  await flushPromises()
  const panel = history(wrapper)
  await panel.get('.sh-rec-select').trigger('click')
  await panel.get('.sh-count-actions .sh-btn-ghost').trigger('click')
  await panel.get('.sh-count-field input').setValue('7')
  listHistory.mockResolvedValue({ items: [{ ...record, entries: [{ ...record.entries[0], count: 6 }] }], next_cursor: null })
  await panel.get('.sh-count-actions .sh-btn-primary').trigger('click')
  await flushPromises()
  expect(panel.get('.sh-detail-body [role="alert"]').text()).toContain('重新读取')
  expect(panel.get('.sh-count-field input').element.value).toBe('7')
  await panel.get('.sh-count-actions .sh-btn-ghost').trigger('click')
  await flushPromises()
  expect(panel.get('.sh-history-count').text()).toBe('+6')
})

it('首屏清单与工作区内容不依赖滚动观察器才显示', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  inventoryApi.getCurrent.mockResolvedValue([{ account_id: 'acc-1', entity_type: 'item', full_baseline_at: record.effective_at, entries: { baijinbi: { count: 5 } } }])
  inventoryApi.getAcquired.mockResolvedValue({ acquired: {} })
  // 模拟尚未收到 intersection 回调，不以 jsdom 伪造可见比例。
  const wrapper = render({}, { reveal: { mounted(element) { element.classList.add('rv'); element.style.opacity = '0' } } })
  await flushPromises()
  expect(wrapper.get('.backpack.manifest-items').classes()).not.toContain('rv')
  expect(wrapper.get('.backpack.manifest-items').isVisible()).toBe(true)
  for (const tab of ['records', 'acquired', 'manifest']) {
    await wrapper.get('#inventory-tab-' + tab).trigger('click'); await flushPromises()
    expect(wrapper.get('#inventory-panel-' + tab).isVisible()).toBe(true)
    expect(wrapper.get('.inventory-main').findAll('.rv')).toHaveLength(0)
  }
})

it('真实壳层与工作区导航保留手动键盘激活，跨壳层断点不重建或发请求', async () => {
  const wrapper = render(); document.body.append(wrapper.element)
  await flushPromises()
  const layout = wrapper.getComponent(InventoryLayout).vm.$
  const navigation = wrapper.getComponent(InventoryWorkspaceTabs).vm.$
  const current = wrapper.get('#inventory-tab-records')
  const acquired = wrapper.get('#inventory-tab-acquired')
  current.element.focus()
  await current.trigger('keydown', { key: 'ArrowLeft' })
  expect(document.activeElement).toBe(acquired.element)
  expect(current.attributes('aria-selected')).toBe('true')
  expect(acquired.attributes('aria-selected')).toBe('false')
  expect(inventoryApi.getAcquired).not.toHaveBeenCalled()
  const reads = [inventoryApi.listRecords.mock.calls.length, inventoryApi.getCurrent.mock.calls.length]
  for (const next of [640, 641, 1080, 1081, 390, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.getComponent(InventoryLayout).vm.$).toBe(layout)
    expect(wrapper.getComponent(InventoryWorkspaceTabs).vm.$).toBe(navigation)
    expect(document.activeElement).toBe(acquired.element)
    expect(wrapper.findAll('main#main-content')).toHaveLength(1)
    expect(wrapper.findAll('[role="tablist"][aria-label="库存工作区"]')).toHaveLength(1)
    expect([inventoryApi.listRecords.mock.calls.length, inventoryApi.getCurrent.mock.calls.length]).toEqual(reads)
  }
  wrapper.get('main').element.setAttribute('tabindex', '-1')
  wrapper.get('main').element.focus()
  expect(current.element.tabIndex).toBe(0)
  expect(acquired.element.tabIndex).toBe(-1)
  expect(inventoryApi.getAcquired).not.toHaveBeenCalled()
})

it('筛选全部/道具/心纸重置游标，同值不读取，分页追加且刷新替换', async () => {
  const wrapper = render()
  await flushPromises()
  await filter(wrapper, '全部').trigger('click')
  expect(listHistory).toHaveBeenCalledTimes(1)
  for (const [name, entityType] of [['道具', 'item'], ['心纸', 'agent'], ['全部', undefined]]) {
    if (name === '全部') listHistory.mockResolvedValueOnce(firstPage)
    await selectFilter(wrapper, name)
    expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType, cursor: undefined, limit: 30 }), readOptions)
    expect(filter(wrapper, name).attributes('aria-pressed')).toBe('true')
  }
  const page = pending()
  listHistory.mockReturnValueOnce(page.promise)
  const reads = inventoryApi.listRecords.mock.calls.length
  await history(wrapper).get('.sh-list-footer button').trigger('click')
  await history(wrapper).get('.sh-list-footer button').trigger('click')
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(reads + 1)
  expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType: undefined, cursor: 'next', limit: 30 }), readOptions)
  page.resolve({ items: [{ ...record, record_id: 'reward:31' }], next_cursor: null })
  await flushPromises()
  expect(history(wrapper).findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(31)
  expect(history(wrapper).find('.sh-list-footer button').exists()).toBe(false)
  await refresh(wrapper)
  await flushPromises()
  expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType: undefined, cursor: undefined, limit: 31, details: true }), readOptions)
  expect(history(wrapper).findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(1)
})

it.each(['首次', '刷新'])('%s失败显示可恢复错误，重试从首页读取；刷新失败保留节点', async mode => {
  if (mode === '首次') listHistory.mockRejectedValueOnce(new Error('合成读取失败'))
  const wrapper = render()
  await flushPromises()
  const anchor = mode === '刷新' ? history(wrapper).get('.sh-rec-item:not(.is-deleted)').element : null
  if (anchor) {
    listHistory.mockRejectedValueOnce(new Error('合成读取失败'))
    await refresh(wrapper)
    await flushPromises()
    expect(history(wrapper).get('.sh-rec-item:not(.is-deleted)').element).toBe(anchor)
  }
  expect(history(wrapper).get('[role="alert"]').text()).toContain('合成读取失败')
  await history(wrapper).get('[role="alert"] button').trigger('click')
  await flushPromises()
  expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType: undefined, cursor: undefined, limit: 30, details: true }), readOptions)
  expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
  expect(history(wrapper).findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(1)
})

it('无账号不读历史或写入，提示创建并选择账号', async () => {
  inventoryApi.listAccounts.mockResolvedValueOnce([])
  const wrapper = render()
  await flushPromises()
  expect(wrapper.find('.inventory-task-prompt').exists()).toBe(true)
  expect(inventoryApi.listRecords).not.toHaveBeenCalled()
  expect(inventoryApi.deleteRecord).not.toHaveBeenCalled()
  expect(inventoryApi.restoreRecord).not.toHaveBeenCalled()
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it.each(['success', 'failure'])('A→B→A 迟到历史%s不覆盖新A、不解除新请求的loading', async outcome => {
  const old = pending(), current = pending()
  listHistory.mockReturnValueOnce(old.promise)
  const wrapper = render()
  await flushPromises()
  activeAccount.set('acc-2')
  await flushPromises()
  listHistory.mockReturnValueOnce(current.promise)
  activeAccount.set('acc-1')
  await flushPromises()
  if (outcome === 'success') old.resolve({ items: [{ ...record, record_id: 'old-A' }], next_cursor: 'old-cursor' })
  else old.reject(new Error('旧A错误'))
  await flushPromises()
  expect(history(wrapper).find('[data-record-id="old-A"]').exists()).toBe(false)
  expect(history(wrapper).text()).not.toContain('旧A错误')
  expect(history(wrapper).find('.sh-split-master [role="status"]').exists()).toBe(true)
  current.resolve({ items: [{ ...record, record_id: 'new-A' }], next_cursor: null })
  await flushPromises()
  expect(history(wrapper).get('[data-record-id]').attributes('data-record-id')).toBe('new-A')
  expect(history(wrapper).find('.sh-split-master [role="status"]').exists()).toBe(false)
  expect(listHistory.mock.calls.map(([params]) => params.accountId)).toEqual(['acc-1', 'acc-2', 'acc-1'])
})

it('删除/恢复请求期间resize不重读、状态保留且重复按钮不双写', async () => {
  const wrapper = render()
  await flushPromises()
  const removal = pending()
  inventoryApi.deleteRecord.mockReturnValueOnce(removal.promise)
  await (await removeButton(wrapper)).trigger('click')
  await flushPromises()
  const reads = inventoryApi.listRecords.mock.calls.length
  for (const nextWidth of [390, 768, 1440, 320, 640, 641, 1080, 1081]) {
    viewport.resize(nextWidth)
    await flushPromises()
    expect(history(wrapper).findAll('.sh-split-master')).toHaveLength(1)
    expect(history(wrapper).get('[data-record-id]').attributes('data-record-id')).toBe(record.record_id)
    expect(history(wrapper).get('.sh-btn-danger-ghost').element.disabled).toBe(true)
  }
  expect(history(wrapper).get('.sh-btn-danger-ghost').element.disabled).toBe(true)
  await (await removeButton(wrapper)).trigger('click')
  expect(inventoryApi.deleteRecord).toHaveBeenCalledTimes(1)
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(reads)
  listHistory.mockResolvedValueOnce({ items: [], next_cursor: null })
  removal.resolve(true)
  await flushPromises()
  const restore = pending()
  inventoryApi.restoreRecord.mockReturnValueOnce(restore.promise)
  await undo(wrapper).trigger('click')
  const afterDelete = inventoryApi.listRecords.mock.calls.length
  viewport.resize(390)
  await undo(wrapper).trigger('click')
  expect(inventoryApi.restoreRecord).toHaveBeenCalledTimes(1)
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(afterDelete)
  listHistory.mockResolvedValueOnce({ items: [record], next_cursor: null })
  restore.resolve(true)
  await flushPromises()
  expect(history(wrapper).findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(1)
  expect(undo(wrapper)).toBeUndefined()
})

describe.each(['delete', 'restore'])('%s 写入完成上下文', action => {
  const writeApi = () => action === 'delete' ? inventoryApi.deleteRecord : inventoryApi.restoreRecord

  async function startWrite(wrapper, write) {
    if (action === 'restore') {
      listHistory.mockResolvedValueOnce({ items: [], next_cursor: null })
      await (await removeButton(wrapper)).trigger('click')
      await flushPromises()
      expect(undo(wrapper)).toBeDefined()
    }
    writeApi().mockReturnValueOnce(write.promise)
    const button = action === 'delete' ? await removeButton(wrapper) : undo(wrapper)
    await button.trigger('click')
    await flushPromises()
    expect(writeApi()).toHaveBeenLastCalledWith(record.record_id, 'acc-1')
    expect(button.element.disabled).toBe(true)
    const writes = writeApi().mock.calls.length
    await button.trigger('click')
    expect(writeApi()).toHaveBeenCalledTimes(writes)
  }

  async function invalidate(wrapper, transition) {
    if (transition === '卸载') wrapper.unmount()
    else if (transition === 'A→B→A') {
      activeAccount.set('acc-2')
      activeAccount.set('acc-1')
    } else if (transition === '登录身份') auth.userInfo = { id: 'synthetic-other-user' }
    else if (transition === '游戏') activeAccount.setGame('如鸢', 'acc-1')
    else if (transition === '退出登录') auth.isLoggedIn = false
    else activeAccount.set('')
    await flushPromises()
  }

  const settle = (write, outcome) => outcome === 'success'
    ? write.resolve(true) : write.reject(new Error('旧写入失败'))
  const reads = () => [listHistory.mock.calls.length, inventoryApi.getCurrent.mock.calls.length,
    inventoryApi.getAcquired.mock.calls.length, inventoryApi.listAccounts.mock.calls.length]
  // 卸载后 DOM 不再渲染，保留 setup 状态引用以检测迟到错误/提示回写。
  const stateOf = state => ({ records: state.recordsList, notices: [...state.deletedRecordNotices],
    error: state.recordsActionError, busy: state.recordsBusyId, search: state.acquiredSearch })

  it.each([
    ['卸载', 'success'], ['卸载', 'failure'],
    ['A→B→A', 'success'], ['A→B→A', 'failure'],
    ['登录身份', 'success'], ['登录身份', 'failure'],
    ['游戏', 'success'], ['游戏', 'failure'],
    ['退出登录', 'failure'], ['清空账号', 'success'],
  ])('%s 后迟到 %s 不回写、不刷新，旧锁在失效时释放', async (transition, outcome) => {
    const wrapper = render()
    await flushPromises()
    const state = wrapper.vm.$.setupState
    const write = pending()
    await startWrite(wrapper, write)
    listHistory.mockResolvedValue({ items: [{ ...record, record_id: 'new-context' }], next_cursor: null })
    await invalidate(wrapper, transition)
    const busyAfterInvalidation = state.recordsBusyId
    const before = stateOf(state)
    const readCounts = reads()
    settle(write, outcome)
    await flushPromises()
    expect(reads()).toEqual(readCounts)
    expect(stateOf(state)).toEqual(before)
    expect(busyAfterInvalidation).toBe('')
    if (transition !== '卸载') {
      expect(state.deletedRecordNotices).toEqual([])
      expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
    }
    expect(writeApi()).toHaveBeenCalledTimes(1)
  })

  it.each(['success', 'failure'])('旧操作 %s 不清除较新操作的锁，新操作结束后可重试', async outcome => {
    const wrapper = render()
    await flushPromises()
    const oldWrite = pending()
    await startWrite(wrapper, oldWrite)
    // 让 B 的历史工作区实际挂载，再切回 A 读取新记录。
    activeAccount.set('acc-2')
    await flushPromises()
    activeAccount.set('acc-1')
    await flushPromises()
    expect(listHistory.mock.calls.slice(-2).map(([params]) => params.accountId)).toEqual(['acc-2', 'acc-1'])
    expect((await removeButton(wrapper)).element.disabled).toBe(false)
    const newWrite = pending()
    await startWrite(wrapper, newWrite)
    const readCounts = reads()
    settle(oldWrite, outcome)
    await flushPromises()
    expect(reads()).toEqual(readCounts)
    expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
    const button = action === 'delete' ? await removeButton(wrapper) : undo(wrapper)
    expect(button.element.disabled).toBe(true)
    await button.trigger('click')
    expect(writeApi()).toHaveBeenCalledTimes(2)
    newWrite.reject(new Error('新写入失败'))
    await flushPromises()
    expect(history(wrapper).get('[role="alert"]').text()).toContain('新写入失败')
    expect(button.element.disabled).toBe(false)
    listHistory.mockResolvedValueOnce({ items: action === 'delete' ? [] : [record], next_cursor: null })
    await button.trigger('click')
    await flushPromises()
    expect(writeApi()).toHaveBeenCalledTimes(3)
    expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
    expect(Boolean(undo(wrapper))).toBe(action === 'delete')
  })

  it.each([
    ['history', '卸载'], ['history', 'A→B→A'],
    ['current', '卸载'], ['current', '登录身份'],
  ])('%s 刷新 pending 时%s，完成后不继续刷新或清空新统计', async (stage, transition) => {
    const wrapper = render()
    await flushPromises()
    const state = wrapper.vm.$.setupState
    const write = pending()
    const read = pending()
    await startWrite(wrapper, write)
    const readApi = stage === 'history' ? listHistory : inventoryApi.getCurrent
    readApi.mockReturnValueOnce(read.promise)
    write.resolve(true)
    await flushPromises()
    expect(state.recordsBusyId).toBe(record.record_id)
    await invalidate(wrapper, transition)
    // 模拟新上下文中已输入的统计筛选；旧刷新结束不得再失效它。
    state.acquiredSearch = '新上下文筛选'
    const before = stateOf(state)
    const readCounts = reads()
    read.resolve(stage === 'history' ? { items: [record], next_cursor: null } : [])
    await flushPromises()
    expect(reads()).toEqual(readCounts)
    expect(stateOf(state)).toEqual(before)
  })

  it('有效成功只刷新历史/当前库存一次并失效统计但保留筛选，失败不刷新且释放锁', async () => {
    const wrapper = render()
    await flushPromises()
    const state = wrapper.vm.$.setupState
    const write = pending()
    await startWrite(wrapper, write)
    state.acquiredSearch = '旧统计筛选'
    const readCounts = reads()
    listHistory.mockResolvedValueOnce({ items: action === 'delete' ? [] : [record], next_cursor: null })
    write.resolve(true)
    await flushPromises()
    expect(reads()).toEqual([readCounts[0] + 1, readCounts[1] + 1, readCounts[2], readCounts[3]])
    expect(state.acquiredSearch).toBe('旧统计筛选')
    expect(state.recordsBusyId).toBe('')
    expect(Boolean(undo(wrapper))).toBe(action === 'delete')
    expect(history(wrapper).findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(action === 'delete' ? 0 : 1)

    const failureApi = action === 'delete' ? inventoryApi.restoreRecord : inventoryApi.deleteRecord
    failureApi.mockRejectedValueOnce(new Error('当前操作失败'))
    const beforeFailure = reads()
    const button = action === 'delete' ? undo(wrapper) : await removeButton(wrapper)
    await button.trigger('click')
    await flushPromises()
    expect(history(wrapper).get('[role="alert"]').text()).toContain('当前操作失败')
    expect(reads()).toEqual(beforeFailure)
    expect(state.recordsBusyId).toBe('')
  })
})

it.each([
  ['record_already_exists', '同编号记录已重新导入，无法撤销；现有库存未更改'],
  ['deleted_record_not_found', '这条删除备份不存在或已恢复，无法撤销'],
])('恢复 %s 保留准确错误与撤销入口，游戏失效清除旧提示', async (code, message) => {
  const wrapper = render()
  await flushPromises()
  listHistory.mockResolvedValueOnce({ items: [], next_cursor: null })
  await (await removeButton(wrapper)).trigger('click')
  await flushPromises()
  const reads = [inventoryApi.listRecords.mock.calls.length, inventoryApi.getCurrent.mock.calls.length]
  inventoryApi.restoreRecord.mockRejectedValueOnce(Object.assign(new Error('原始错误'), { code }))
  await undo(wrapper).trigger('click')
  await flushPromises()
  expect(history(wrapper).get('[role="alert"]').text()).toBe(message)
  expect(undo(wrapper).element.disabled).toBe(false)
  expect([inventoryApi.listRecords.mock.calls.length, inventoryApi.getCurrent.mock.calls.length]).toEqual(reads)
  activeAccount.setGame('如鸢', 'acc-1')
  await flushPromises()
  expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
  expect(undo(wrapper)).toBeUndefined()
})

it('筛选、分页与焦点跨尺寸保留，订阅不重复；卸载后迟到读取不刷新', async () => {
  const unsubscribe = vi.fn()
  subscribeAccountEvents.mockReturnValueOnce(unsubscribe)
  const wrapper = render()
  await flushPromises()
  const workspace = wrapper.getComponent(InventoryRecordsWorkspace).vm.$
  listHistory.mockResolvedValueOnce(firstPage)
  await selectFilter(wrapper, '道具')
  // 同一时间的记录按 ID 字符串降序排列。
  const firstId = 'reward:9'
  const button = filter(wrapper, '道具')
  // attach only the tested page so jsdom can track its activeElement.
  document.body.append(wrapper.element)
  button.element.focus()
  const reads = inventoryApi.listRecords.mock.calls.length
  const currentReads = inventoryApi.getCurrent.mock.calls.length
  for (const nextWidth of [390, 768, 1440, 320, 640, 641, 1080, 1081]) {
    viewport.resize(nextWidth)
    await flushPromises()
    expect(history(wrapper).findAll('.sh-split-master')).toHaveLength(1)
    expect(wrapper.getComponent(InventoryRecordsWorkspace).vm.$).toBe(workspace)
    expect(history(wrapper).get('[data-record-id]').attributes('data-record-id')).toBe(firstId)
    expect(document.activeElement).toBe(button.element)
  }
  expect(filter(wrapper, '道具').attributes('aria-pressed')).toBe('true')
  expect(document.activeElement).toBe(button.element)
  expect(history(wrapper).get('[data-record-id]').attributes('data-record-id')).toBe(firstId)
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(reads)
  expect(inventoryApi.getCurrent).toHaveBeenCalledTimes(currentReads)
  expect(subscribeAccountEvents).toHaveBeenCalledTimes(1)
  const late = pending()
  listHistory.mockReturnValueOnce(late.promise)
  await history(wrapper).get('.sh-list-footer button').trigger('click')
  wrapper.unmount()
  late.resolve({ items: [record], next_cursor: null })
  await flushPromises()
  expect(unsubscribe).toHaveBeenCalledTimes(1)
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(reads + 1)
  expect(inventoryApi.getCurrent).toHaveBeenCalledTimes(currentReads)
})

it('增量加载失败保留记录和位置，并可重试', async () => {
  listHistory.mockResolvedValueOnce(firstPage)
  const wrapper = render()
  await flushPromises()
  expect(wrapper.findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(30)
  const anchor = wrapper.get('.sh-rec-item:not(.is-deleted)').element
  listHistory.mockRejectedValueOnce(new Error('网络中断'))
  await wrapper.get('.sh-list-footer button').trigger('click')
  await flushPromises()
  expect(wrapper.findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(30)
  expect(wrapper.get('.sh-rec-item:not(.is-deleted)').element).toBe(anchor)
  expect(wrapper.get('.sh-split-master [role="alert"]').text()).toContain('网络中断')
  listHistory.mockResolvedValueOnce({ items: [{ ...record, record_id: 'reward:31' }], next_cursor: null })
  await wrapper.get('.sh-list-footer button').trigger('click')
  await flushPromises()
  expect(listHistory).toHaveBeenLastCalledWith(expect.objectContaining({ accountId: 'acc-1', entityType: undefined, cursor: 'next', limit: 30 }), readOptions)
  expect(wrapper.findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(31)
})

it('历史报告入口连接唯一真实奖励实例，跨断点保留文本草稿与焦点且不写入', async () => {
  inventoryApi.getCatalog.mockResolvedValue({ entities: [{ id: 'baijinbi', name: '白金币', entity_type: 'item' }] })
  const wrapper = render({ RewardEntryWorkspace: false })
  document.body.append(wrapper.element)
  await flushPromises()
  const reportWorkspaces = () => wrapper.findAllComponents(RewardEntryWorkspace).filter(component => !component.props('compactDaily'))
  expect(reportWorkspaces()).toHaveLength(1)
  const reward = reportWorkspaces()[0].vm.$
  await history(wrapper).get('.sh-hc-more > button').trigger('click')
  const opener = history(wrapper).get('.sh-hc-more .sh-popover-item')
  expect(opener.element.disabled).toBe(false)
  await opener.trigger('click'); await flushPromises()
  expect(document.querySelector('#reward-entry-panel')).not.toBeNull()
  document.querySelector('.paste-toggle').click(); await flushPromises()
  const textarea = document.querySelector('#reward-report-text textarea')
  textarea.value = '尚未解析的合成报告草稿'
  textarea.dispatchEvent(new Event('input', { bubbles: true })); textarea.focus()
  await flushPromises()
  const reads = [inventoryApi.getCatalog, getOperatorCatalog, inventoryApi.getCurrent, inventoryApi.listRecords].map(fn => fn.mock.calls.length)
  for (const next of [640, 641, 768, 1081, 390, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(reportWorkspaces()).toHaveLength(1)
    expect(reportWorkspaces()[0].vm.$).toBe(reward)
    expect(document.querySelectorAll('#reward-entry-panel')).toHaveLength(1)
    expect(document.querySelector('#reward-report-text textarea')).toBe(textarea)
    expect(textarea.value).toBe('尚未解析的合成报告草稿')
    expect(document.activeElement).toBe(textarea)
    expect([inventoryApi.getCatalog, getOperatorCatalog, inventoryApi.getCurrent, inventoryApi.listRecords].map(fn => fn.mock.calls.length)).toEqual(reads)
  }
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  expect(inventoryApi.deleteRecord).not.toHaveBeenCalled()
  expect(inventoryApi.restoreRecord).not.toHaveBeenCalled()
  document.querySelector('[aria-label="关闭奖励工作台"]').click(); await flushPromises()
  expect(document.querySelector('#reward-entry-panel')).toBeNull()
  expect(history(wrapper).get('.sh-hc-more > button').attributes('aria-expanded')).toBe('false')
  // 菜单项已卸载，公共弹窗将焦点还给页面主区域。
  expect(document.activeElement).toBe(wrapper.get('main#main-content').element)
})

it('统计自定义时段纠正倒序日期，选择预设才重新查询', async () => {
  localStorage.setItem('inventory-tabs', 'acquired')
  const wrapper = render()
  await flushPromises()
  const reads = inventoryApi.listRecords.mock.calls.length
  const toggle = wrapper.get('.sh-date-range-btn')
  await toggle.trigger('click')
  expect(toggle.attributes('aria-expanded')).toBe('true')
  const days = wrapper.findAll('.sh-cal-day')
  await days[16].trigger('click')
  await days[15].trigger('click')
  expect(inventoryApi.listRecords).toHaveBeenCalledTimes(reads)
  await wrapper.get('.sh-cal-done').trigger('click')
  await flushPromises()
  const { from, to } = inventoryApi.listRecords.mock.lastCall[0]
  expect(Date.parse(to) - Date.parse(from)).toBe(2 * 86400000)
  expect(toggle.attributes('aria-expanded')).toBe('false')
  const presets = wrapper.findAll('.sh-stats-bar .sh-period-chip')
  const beforePreset = inventoryApi.listRecords.mock.calls.length
  await presets.find(button => button.text() === '本周').trigger('click')
  await flushPromises()
  expect(inventoryApi.listRecords.mock.calls.length).toBeGreaterThan(beforePreset)
  expect(wrapper.find('.sh-custom-echo').exists()).toBe(false)
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('历史对象筛选切换到心纸，更多菜单提供报告入口', async () => {
  const wrapper = render(); await flushPromises()
  await selectFilter(wrapper, '心纸')
  expect(filter(wrapper, '心纸').attributes('aria-pressed')).toBe('true')
  expect(listHistory.mock.lastCall[0]).toMatchObject({ accountId: 'acc-1', entityType: 'agent' })
  await history(wrapper).get('.sh-hc-more > button').trigger('click')
  expect(history(wrapper).get('.sh-hc-more .sh-popover-item').element.disabled).toBe(false)
})

it('统计切号后旧邮件响应不覆盖新账号的已选合计', async () => {
  localStorage.setItem('inventory-tabs', 'acquired')
  const old = pending()
  const effective_at = new Date().toISOString()
  const records = [{ ...record, effective_at, record_type: 'stock_snapshot', snapshot_scope: 'listed' }]
  const result = count => ({ records, history: [{ effective_at, white_coin_mails: [{ count, coins_per_mail: 90 }], fu_chuan_mail_count: 0 }] })
  inventoryApi.getAcquired.mockResolvedValue({ acquired: {} })
  inventoryApi.listRecords.mockResolvedValue({ items: records, next_cursor: null })
  loadMailboxResourceReport.mockReturnValueOnce(old.promise).mockResolvedValue(result(1))
  const wrapper = render({ ResourceBalanceReport: false })
  await flushPromises()
  await wrapper.get('.sh-eq-chip').trigger('click')
  expect(wrapper.get('.sh-res-val').text()).toBe('5')
  activeAccount.set('acc-2')
  await flushPromises()
  await wrapper.get('.sh-eq-chip').trigger('click')
  await flushPromises()
  expect(loadMailboxResourceReport.mock.calls.map(([account]) => account)).toEqual(['acc-1', 'acc-2'])
  expect(wrapper.get('.sh-eq-total strong').text()).toBe('95')
  old.resolve(result(8))
  await flushPromises()
  expect(wrapper.get('.sh-eq-total strong').text()).toBe('95')
  wrapper.unmount()
})

it('真实统计父级跨断点保留月历日期、趋势固定点与排行选择，resize 零额外请求', async () => {
  localStorage.setItem('inventory-tabs', 'acquired')
  const effectiveAt = new Date().toISOString()
  inventoryApi.getAcquired.mockResolvedValue({ acquired: { baijinbi: 5 } })
  inventoryApi.listRecords.mockResolvedValue({ items: [
    { ...record, record_id: 'snapshot:stats', record_type: 'stock_snapshot', effective_at: effectiveAt, snapshot_scope: 'full', entries: [{ id: 'baijinbi', count: 50 }, { id: 'zhuyu', count: 1 }] },
    { ...record, effective_at: effectiveAt, acquisition_channel: '派遣-洛阳' },
  ], next_cursor: null })
  const wrapper = render({ ResourceBalanceReport: false, AcquiredPeriodReport: false })
  document.body.append(wrapper.element); await flushPromises()
  const resource = wrapper.getComponent(ResourceBalanceReport)
  const instance = resource.vm.$
  await resource.get('[aria-label="抽卡资源视图"] button:last-child').trigger('click')
  const day = resource.findAll('.day').find(node => node.find('.resource-row').exists())
  expect(day).toBeDefined()
  await day.trigger('click'); day.element.focus()
  const detail = resource.get('.sh-draw-day').text()
  const calls = () => [inventoryApi.getAcquired, inventoryApi.listRecords, inventoryApi.getCurrent, inventoryApi.listAgentFavorites].map(fn => fn.mock.calls.length)
  const reads = calls()
  for (const next of [760, 761, 980, 1081, 390, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.getComponent(ResourceBalanceReport).vm.$).toBe(instance)
    expect(resource.get('.sh-draw-day').text()).toBe(detail)
    expect(day.attributes('aria-pressed')).toBe('true')
    expect(document.activeElement).toBe(day.element)
    expect(calls()).toEqual(reads)
  }
  await resource.get('.sh-res-id').trigger('click')
  const point = resource.get('.sh-day-cell')
  await point.trigger('click'); point.element.focus()
  const tooltip = resource.get('.sh-draw-day .sh-card-title').text()
  for (const next of [760, 761, 390, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(resource.get('.sh-draw-day .sh-card-title').text()).toBe(tooltip)
    expect(point.attributes('aria-selected')).toBe('true')
    expect(document.activeElement).toBe(point.element)
    expect(resource.find('.sh-chart-box svg[viewBox]').exists()).toBe(true)
    expect(calls()).toEqual(reads)
  }
  await wrapper.get('#inventory-ledger-base').trigger('click'); await flushPromises()
  const acquired = wrapper.getComponent(BaseHarvestReport)
  const acquiredReads = calls()
  const acquiredInstance = acquired.vm.$
  const goldOnly = acquired.get('.sh-rank-filters .sh-pill-btn')
  await goldOnly.trigger('click'); goldOnly.element.focus()
  for (const next of [360, 440, 760, 761, 980, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.getComponent(BaseHarvestReport).vm.$).toBe(acquiredInstance)
    expect(goldOnly.attributes('aria-pressed')).toBe('true')
    expect(document.activeElement).toBe(goldOnly.element)
    expect(calls()).toEqual(acquiredReads)
  }
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('直接删除失败留页内，重试成功后可撤销', async () => {
  const wrapper = render()
  await flushPromises()
  inventoryApi.deleteRecord.mockRejectedValueOnce(new Error('删除失败'))
  await (await removeButton(wrapper)).trigger('click')
  await flushPromises()
  expect(dialog.confirm).not.toHaveBeenCalled()
  expect(inventoryApi.deleteRecord).toHaveBeenCalledWith(record.record_id, 'acc-1')
  expect(history(wrapper).get('[role="alert"]').text()).toContain('删除失败')
  expect(wrapper.findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(1)
  listHistory.mockResolvedValueOnce({ items: [], next_cursor: null })
  await (await removeButton(wrapper)).trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('撤销删除')
  inventoryApi.restoreRecord.mockRejectedValueOnce(new Error('恢复暂不可用'))
  await undo(wrapper).trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('撤销删除')
  expect(history(wrapper).get('[role="alert"]').text()).toContain('恢复暂不可用')
  listHistory.mockResolvedValueOnce({ items: [record], next_cursor: null })
  await undo(wrapper).trigger('click')
  await flushPromises()
  expect(inventoryApi.restoreRecord).toHaveBeenCalledWith('reward:1', 'acc-1')
  expect(wrapper.findAll('.sh-rec-item:not(.is-deleted)')).toHaveLength(1)
  expect(wrapper.text()).not.toContain('撤销删除')
})

it('道具目录离线不影响查看历史，空态仍说明记录入口', async () => {
  markItemCatalogNavigation()
  inventoryApi.getCatalog.mockRejectedValueOnce(new Error('offline'))
  listHistory.mockResolvedValue({ items: [], next_cursor: null })
  const wrapper = render()
  await flushPromises()
  expect(history(wrapper).find('.sh-rec-item').exists()).toBe(false)
  expect(history(wrapper).get('.sh-hc-more > button').element.disabled).toBe(false)
  expect(inventoryApi.getCatalog).toHaveBeenCalledTimes(1)
  expect(history(wrapper).find('[role="alert"]').exists()).toBe(false)
})

it('密探目录失败时不显示无版本标记的本地心纸目录，重试后按如鸢筛选', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  inventoryApi.listAccounts.mockResolvedValue([{ id: 'acc-1', name: '如鸢账号', game: '如鸢' }])
  getOperatorCatalog.mockRejectedValue(new Error('offline'))
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.manifest-type-switch button[aria-label="切换到密探心纸"]').trigger('click')
  await flushPromises()

  expect(wrapper.text()).toContain('密探目录同步失败，暂不能查看或编辑心纸')
  expect(wrapper.find('.manifest-agents').exists()).toBe(false)

  getOperatorCatalog.mockResolvedValue({ operators: [
    { id: 'char_shared', name: '共同密探', rarity: 5, games: ['如鸢', '代号鸢'] },
    { id: 'char_daihao', name: '代号鸢密探', rarity: 5, games: ['代号鸢'] },
  ] })
  await wrapper.findAll('.inventory-inline-state button').find(node => node.text() === '重试同步').trigger('click')
  await flushPromises()

  expect(wrapper.get('.agent-result').text()).toContain('1 / 1')
  expect(wrapper.text()).toContain('共同密探')
  expect(wrapper.text()).not.toContain('代号鸢密探')
})

it('无名称的升级流水可整笔撤销，仍不能单独删除', async () => {
  listHistory.mockResolvedValue({ items: [{ ...record, record_type: 'consumption_delta',
    transaction_id: 'upgrade_1', entries: [{ id: 'bingshucanjuan', count: 5 }] }], next_cursor: null })
  previewOperatorUpgradeUndo.mockResolvedValue({ operator_id: 'op' })
  undoOperatorUpgrade.mockResolvedValue({ undone_at: record.effective_at })
  const wrapper = render()
  await flushPromises()
  expect(wrapper.get('.sh-rec-item:not(.is-deleted)').text()).toContain('兵书残卷−5')
  expect(wrapper.find('.sh-btn-danger-ghost').exists()).toBe(false)
  await wrapper.get('[data-record-action="undo-upgrade"]').trigger('click')
  await flushPromises()
  expect(previewOperatorUpgradeUndo).toHaveBeenCalledWith('acc-1', 'upgrade_1')
  expect(undoOperatorUpgrade).toHaveBeenCalledWith('acc-1', 'upgrade_1')
  expect(inventoryApi.deleteRecord).not.toHaveBeenCalled()
})

it('升级撤销确认期间切换账号会取消旧交易的写入', async () => {
  listHistory.mockResolvedValue({ items: [{ ...record, record_type: 'consumption_delta', transaction_id: 'upgrade_1' }] })
  previewOperatorUpgradeUndo.mockResolvedValue({ operator_id: 'op' })
  const confirmation = pending()
  dialog.confirm.mockReturnValueOnce(confirmation.promise)
  const wrapper = render()
  await flushPromises()
  await wrapper.get('[data-record-action="undo-upgrade"]').trigger('click')
  await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  activeAccount.set('acc-2')
  await flushPromises()
  confirmation.resolve(true)
  await flushPromises()
  expect(undoOperatorUpgrade).not.toHaveBeenCalled()
})

it('库存图标操作在触屏前有可见说明', async () => {
  const wrapper = render()
  await flushPromises()
  expect(wrapper.get('.subsection-edit').text()).toBe('编辑')
  await wrapper.get('.manifest-type-switch button[aria-label="切换到密探心纸"]').trigger('click')
  await flushPromises()
  expect(wrapper.get('.agent-favorite-help').text()).toContain('星标')
  expect(wrapper.get('.agent-sort-direction').text()).toContain('降序')
})

it('心纸点星即时反馈，保存中拦截切号，同一用户新会话不接旧回执', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  const saving = pending()
  inventoryApi.addAgentFavorite.mockReturnValueOnce(saving.promise)
  const wrapper = render()
  await flushPromises()
  await wrapper.get('[aria-label="切换到密探心纸"]').trigger('click')
  await flushPromises()
  const star = () => wrapper.get('.agent-favorite-btn')
  await star().trigger('click')
  expect(star().attributes('aria-pressed')).toBe('true')
  expect(star().attributes('aria-busy')).toBe('true')
  expect(inventoryApi.addAgentFavorite).toHaveBeenCalledWith('acc-1', 'char_001_test', { expectedUserId: 'synthetic-user' })
  const bar = wrapper.getComponent({ name: 'DataAccountContextBar' })
  expect(bar.props('switchDisabled')).toBe(true)
  expect(await bar.props('beforeSwitch')()).toBe(false)
  auth.sessionGeneration = (auth.sessionGeneration || 0) + 1
  await flushPromises()
  saving.resolve({ account_id: 'acc-1', agent_id: 'char_001_test', favorite: true })
  await flushPromises()
  expect(star().attributes('aria-pressed')).toBe('false')
  expect(bar.props('switchDisabled')).toBe(false)
})

it('只在需要关注时合并远端变更，名单错号不展示为无人关注', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  const wrapper = render()
  await flushPromises()
  const publish = subscribeAccountEvents.mock.calls.at(-1)[0]
  const change = { event: 'operator_favorites', data: { account_id: 'acc-1' } }
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  try {
    publish(change)
    await vi.advanceTimersByTimeAsync(180)
    expect(inventoryApi.listAgentFavorites).not.toHaveBeenCalled()
    await wrapper.get('[aria-label="切换到密探心纸"]').trigger('click')
    await flushPromises()
    inventoryApi.listAgentFavorites.mockResolvedValueOnce({ account_id: 'acc-1', agent_ids: ['char_001_test'] })
    publish(change); publish(change)
    await vi.advanceTimersByTimeAsync(180)
    await flushPromises()
    expect(inventoryApi.listAgentFavorites).toHaveBeenCalledTimes(2)
    expect(wrapper.get('.agent-favorite-btn').attributes('aria-pressed')).toBe('true')
    await wrapper.get('.agent-favorite-mode button:last-child').trigger('click')
    inventoryApi.listAgentFavorites.mockResolvedValueOnce({ account_id: 'acc-2', agent_ids: [] })
    publish(change)
    await vi.advanceTimersByTimeAsync(180)
    await flushPromises()
    expect(wrapper.text()).toContain('特别关注读取结果不完整')
    expect(wrapper.text()).not.toContain('还没有特别关注的密探')
  } finally { vi.useRealTimers() }
})

it('心纸编辑沿用清单的关注、排序与分组顺序', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  window.scrollTo = vi.fn()
  getOperatorCatalog.mockResolvedValue({ operators: [
    { id: 'char_001_yin', name: '阴密探', rarity: 5, prof: ['阴'], games: ['代号鸢'] },
    { id: 'char_002_yang', name: '阳密探', rarity: 5, prof: ['阳'], games: ['代号鸢'] },
    { id: 'char_003_huo', name: '火密探', rarity: 5, prof: ['火'], games: ['代号鸢'] },
  ] })
  inventoryApi.listAgentFavorites.mockImplementation(async account => ({ account_id: account, agent_ids: ['char_001_yin'] }))
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.manifest-type-switch button[aria-label="切换到密探心纸"]').trigger('click')
  await flushPromises()

  const names = selector => wrapper.findAll(selector).map(node => node.get('.slot-name').text())
  const defaultOrder = names('.agent-card')
  expect(defaultOrder).toEqual(['阴密探', '火密探', '阳密探'])
  await wrapper.get('.inventory-entry').trigger('click')
  expect(names('.stock-edit-slot')).toEqual(defaultOrder)
  expect(wrapper.get('.agent-sort-control summary').text()).toContain('实装顺序')
  await wrapper.get('.manifest-edit-actions button').trigger('click')

  await wrapper.findAll('.agent-group-control .agent-menu-options button')
    .find(node => node.text().includes('按属性')).trigger('click')
  const groupedOrder = names('.agent-card')
  expect(groupedOrder).toEqual(['阳密探', '阴密探', '火密探'])
  await wrapper.get('.inventory-entry').trigger('click')
  expect(names('.stock-edit-slot')).toEqual(groupedOrder)
})

it('密探职业显示中文，金色快捷筛选只保留绝密', async () => {
  localStorage.setItem('inventory-tabs', 'manifest')
  getOperatorCatalog.mockResolvedValue({ operators: [
    { id: 'char_001_gold', name: '金色密探', rarity: 5, prof: ['阳'], sub_prof: ['shenji'], games: ['代号鸢'] },
    { id: 'char_002_purple', name: '紫色密探', rarity: 4, prof: ['阴'], sub_prof: ['guidao'], games: ['代号鸢'] },
  ] })
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.manifest-type-switch button[aria-label="切换到密探心纸"]').trigger('click')
  await flushPromises()

  expect(wrapper.get('.agent-filter-panel').text()).toContain('神纪')
  expect(wrapper.get('.agent-filter-panel').text()).not.toContain('shenji')
  expect(wrapper.get('.agent-result').text()).toContain('2 / 2')

  await wrapper.get('.agent-gold-filter input').setValue(true)
  expect(wrapper.get('.agent-result').text()).toContain('1 / 2')
  expect(wrapper.get('.agent-gold-filter input').element.checked).toBe(true)

  await wrapper.get('.agent-gold-filter input').setValue(false)
  expect(wrapper.get('.agent-result').text()).toContain('2 / 2')
})

})

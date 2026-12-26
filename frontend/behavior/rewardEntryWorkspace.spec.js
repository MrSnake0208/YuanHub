import { getMailboxDailyStatus } from '../src/api/mailboxReserve.js'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import RewardEntryWorkspace from '../src/components/inventory/RewardEntryWorkspace.vue'
import RewardDateTimePicker from '../src/components/inventory/RewardDateTimePicker.vue'
import * as inventoryApi from '../src/api/inventory.js'
import * as drawResources from '../src/api/drawResources.js'
import { dialog } from '../src/utils/dialog.js'
import * as rewardCatalogApi from '../src/api/rewardCatalog.js'
import * as plannerApi from '../src/api/operatorPlanner.js'
import { deferred } from '../test-support/factories.js'
import { TRAINING_REWARD_GROUPS } from '../src/data/inventory/trainingRewards.js'
import { REWARD_CHANNELS } from '../src/data/inventory/rewardChannels.js'
import { ITEM_CATALOG } from '../src/data/inventory/catalog.js'
import { installViewport } from '../test-support/viewport.js'
import { auth } from '../src/store/auth.js'
import * as zhuyuPreference from '../src/api/dailyZhuyuPreference.js'

vi.mock('../src/api/inventory.js', () => ({
  getCatalog: vi.fn(async () => ({ entities: [] })),
  importInventory: vi.fn(),
  previewRewardAnnotations: vi.fn(),
  annotateRewards: vi.fn(),
  getCurrent: vi.fn(),
  listRecords: vi.fn(),
}))
vi.mock('../src/api/rewardCatalog.js', () => ({
  getRewardCatalog: vi.fn(),
}))
vi.mock('../src/api/operatorPlanner.js', () => ({ getTrainingWorkspace: vi.fn(), putTrainingWorkspace: vi.fn() }))
vi.mock('../src/api/dailyZhuyuPreference.js', () => ({ getDailyZhuyuPreference: vi.fn(), saveDailyZhuyuPreference: vi.fn() }))

const catalog = [
  { entity_type: 'item', id: 'zhuyu', name: '茱萸', rarity: 3 },
  { entity_type: 'item', id: 'baijinbi', name: '白金币', rarity: 3 },
  { entity_type: 'item', id: 'jizhi', name: '鸡汁', rarity: 3 },
  { entity_type: 'agent', id: 'agent_test', name: '测试密探', rarity: 5 },
]
const trainingCatalog = [...catalog, ...ITEM_CATALOG.filter(item => item.category === '修为进阶材料' || ['bingshucanjuan', 'bingshuquanjuan'].includes(item.id)).map(item => ({ ...item, entity_type: 'item' }))]

async function setTrainingField(id, value) {
  if (id === 'group') {
    await clickElement(bodyButton(TRAINING_REWARD_GROUPS.find(group => group.id === value).name))
    return
  }
  const field = document.getElementById(`training-${id}`)
  field.value = String(value)
  field.dispatchEvent(new Event(field.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }))
  await flushPromises()
}

async function openTraining(wrapper, { group = 'fh', level = 8, runs = '5' } = {}) {
  await button(wrapper, '添加奖励流水').trigger('click')
  await flushPromises()
  await clickElement(bodyButton('历练'))
  expect(bodyButton('按次数填写').getAttribute('aria-pressed')).toBe('true')
  await setTrainingField('group', group)
  await setTrainingField('level', level)
  await setTrainingField('runs', runs)
}

async function appendTraining(group, level, runs) {
  const add = bodyButton('加入本次记录')
  if (add && !add.disabled) await clickElement(add)
  await setTrainingField('group', group)
  await setTrainingField('level', level)
  await setTrainingField('runs', runs)
}
async function editTraining(index) {
  await clickElement(document.querySelectorAll('.training-records button[aria-label^="编辑"]')[index])
}
async function deleteTraining(index) {
  await clickElement(document.querySelectorAll('.training-records button[aria-label^="删除"]')[index])
}

const trainingLevelKey = (accountId = 'acc-1', game = '代号鸢') => `yuanhub:inventory:training-levels:${encodeURIComponent(accountId)}:${encodeURIComponent(game)}`
const visibleTrainingLevels = (index = 0) => Array.from(document.getElementById(`training-level${index ? '-' + index : ''}`).options).map(option => option.value).filter(Boolean).map(Number)
async function showAllTrainingLevels() {
  document.body.querySelector('.training-level-settings').open = true
  const input = document.body.querySelector('.training-show-all input')
  input.checked = true
  input.dispatchEvent(new Event('change', { bubbles: true }))
  await flushPromises()
}
async function setCommonTrainingLevel(level, checked) {
  const input = document.body.querySelector(`.training-level-options input[value="${level}"]`)
  input.checked = checked
  input.dispatchEvent(new Event('change', { bubbles: true }))
  await flushPromises()
}

const snapshotReport = `\uFEFF========== MaaYuan 库存记录 ==========
时间：2026-09-30T12:33:47.127+08:00
渠道：背包-物品
类型：库存快照
子账号ID：acc-1
上报状态：自动上报成功（HTTP 200，accepted=1，duplicates=0）
道具：
白金币 × 20
#@MaaYInventoryRefV2 {"r":["myshare:bag-items"],"a":"acc-1","s":"listed"}
========== 记录结束 ==========
========== MaaYuan 库存记录 ==========
时间：2026-09-30T12:33:57.895+08:00
渠道：背包-道具
类型：库存快照
子账号ID：acc-1
上报状态：自动上报成功（HTTP 200，accepted=1，duplicates=0）
道具：
鸡汁 × 0
#@MaaYInventoryRefV2 {"r":["myshare:bag-tools"],"a":"acc-1","s":"listed"}
========== 记录结束 ==========
========== MaaYuan 库存记录 ==========
时间：2026-09-30T12:34:04.680+08:00
渠道：背包-心纸
类型：库存快照
子账号ID：acc-1
上报状态：自动上报失败（HTTP 422（agent_game_mismatch））
密探：
测试密探 × 4
周忠 × 0
#@MaaYInventoryRefV2 {"r":["myshare:bag-agents"],"a":"acc-1","s":"listed"}
========== 记录结束 ==========`

async function dropReport(report = snapshotReport, read = () => Promise.resolve(report)) {
  const event = new Event('drop', { bubbles: true, cancelable: true })
  Object.defineProperty(event, 'dataTransfer', { value: { files: [{ name: 'DailyRewards-测试账号-acc-1.txt', size: report.length, text: read }] } })
  document.body.querySelector('.file-drop').dispatchEvent(event)
  await flushPromises()
}

function mountWorkspace(props = {}) {
  return mount(RewardEntryWorkspace, {
    attachTo: document.body,
    global: { stubs: { RouterLink: true } },
    props: {
      accountId: 'acc-1',
      accountName: '测试账号',
      latestInventoryAt: '',
      disabled: false,
      ...(props.compactDaily ? { game: '代号鸢' } : {}),
      ...props,
    },
  })
}

function button(wrapper, text) {
  return wrapper.findAll('button').find(node => node.text().includes(text))
}

function bodyButton(text) {
  return Array.from(document.body.querySelectorAll('button')).find(node => node.textContent.includes(text))
}

async function clickElement(element) {
  element.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
  await flushPromises()
}

async function selectCustomChannel() {
  const select = document.querySelector('.custom-channel-field select')
  select.value = '__custom__'
  select.dispatchEvent(new Event('change', { bubbles: true }))
  await flushPromises()
}

async function openQuickCoin(wrapper, purpose = '') {
  await button(wrapper, '添加奖励流水').trigger('click')
  await flushPromises()
  await clickElement(bodyButton('月卡奖励 60'))
  const datetime = wrapper.findComponent(RewardDateTimePicker)
  datetime.vm.$emit('update:date', '2026-09-30')
  datetime.vm.$emit('update:clock', '10:00:00')
  await flushPromises()
  const select = document.body.querySelector('select[aria-label="日常记录用途"]')
  select.value = purpose
  select.dispatchEvent(new Event('change', { bubbles: true }))
  await flushPromises()
}
const coveredCoin = () => [{ entity_type: 'item', entries: { baijinbi: { count: 100, listed_baseline_at: new Date(2026, 8, 30, 11).toISOString() } } }]

describe('寿春受保护补记', () => {
  const agents = [
    { entity_type: 'agent', id: 'char_001_yangxiu', name: '杨修', rarity: 5 },
    { entity_type: 'agent', id: 'char_002_jiaxu', name: '贾诩', rarity: 5 },
  ]
  let previousUser
  beforeEach(() => { previousUser = auth.userInfo; auth.userInfo = { id: 'annotation-user' } })
  afterEach(() => { auth.userInfo = previousUser })
  const current = () => [{ entity_type: 'agent', full_baseline_at: new Date(2026, 8, 30, 11).toISOString(), entries: {} }]
  const receipt = { accepted: 1, duplicates: 0, history_only: 1, superseded: 0 }
  const preview = (doc, revision = 7) => ({
    expected_inventory_revision: revision, can_confirm: true,
    entries: doc.records.flatMap(record => record.entries.map(entry => ({ record_id: record.record_id, entity_type: 'agent', id: entry.id, history_only: true }))),
  })
  async function openDispatch({ purpose = 'annotation', compact = false } = {}) {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([...catalog, ...agents])
    inventoryApi.getCurrent.mockResolvedValue(current())
    inventoryApi.previewRewardAnnotations.mockImplementation(async doc => preview(doc))
    const wrapper = mountWorkspace({ compact })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    if (compact) {
      await clickElement(document.querySelector('.channel-choices input[value="派遣-寿春"]'))
      await clickElement(bodyButton('选时间'))
    } else await clickElement(bodyButton('寿春'))
    for (const agent of agents) await clickElement(document.querySelector(`button[aria-label="添加${agent.name}"]`) || Array.from(document.querySelectorAll('button')).find(node => node.getAttribute('aria-label')?.startsWith(`添加${agent.name}`)))
    const date = wrapper.findComponent(RewardDateTimePicker)
    date.vm.$emit('update:date', '2026-09-30'); date.vm.$emit('update:clock', '10:00:00')
    const stamina = document.querySelector('input[aria-label="消耗体力"]')
    stamina.value = '20'; stamina.dispatchEvent(new Event('input', { bubbles: true }))
    const select = document.querySelector('select[aria-label="派遣记录用途"]')
    select.value = purpose; select.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    return wrapper
  }
  async function makePreview() { await clickElement(bodyButton('预览本次流水')) }

  it('发送真实时间、全部碎片和体力，成功明确不增加库存且不调用普通导入', async () => {
    const wrapper = await openDispatch()
    inventoryApi.annotateRewards.mockResolvedValue(receipt)
    await makePreview()
    const doc = inventoryApi.previewRewardAnnotations.mock.lastCall[0]
    expect(doc.records[0]).toMatchObject({ effective_at: new Date(2026, 8, 30, 10).toISOString(), stamina_cost: 20 })
    expect(doc.records[0].entries.map(entry => entry.id)).toEqual(agents.map(agent => agent.id))
    expect(document.querySelector('.preview-section').textContent).toContain('库存数量不增加')
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录 1 条'))
    expect(inventoryApi.annotateRewards).toHaveBeenCalledWith(doc, 7, { expectedUserId: 'annotation-user' })
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(document.querySelector('.result').textContent).toContain('已补记报告，库存数量未增加')
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
  })

  it('第二个碎片缺少基线时阻止预览和全部写入，并指明碎片名称', async () => {
    await openDispatch()
    inventoryApi.getCurrent.mockResolvedValue([{ entity_type: 'agent', entries: { [agents[0].id]: { listed_baseline_at: current()[0].full_baseline_at } } }])
    await makePreview()
    expect(document.querySelector('.error-message').textContent).toContain('尚无贾诩')
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.previewRewardAnnotations).not.toHaveBeenCalled()
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
  })

  it('结果未知冻结文档、记录键和版本，原样重试无需新预览', async () => {
    await openDispatch()
    inventoryApi.annotateRewards.mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockResolvedValueOnce({ accepted: 0, duplicates: 1, history_only: 0, superseded: 0 })
    await makePreview(); await clickElement(bodyButton('确认补录 1 条'))
    const original = inventoryApi.annotateRewards.mock.calls[0]
    const serialized = JSON.stringify(original)
    expect(document.querySelector('select[aria-label="派遣记录用途"]').matches(':disabled')).toBe(true)
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.annotateRewards.mock.calls[1][0]).toBe(original[0])
    expect(JSON.stringify(inventoryApi.annotateRewards.mock.calls[1])).toBe(serialized)
    expect(inventoryApi.previewRewardAnnotations).toHaveBeenCalledTimes(1)
    expect(document.querySelector('.result').textContent).toContain('库存数量未增加')
  })

  it('基线变化明确拒绝后保留草稿、使预览失效并允许读取新基线再预览', async () => {
    await openDispatch()
    inventoryApi.annotateRewards.mockRejectedValueOnce(Object.assign(new Error('库存盘点已变化'), { status: 409, code: 'inventory_state_stale' }))
    await makePreview(); await clickElement(bodyButton('确认补录 1 条'))
    const original = inventoryApi.annotateRewards.mock.calls[0][0]
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelector('input[aria-label="消耗体力"]').value).toBe('20')
    expect(document.querySelector('select[aria-label="派遣记录用途"]').value).toBe('annotation')
    expect(document.querySelector('.error-message').textContent).toContain('草稿已保留')
    inventoryApi.previewRewardAnnotations.mockImplementation(async doc => preview(doc, 8))
    inventoryApi.annotateRewards.mockResolvedValue(receipt)
    await makePreview(); await clickElement(bodyButton('确认补录 1 条'))
    const next = inventoryApi.annotateRewards.mock.calls[1]
    expect(next[1]).toBe(8)
    expect(next[0].records[0].entries).toEqual(original.records[0].entries)
    expect(next[0].records[0].effective_at).toBe(original.records[0].effective_at)
    expect(inventoryApi.getCurrent).toHaveBeenCalledTimes(2)
  })

  it.each(['account', 'user', 'roundtrip', 'unmount'])('预览时 %s 变化，旧响应不回填也不提交', async change => {
    const wrapper = await openDispatch()
    const pending = deferred()
    inventoryApi.previewRewardAnnotations.mockReturnValueOnce(pending.promise)
    await makePreview()
    const doc = inventoryApi.previewRewardAnnotations.mock.lastCall[0]
    if (change === 'unmount') wrapper.unmount()
    else if (change === 'user') auth.userInfo = { id: 'other-user' }
    else {
      await wrapper.setProps({ accountId: 'acc-2' })
      if (change === 'roundtrip') await wrapper.setProps({ accountId: 'acc-1' })
    }
    await flushPromises()
    pending.resolve(preview(doc)); await flushPromises()
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
    expect(wrapper.emitted('imported')).toBeUndefined()
  })

  it('修改输入会使预览失效；新增收入继续走普通导入', async () => {
    const wrapper = await openDispatch()
    await makePreview()
    wrapper.findComponent(RewardDateTimePicker).vm.$emit('update:clock', '09:00:00')
    await flushPromises()
    expect(document.querySelector('.preview-section')).toBeNull()
    const select = document.querySelector('select[aria-label="派遣记录用途"]')
    select.value = 'income'; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    await makePreview(); await clickElement(bodyButton('确认补录 1 条'))
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
  })

  it('紧凑入口只补记也必须先预览，确认前不发送写请求', async () => {
    const wrapper = await openDispatch({ compact: true })
    document.querySelector('.manual-form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    await flushPromises()
    expect(document.querySelector('.preview-section').textContent).toContain('库存数量不增加')
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
    inventoryApi.annotateRewards.mockResolvedValue(receipt)
    await clickElement(bodyButton('确认补录 1 条'))
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
  })

  it('预览明细未覆盖全部碎片时不允许确认，回执不完整时保持原样重试', async () => {
    await openDispatch()
    inventoryApi.previewRewardAnnotations.mockResolvedValueOnce({ expected_inventory_revision: 7, can_confirm: true, entries: [{ history_only: true }] })
    await makePreview()
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.annotateRewards).not.toHaveBeenCalled()
    await makePreview()
    inventoryApi.annotateRewards.mockResolvedValueOnce({ ...receipt, history_only: 0 }).mockResolvedValueOnce(receipt)
    await clickElement(bodyButton('确认补录 1 条'))
    expect(document.querySelector('.error-message').textContent).toContain('原样重试')
    const original = inventoryApi.annotateRewards.mock.calls[0]
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.annotateRewards.mock.calls[1]).toEqual(original)
  })
})

async function openManualWithPreview(wrapper) {
  await button(wrapper, '添加奖励流水').trigger('click')
  await flushPromises()

  const reward = Array.from(document.body.querySelectorAll('button')).find(node => node.getAttribute('aria-label')?.startsWith('添加白金币'))
  expect(reward).toBeTruthy()
  await clickElement(reward)

  const stamina = document.body.querySelector('input[aria-label="消耗体力"]')
  stamina.value = '20'
  stamina.dispatchEvent(new Event('input', { bubbles: true }))
  await clickElement(bodyButton('预览本次流水'))
  expect(document.body.querySelector('.preview-section')).not.toBeNull()
}

beforeEach(() => {
  // jsdom 不提供滚动布局；此处只验证状态和焦点语义。
  Element.prototype.scrollIntoView = vi.fn()
  inventoryApi.importInventory.mockReset()
  inventoryApi.previewRewardAnnotations.mockReset()
  inventoryApi.annotateRewards.mockReset()
  inventoryApi.getCurrent.mockReset().mockResolvedValue([])
  inventoryApi.listRecords.mockReset().mockResolvedValue({ items: [], next_cursor: null })
  plannerApi.getTrainingWorkspace.mockReset().mockResolvedValue({ schema_version: 1, account_id: 'acc-1', revision: 0 })
  rewardCatalogApi.getRewardCatalog.mockReset()
  rewardCatalogApi.getRewardCatalog.mockResolvedValue(catalog)
  document.documentElement.style.overflow = ''
  document.body.style.overflow = ''
  document.body.style.paddingRight = ''
})

it.each(['08:09', '08:09:10'])('粘贴发生时刻 %s 清除旧预览并使用输入值入账', async clock => {
  inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, warnings: [] })
  const wrapper = mountWorkspace()
  await openManualWithPreview(wrapper)
  const date = document.querySelector('input[aria-label="发生日期"]').value
  const input = document.querySelector('[data-clock-part="0"]')
  expect(input).not.toBeNull()
  const event = new Event('paste', { bubbles: true, cancelable: true })
  Object.defineProperty(event, 'clipboardData', { value: { getData: () => clock } })
  input.dispatchEvent(event)
  await flushPromises()
  expect(wrapper.getComponent(RewardDateTimePicker).props('clock')).toBe(clock.length === 5 ? `${clock}:00` : clock)
  expect(document.querySelector('.preview-section')).toBeNull()
  await clickElement(bodyButton('预览本次流水'))
  expect(document.querySelector('.preview-section')).not.toBeNull()
  await clickElement(bodyButton('确认补录 1 条'))
  expect(inventoryApi.importInventory.mock.calls[0][0].records[0].effective_at)
    .toBe(new Date(`${date}T${clock.length === 5 ? clock + ':00' : clock}`).toISOString())
})

it.each([[0, '24'], [1, '60'], [2, '']])('手输第 %i 段无效数值 %s 阻止预览和入账', async (part, value) => {
  const wrapper = mountWorkspace()
  await openManualWithPreview(wrapper)
  const input = document.querySelector(`[data-clock-part="${part}"]`)
  expect(input).not.toBeNull()
  input.value = value
  input.dispatchEvent(new Event('input', { bubbles: true }))
  await flushPromises()
  await clickElement(bodyButton('预览本次流水'))
  expect(document.querySelector('.preview-section')).toBeNull()
  expect(document.body.textContent).toContain('请填写有效的日期与时间')
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('选时面板支持数值输入与关闭后的焦点，禁用时关闭面板并锁定输入', async () => {
  const wrapper = mount(RewardDateTimePicker, {
    attachTo: document.body,
    props: { date: '2026-10-15', clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  const trigger = wrapper.get('button[aria-label="选择发生时刻"]')
  await trigger.trigger('click')
  const inputs = wrapper.findAll('.time-column input')
  expect(inputs.map(input => input.element.value)).toEqual(['08', '09', '10'])
  expect(document.activeElement).toBe(inputs[0].element)
  await inputs[0].setValue('12')
  expect(wrapper.emitted('update:clock').at(-1)).toEqual(['12:09:10'])
  await wrapper.get('.done-button').trigger('click')
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
  expect(document.activeElement).toBe(trigger.element)
  await trigger.trigger('click')
  await wrapper.setProps({ disabled: true })
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
  expect(trigger.element.disabled).toBe(true)
  expect(wrapper.findAll('[data-clock-part]').every(input => input.element.disabled)).toBe(true)
})

it.each([
  ['触屏手机', true, 'touch', false],
  ['带鼠标设备上的触摸操作', false, 'touch', false],
  ['旧浏览器触屏点击', true, undefined, false],
  ['桌面鼠标操作', false, 'mouse', true],
])('选时打开时按输入方式处理焦点：%s', async (_, coarse, pointerType, focusInput) => {
  vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: coarse })))
  const wrapper = mount(RewardDateTimePicker, {
    attachTo: document.body,
    props: { date: '2026-10-15', clock: '08:09:10' },
  })
  const trigger = wrapper.get('button[aria-label="选择发生时刻"]')
  trigger.element.focus()
  await trigger.trigger('click', { pointerType })
  const panel = wrapper.get('#reward-timepicker')
  const hour = wrapper.get('[data-time-part="0"]')
  expect(document.activeElement).toBe(focusInput ? hour.element : panel.element)
  if (focusInput) {
    expect([hour.element.selectionStart, hour.element.selectionEnd]).toEqual([0, 2])
  } else {
    expect(Element.prototype.scrollIntoView).toHaveBeenCalledWith({ block: 'nearest' })
  }
  expect(wrapper.findAll('.time-column input').every(input => input.attributes('inputmode') === 'numeric')).toBe(true)
  expect(wrapper.emitted('update:clock')).toBeUndefined()
  expect(wrapper.emitted('update:date')).toBeUndefined()
  hour.element.focus()
  expect(document.activeElement).toBe(hour.element)
  expect([hour.element.selectionStart, hour.element.selectionEnd]).toEqual([0, 2])
  await wrapper.get('.done-button').trigger('click')
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
  expect(document.activeElement).toBe(trigger.element)
})

it.each([0, 1, 2])('选时主输入在小时光标位置 %i 直接键入 15 覆盖整段，保留分秒', async caret => {
  const wrapper = mount(RewardDateTimePicker, {
    props: { clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  const input = wrapper.get('[data-clock-part="0"]')
  input.element.setSelectionRange(caret, caret)
  await input.trigger('keydown', { key: '1' })
  expect([input.element.selectionStart, input.element.selectionEnd]).toEqual([0, 2])
  input.element.setRangeText('1', input.element.selectionStart, input.element.selectionEnd, 'end')
  await input.trigger('input')
  await input.trigger('keydown', { key: '5' })
  input.element.setRangeText('5', input.element.selectionStart, input.element.selectionEnd, 'end')
  await input.trigger('input')
  expect(wrapper.props('clock')).toBe('15:09:10')
  expect(input.element.value).toBe('15')
})

it('选时数字键盘仅发送 beforeinput 时，也按当前段覆盖输入', async () => {
  const wrapper = mount(RewardDateTimePicker, {
    props: { clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  const input = wrapper.get('[data-clock-part="1"]')
  input.element.setSelectionRange(1, 1)
  for (const digit of ['1', '5']) {
    input.element.dispatchEvent(new InputEvent('beforeinput', { data: digit, inputType: 'insertText', bubbles: true, cancelable: true }))
    input.element.setRangeText(digit, input.element.selectionStart, input.element.selectionEnd, 'end')
    await input.trigger('input')
  }
  expect(wrapper.props('clock')).toBe('08:15:10')
})

it.each([[0, 'ArrowUp', '00:00:59'], [1, 'ArrowDown', '23:59:59'], [2, 'ArrowUp', '23:00:00']])('选时第 %i 段用 %s 微调时只循环该段', async (part, key, expected) => {
  const wrapper = mount(RewardDateTimePicker, {
    props: { date: '2026-10-15', clock: '23:00:59', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  await wrapper.get(`[data-clock-part="${part}"]`).trigger('keydown', { key })
  expect(wrapper.props('clock')).toBe(expected)
  expect(wrapper.emitted('update:date')).toBeUndefined()
})

it('选时面板阻止确认空段，合法的一位数按 Enter 补零并恢复焦点', async () => {
  const wrapper = mount(RewardDateTimePicker, {
    attachTo: document.body,
    props: { clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  const trigger = wrapper.get('button[aria-label="选择发生时刻"]')
  await trigger.trigger('click')
  const input = wrapper.get('[data-time-part="0"]')
  await input.setValue('')
  expect(input.attributes('aria-invalid')).toBe('true')
  expect(wrapper.get('.done-button').element.disabled).toBe(true)
  await input.trigger('keydown', { key: 'Enter' })
  expect(wrapper.find('#reward-timepicker').exists()).toBe(true)
  await input.setValue('7')
  await input.trigger('keydown', { key: 'Enter' })
  expect(wrapper.props('clock')).toBe('07:09:10')
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
  expect(document.activeElement).toBe(trigger.element)
})

it('选时主输入一位数在失焦和 Enter 时补零', async () => {
  const wrapper = mount(RewardDateTimePicker, {
    props: { clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  const hour = wrapper.get('[data-clock-part="0"]')
  await hour.setValue('7')
  await hour.trigger('blur')
  expect(wrapper.props('clock')).toBe('07:09:10')
  const minute = wrapper.get('[data-clock-part="1"]')
  await minute.setValue('5')
  await minute.trigger('keydown', { key: 'Enter' })
  expect(wrapper.props('clock')).toBe('07:05:10')
})

it('选时 Esc 只在面板展开时拦截，点外部收起后保留输入', async () => {
  const parent = document.createElement('div')
  document.body.append(parent)
  const escaped = vi.fn()
  parent.addEventListener('keydown', escaped)
  const wrapper = mount(RewardDateTimePicker, {
    attachTo: parent,
    props: { clock: '08:09:10', 'onUpdate:clock': value => wrapper.setProps({ clock: value }) },
  })
  await wrapper.get('[data-clock-part="0"]').trigger('keydown', { key: 'Escape' })
  expect(escaped).toHaveBeenCalledTimes(1)
  const trigger = wrapper.get('button[aria-label="选择发生时刻"]')
  await trigger.trigger('click')
  await wrapper.get('[data-time-part="0"]').trigger('keydown', { key: 'Escape' })
  expect(escaped).toHaveBeenCalledTimes(1)
  expect(document.activeElement).toBe(trigger.element)
  await trigger.trigger('click')
  await wrapper.get('[data-time-part="0"]').setValue('15')
  parent.dispatchEvent(new Event('pointerdown', { bubbles: true }))
  await flushPromises()
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
  expect(wrapper.props('clock')).toBe('15:09:10')
})

it('选时使用当前时间同时更新本机日期和时分秒', async () => {
  vi.useFakeTimers()
  vi.setSystemTime(new Date(2026, 9, 15, 4, 5, 6))
  const wrapper = mount(RewardDateTimePicker, { props: { date: '2026-10-01', clock: '08:09:10' } })
  await wrapper.get('button[aria-label="选择发生时刻"]').trigger('click')
  await wrapper.get('.now-button').trigger('click')
  expect(wrapper.emitted('update:date').at(-1)).toEqual(['2026-10-15'])
  expect(wrapper.emitted('update:clock').at(-1)).toEqual(['04:05:06'])
  expect(wrapper.find('#reward-timepicker').exists()).toBe(false)
})

it.each([390, 1440])('奖励预览和日期弹层跨双端样式断点保持实例、焦点和草稿：%ipx', async width => {
  const viewport = installViewport(width)
  const wrapper = mountWorkspace()
  await openManualWithPreview(wrapper)
  const workspace = wrapper.vm.$
  const picker = wrapper.getComponent(RewardDateTimePicker).vm.$
  const preview = document.querySelector('.preview-section')
  const previewText = preview.textContent
  const trigger = document.querySelector('button[aria-label="选择发生日期"]')
  trigger.click(); await flushPromises()
  const day = document.querySelector('#reward-calendar button[data-day][tabindex="0"]')
  day.focus()
  const reads = rewardCatalogApi.getRewardCatalog.mock.calls.length
  for (const next of [480, 481, 767, 767.5, 768, 1080, 1081, 320, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.vm.$).toBe(workspace)
    expect(wrapper.getComponent(RewardDateTimePicker).vm.$).toBe(picker)
    expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
    expect(document.querySelector('.preview-section')).toBe(preview)
    expect(preview.textContent).toBe(previewText)
    expect(document.activeElement).toBe(day)
    expect(rewardCatalogApi.getRewardCatalog).toHaveBeenCalledTimes(reads)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  }
})

it('报告外部入口复用原工作台，只读取目录而不写入库存', async () => {
  const wrapper = mountWorkspace()
  await wrapper.vm.openReport()
  await flushPromises()
  expect(document.body.querySelector('[role="dialog"] h3').textContent).toBe('导入本地报告')
  expect(document.body.querySelector('.report-workbench')).not.toBeNull()
  expect(rewardCatalogApi.getRewardCatalog).toHaveBeenCalledTimes(1)
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('手工和报告外部入口在账号不可写时同样禁用', async () => {
  const wrapper = mountWorkspace({ disabled: true })
  await wrapper.vm.openManual()
  await wrapper.vm.openReport()
  await flushPromises()
  expect(document.body.querySelector('[role="dialog"]')).toBeNull()
  expect(rewardCatalogApi.getRewardCatalog).not.toHaveBeenCalled()
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

describe('历练按次数补录', () => {
  beforeEach(() => rewardCatalogApi.getRewardCatalog.mockResolvedValue(trainingCatalog))

  it.each(['代号鸢', '如鸢'])('%s经验展示八个具名档位，绝境六次预览并确认后才提交兵书', async game => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: [] })
    const write = vi.spyOn(Storage.prototype, 'setItem')
    const wrapper = mountWorkspace({ game })
    await openTraining(wrapper, { group: 'experience', level: 8, runs: '6' })
    expect(visibleTrainingLevels()).toEqual([1,2,3,4,5,6,7,8])
    expect(Array.from(document.querySelectorAll('#training-level option')).slice(1).map(option => option.textContent))
      .toEqual(['新手历练', '初级历练', '中级历练', '高级历练', '终极历练', '实战历练', '鏖战历练', '绝境历练'])
    expect(document.querySelector('.training-level-settings')).toBeNull()
    expect(document.querySelector('.training-draft-rewards').textContent).toContain('兵书残卷 +600')
    expect(document.querySelector('.training-draft-rewards').textContent).toContain('兵书全卷 +54')
    await clickElement(bodyButton('加入本次记录'))
    expect(document.querySelector('.training-records li').textContent).toContain('经验 · 绝境历练')
    expect(document.querySelector('.training-records button[aria-label^="编辑"]').getAttribute('aria-label')).toBe('编辑经验 · 绝境历练')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record').textContent).toContain('兵书残卷')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(write).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录 1 条'))
    const documentSent = inventoryApi.importInventory.mock.calls[0][0]
    expect(documentSent.records).toHaveLength(1)
    expect(documentSent.records[0]).toMatchObject({ account_id: 'acc-1', record_type: 'reward_delta', entity_type: 'item', acquisition_channel: '历练' })
    expect(documentSent.records[0].entries.map(entry => [entry.id, entry.count])).toEqual([['bingshucanjuan', 600], ['bingshuquanjuan', 54]])
    expect(documentSent.records[0]).not.toHaveProperty('stamina_cost')
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
  })

  it('经验与修为切换清空关卡、清除预览，保留清单和修为常用设置', async () => {
    localStorage.setItem(trainingLevelKey(), JSON.stringify([12]))
    const write = vi.spyOn(Storage.prototype, 'setItem')
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper, { level: 12, runs: '2' })
    await clickElement(bodyButton('加入本次记录'))
    await clickElement(bodyButton('预览本次流水'))
    await setTrainingField('group', 'experience')
    expect(document.getElementById('training-level').value).toBe('')
    expect(visibleTrainingLevels()).toEqual([1,2,3,4,5,6,7,8])
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.row-error').textContent).toContain('档位')
    await setTrainingField('level', 1)
    await setTrainingField('runs', '3')
    expect(document.querySelectorAll('.training-draft-rewards .training-reward-chip')).toHaveLength(1)
    expect(document.querySelector('.training-draft-rewards').textContent).toContain('兵书残卷 +75')
    await clickElement(bodyButton('加入本次记录'))
    await setTrainingField('group', 'ds')
    expect(document.getElementById('training-level').value).toBe('')
    expect(visibleTrainingLevels()).toEqual([12])
    expect(document.querySelector('.training-level-settings')).not.toBeNull()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(2)
    await setTrainingField('level', 12)
    await setTrainingField('group', 'yy')
    expect(document.getElementById('training-level').value).toBe('12')
    expect(localStorage.getItem(trainingLevelKey())).toBe('[12]')
    expect(write).not.toHaveBeenCalled()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('混合清单可编辑经验档位、合并相同档位和删除，切材料模式保留准确数量', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: [] })
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper, { runs: '2' })
    await appendTraining('experience', 1, '3')
    await clickElement(bodyButton('加入本次记录'))
    await editTraining(1)
    await setTrainingField('level', 8)
    await setTrainingField('runs', '5')
    await clickElement(bodyButton('保存修改'))
    await setTrainingField('runs', '1')
    await clickElement(bodyButton('加入本次记录'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(2)
    expect(document.querySelectorAll('.training-records li')[1].textContent).toContain('绝境历练6 次')
    await editTraining(1)
    await setTrainingField('runs', '7')
    await clickElement(bodyButton('取消修改'))
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record').textContent).toContain('兵书全卷')
    await deleteTraining(1)
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelector('.basket-list').textContent).not.toContain('兵书')
    await setTrainingField('group', 'experience')
    await setTrainingField('level', 8)
    await setTrainingField('runs', '6')
    await clickElement(bodyButton('按材料填写'))
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    const record = inventoryApi.importInventory.mock.calls[0][0].records[0]
    expect(record.entries.map(entry => [entry.id, entry.count])).toEqual([['jinsishan', 90], ['yushan', 70], ['bingshucanjuan', 600], ['bingshuquanjuan', 54]])
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
  })

  it('新手档只提交残卷，双兵书档目录缺项时阻止补录', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: [] })
    rewardCatalogApi.getRewardCatalog.mockResolvedValue(trainingCatalog.filter(item => item.id !== 'bingshuquanjuan'))
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper, { group: 'experience', level: 8, runs: '6' })
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.error-message').textContent).toContain('bingshuquanjuan')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await setTrainingField('level', 1)
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    const record = inventoryApi.importInventory.mock.calls[0][0].records[0]
    expect(record.entries.map(entry => [entry.id, entry.count])).toEqual([['bingshucanjuan', 150]])
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
  })

  it('默认常用关卡初始化只读；显示全部可选十二关且不写入偏好', async () => {
    const write = vi.spyOn(Storage.prototype, 'setItem')
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    expect(visibleTrainingLevels()).toEqual([4,6,8,10,12])
    expect(document.querySelectorAll('.training-level-options input')).toHaveLength(12)
    await showAllTrainingLevels()
    expect(visibleTrainingLevels()).toEqual([1,2,3,4,5,6,7,8,9,10,11,12])
    expect(write).not.toHaveBeenCalled()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('勾选常用独立保存；取消已选关卡保留选择、数量与当前预览正文', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await appendTraining('ds', 12, 7)
    await clickElement(bodyButton('加入本次记录'))
    await editTraining(0)
    await clickElement(bodyButton('预览本次流水'))
    const preview = document.body.querySelector('.preview-section').textContent
    await setCommonTrainingLevel(1, true)
    await setCommonTrainingLevel(8, false)
    expect(JSON.parse(localStorage.getItem(trainingLevelKey()))).toEqual([1,4,6,10,12])
    expect(visibleTrainingLevels()).toEqual([1,4,6,8,10,12])
    expect(document.getElementById('training-level').value).toBe('8')
    expect(document.querySelector('#training-level option[value="8"]').textContent).toContain('当前选择')
    expect(document.body.querySelector('.preview-section').textContent).toBe(preview)
    await clickElement(bodyButton('确认补录 1 条'))
    expect(inventoryApi.importInventory.mock.calls[0][0].records[0].entries.map(entry => [entry.id, entry.count])).toEqual([['jinsishan',225], ['yushan',175], ['bawanglei',420], ['mulanzhuilu',315]])
  })

  it('常用偏好重开、清空与重新挂载保留，至少一关且不误选关卡', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    for (const level of [4,6,10,12]) await setCommonTrainingLevel(level, false)
    expect(document.querySelector('.training-level-options input[value="8"]').disabled).toBe(true)
    await setCommonTrainingLevel(8, false)
    expect(JSON.parse(localStorage.getItem(trainingLevelKey()))).toEqual([8])
    await clickElement(document.querySelector('.basket-heading button'))
    expect(visibleTrainingLevels()).toEqual([8])
    expect(document.getElementById('training-level').value).toBe('')
    await clickElement(document.body.querySelector('.close-button'))
    await openTraining(wrapper)
    expect(visibleTrainingLevels()).toEqual([8])
    wrapper.unmount()
    const remounted = mountWorkspace({ game: '代号鸢' })
    await openTraining(remounted)
    expect(visibleTrainingLevels()).toEqual([8])
    expect(document.querySelector('.training-level-options input[value="8"]').checked).toBe(true)
  })

  it('常用设置按账号与游戏隔离，切换重读且不写错对象', async () => {
    localStorage.setItem(trainingLevelKey(), '[1,3]')
    localStorage.setItem(trainingLevelKey('acc-2'), '[2,5]')
    localStorage.setItem(trainingLevelKey('acc-1', '如鸢'), '[7,11]')
    const write = vi.spyOn(Storage.prototype, 'setItem')
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper, { level: 1 })
    expect(visibleTrainingLevels()).toEqual([1,3])
    await showAllTrainingLevels()
    await wrapper.setProps({ accountId: 'acc-2' })
    await openTraining(wrapper, { level: 2 })
    expect(visibleTrainingLevels()).toEqual([2,5])
    expect(document.querySelector('.training-show-all input').checked).toBe(false)
    await wrapper.setProps({ accountId: 'acc-1', game: '如鸢' })
    await openTraining(wrapper, { level: 7 })
    expect(visibleTrainingLevels()).toEqual([7,11])
    expect(write).not.toHaveBeenCalled()
    await setCommonTrainingLevel(9, true)
    expect(write).toHaveBeenCalledWith(trainingLevelKey('acc-1', '如鸢'), '[7,9,11]')
    expect(localStorage.getItem(trainingLevelKey())).toBe('[1,3]')
    expect(localStorage.getItem(trainingLevelKey('acc-2'))).toBe('[2,5]')
    await wrapper.setProps({ accountId: '' })
    expect(document.body.querySelector('.reward-panel')).toBeNull()
    expect(write).toHaveBeenCalledTimes(1)
  })

  it.each(['bad-json', '[]', '{}', '[0,13]', '["4"]', 'null'])('无效已存偏好%s回退默认，不写入修复或阻止计算', async raw => {
    localStorage.setItem(trainingLevelKey(), raw)
    const write = vi.spyOn(Storage.prototype, 'setItem')
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    expect(visibleTrainingLevels()).toEqual([4,6,8,10,12])
    expect(document.body.textContent).toContain('已恢复默认')
    expect(write).not.toHaveBeenCalled()
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record')).not.toBeNull()
  })

  it('读取乱序重复偏好排序去重，存储不可用时会话内仍能配置与计算', async () => {
    localStorage.setItem(trainingLevelKey(), '[12,1,1,8]')
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    expect(visibleTrainingLevels()).toEqual([1,8,12])
    const write = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new DOMException('storage unavailable', 'QuotaExceededError') })
    await setCommonTrainingLevel(5, true)
    expect(visibleTrainingLevels()).toEqual([1,5,8,12])
    expect(document.body.textContent).toContain('仅在本次页面内生效')
    await setTrainingField('level', 5)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record').textContent).toContain('翠扇')
    write.mockRestore()
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new DOMException('blocked', 'SecurityError') })
    await wrapper.setProps({ game: '如鸢' })
    await openTraining(wrapper)
    expect(visibleTrainingLevels()).toEqual([4,6,8,10,12])
    expect(document.body.textContent).toContain('无法读取常用关卡')
  })

  it('低关卡单材料与多材料一起提交，图标对应稳定ID，加载失败仍保留材料名与数量', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await showAllTrainingLevels()
    await setTrainingField('level', 1)
    await appendTraining('ds', 2, 7)
    await appendTraining('yy', 3, 1)
    const ids = ['juanshan','zhuojiu','tongjing','liubojing']
    for (const selector of ['.basket-list']) {
      const images = Array.from(document.querySelectorAll(`${selector} .reward-item-icon img`))
      expect(images.map(img => img.getAttribute('src'))).toEqual(ids.map(id => `/inventory-icons/items/${id}.webp`))
      expect(images.every(img => img.alt === '' && img.parentElement.getAttribute('aria-hidden') === 'true')).toBe(true)
    }
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelectorAll('.record-rewards .reward-item-icon img')).toHaveLength(4)
    document.querySelector('.basket-list img').dispatchEvent(new Event('error'))
    await flushPromises()
    expect(document.querySelector('.basket-list li').textContent).toContain('绢扇')
    expect(document.querySelector('.basket-list li').textContent).toContain('+75')
    expect(document.querySelector('.record-rewards').textContent).toContain('绢扇')
    expect(document.querySelectorAll('img[src="/inventory-icons/items/juanshan.webp"]')).toHaveLength(0)
    await clickElement(bodyButton('确认补录 1 条'))
    expect(inventoryApi.importInventory.mock.calls[0][0].records[0].entries.map(entry => [entry.id, entry.count])).toEqual([['juanshan',75], ['zhuojiu',175], ['tongjing',25], ['liubojing',15]])
  })

  it.each(['代号鸢', '如鸢'])('%s单个录入区支持多关卡，待加入内容参与预览且材料合计正确', async game => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game })
    await openTraining(wrapper); await showAllTrainingLevels()
    await setTrainingField('level', 7); await setTrainingField('runs', 2)
    await appendTraining('fh', 8, 2); await appendTraining('fh', 9, 2)
    expect(document.querySelectorAll('.training-selection')).toHaveLength(1)
    expect(document.querySelectorAll('.training-records li')).toHaveLength(2)
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+170','+220','+70'])
    await appendTraining('ds', 7, 2)
    expect(document.querySelectorAll('.training-records li')).toHaveLength(3)
    expect(document.body.textContent).toContain('当前输入会参与预览')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelectorAll('.preview-record')).toHaveLength(1)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录 1 条'))
    const record = inventoryApi.importInventory.mock.calls[0][0].records[0]
    expect(record).toMatchObject({ record_type: 'reward_delta', acquisition_channel: '历练', entity_type: 'item', account_id: 'acc-1' })
    expect(record.entries.map(entry => [entry.id,entry.count])).toEqual([['jinsishan',170],['yushan',220],['xianmenshan',70],['baimozhijiu',80],['lingshanquan',60]])
    expect(record).not.toHaveProperty('stamina_cost')
  })

  it('加入后保留类型关卡、不重复计入；重复关卡合并次数，连续点击不重复加入', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    const runsFocus = vi.spyOn(document.getElementById('training-runs'), 'focus')
    await clickElement(bodyButton('加入本次记录'))
    expect(runsFocus).not.toHaveBeenCalled()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    expect(document.querySelector('.training-records li').textContent).toContain('5 次')
    expect(document.getElementById('training-level').value).toBe('8')
    expect(document.getElementById('training-runs').value).toBe('1')
    expect(bodyButton('加入本次记录').disabled).toBe(true)
    await clickElement(bodyButton('加入本次记录'))
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+225', '+175'])
    await setTrainingField('runs', 2)
    await clickElement(bodyButton('加入本次记录'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    expect(document.querySelector('.training-records li').textContent).toContain('7 次')
    expect(document.body.textContent).toContain('已合并相同关卡')
    expect(runsFocus).not.toHaveBeenCalled()
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+315', '+245'])
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record').textContent).toContain('+ 315')
  })

  it('编辑替换原次数，取消恢复原记录，删除重算且模式切换复制全部材料', async () => {
    const wrapper = mountWorkspace({ game: '如鸢' })
    await openTraining(wrapper); await appendTraining('ds', 12, 7)
    await clickElement(bodyButton('加入本次记录'))
    await editTraining(1)
    expect(document.activeElement).toBe(document.getElementById('training-runs'))
    await setTrainingField('runs', 5)
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+225', '+175', '+300', '+225'])
    await clickElement(bodyButton('取消修改'))
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+225', '+175', '+420', '+315'])
    await editTraining(1); await setTrainingField('runs', 5)
    await clickElement(bodyButton('保存修改'))
    await clickElement(bodyButton('预览本次流水'))
    await deleteTraining(0)
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    expect(document.activeElement).toBe(document.getElementById('training-runs'))
    await clickElement(bodyButton('按材料填写'))
    expect(document.querySelector('input[aria-label="霸王泪数量"]').value).toBe('300')
    await clickElement(bodyButton('按次数填写')); await clickElement(bodyButton('替换并按次数填写'))
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+300', '+225'])
    await deleteTraining(0)
    expect(document.querySelectorAll('.training-records li')).toHaveLength(0)
    expect(document.querySelectorAll('.basket-list li')).toHaveLength(0)
  })

  it('编辑到已存在关卡合并；未保存输入不能被编辑其他记录覆盖', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper); await appendTraining('fh', 10, 2)
    await clickElement(bodyButton('加入本次记录'))
    await editTraining(1); await setTrainingField('level', 8)
    await editTraining(0)
    expect(document.querySelector('.error-message').textContent).toContain('请先加入当前输入')
    expect(document.getElementById('training-runs').value).toBe('2')
    await clickElement(bodyButton('保存修改'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    expect(document.querySelector('.training-records li').textContent).toContain('7 次')
    expect(Array.from(document.querySelectorAll('.training-count')).map(el => el.textContent)).toEqual(['+315', '+245'])
  })

  it('同关卡合并溢出与跨关卡材料合计超限阻止加入和预览，原清单保留', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper); await showAllTrainingLevels()
    await setTrainingField('level', 2); await setTrainingField('runs', '85899345')
    await clickElement(bodyButton('加入本次记录'))
    await setTrainingField('runs', 1)
    await clickElement(bodyButton('加入本次记录'))
    expect(document.querySelector('.error-message')).not.toBeNull()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(1)
    expect(document.querySelector('.training-records li').textContent).toContain('85899345 次')
    await setTrainingField('level', 1); await setTrainingField('runs', 2)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.error-message').textContent).toContain('合计数量')
    expect(document.querySelector('.error-message a').getAttribute('href')).toBe('#training-runs')
    expect(document.querySelector('.preview-section')).toBeNull()
    await setTrainingField('runs', 1)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-record').textContent).toContain('2147483640')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it.each(['加入本次记录', '预览本次流水', '按材料填写'])('缺少关卡时点击%s聚焦就地提示，不跳到顶部或聚焦次数输入', async action => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await setTrainingField('level', '')
    const runsFocus = vi.spyOn(document.getElementById('training-runs'), 'focus')
    await clickElement(bodyButton(action))
    const fieldError = document.getElementById('training-error')
    expect(fieldError.textContent).toContain('请选择第 1 至 12 关')
    expect(document.activeElement).toBe(fieldError)
    expect(document.getElementById('training-level').getAttribute('aria-describedby')).toBe('training-error')
    expect(Element.prototype.scrollIntoView).toHaveBeenLastCalledWith({ block: 'nearest' })
    expect(Element.prototype.scrollIntoView.mock.instances.at(-1)).toBe(fieldError)
    expect(runsFocus).not.toHaveBeenCalled()
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelectorAll('.training-records li')).toHaveLength(0)
    expect(bodyButton('按次数填写').getAttribute('aria-pressed')).toBe('true')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('未完成或非法的当前输入阻止整笔与材料切换；缺目录项不丢失原记录', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper); await clickElement(bodyButton('加入本次记录'))
    await setTrainingField('group', 'ds'); await setTrainingField('level', '')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.querySelector('.error-message a').getAttribute('href')).toBe('#training-level')
    await clickElement(document.querySelector('.error-message a'))
    expect(document.activeElement).toBe(document.getElementById('training-level'))
    await clickElement(bodyButton('按材料填写'))
    expect(bodyButton('按次数填写').getAttribute('aria-pressed')).toBe('true')
    await setTrainingField('level', 12)
    for (const value of ['', '0', '1e2', '35791395']) {
      await setTrainingField('runs', value)
      await clickElement(bodyButton('预览本次流水'))
      expect(document.querySelector('.preview-section')).toBeNull()
      expect(document.querySelector('.error-message a').getAttribute('href')).toBe('#training-runs')
    }
    await setTrainingField('runs', 7); await appendTraining('yy', 4, 1)
    await clickElement(bodyButton('加入本次记录'))
    rewardCatalogApi.getRewardCatalog.mockResolvedValue(trainingCatalog.filter(item => item.id !== 'tongjing'))
    await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
    await clickElement(bodyButton('预览本次流水'))
    expect(document.querySelector('.error-message').textContent).toContain('tongjing')
    expect(document.querySelectorAll('.training-records li')).toHaveLength(3)
    expect(document.querySelectorAll('.basket-list li')).toHaveLength(0)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('网络结果不明时锁定录入、编辑、删除，同ID正文重试；清空与账号变化清理清单', async () => {
    inventoryApi.importInventory.mockRejectedValueOnce(new Error('Failed to fetch')).mockResolvedValueOnce({ accepted: 0, duplicates: 1, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game: '如鸢' })
    await openTraining(wrapper); await appendTraining('ds', 12, 7)
    await clickElement(bodyButton('预览本次流水')); await clickElement(bodyButton('确认补录 1 条'))
    const first = JSON.stringify(inventoryApi.importInventory.mock.calls[0][0])
    for (const selector of ['#training-runs', '.add-training', '.training-records button', '.training-show-all input', '.training-level-options input']) expect(document.querySelector(selector).matches(':disabled')).toBe(true)
    await setCommonTrainingLevel(1, true)
    expect(localStorage.getItem(trainingLevelKey('acc-1', '如鸢'))).toBeNull()
    await clickElement(bodyButton('原样重试补录'))
    expect(JSON.stringify(inventoryApi.importInventory.mock.calls[1][0])).toBe(first)
    await clickElement(bodyButton('再添加一条'))
    await clickElement(bodyButton('历练'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(0)
    await setTrainingField('group', 'fh'); await setTrainingField('level', 8)
    await appendTraining('ds', 12, 7)
    await clickElement(document.querySelector('.basket-heading button'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(0)
    expect(document.getElementById('training-level').value).toBe('')
    await setTrainingField('group', 'fh'); await setTrainingField('level', 8)
    await appendTraining('yy', 4, 1)
    await wrapper.setProps({ game: '代号鸢' })
    await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
    await clickElement(bodyButton('历练'))
    expect(document.querySelectorAll('.training-records li')).toHaveLength(0)
    expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
  })

  it('次数加减允许直接输入，最小1；修改立即更新材料且清除旧预览', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper, { runs: '1' })
    const decrease = document.querySelector('[aria-label="减少完成次数"]')
    const increase = document.querySelector('[aria-label="增加完成次数"]')
    expect(decrease.disabled).toBe(true)
    await clickElement(increase)
    expect(document.getElementById('training-runs').value).toBe('2')
    expect(document.querySelector('.training-draft-rewards').textContent).toContain('+90')
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(decrease)
    expect(document.querySelector('.preview-section')).toBeNull()
    expect(document.getElementById('training-runs').value).toBe('1')
    await setTrainingField('runs', '1e2')
    expect(increase.disabled).toBe(true)
  })

  it.each(['代号鸢', '如鸢'])('%s默认按次数填写，类型和层数留空、次数初值1；校验后焦点留在字段旁，仍可从摘要返回', async game => {
    const wrapper = mountWorkspace({ game })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('历练'))
    expect(bodyButton('按次数填写').getAttribute('aria-pressed')).toBe('true')
    expect(bodyButton('按材料填写').getAttribute('aria-pressed')).toBe('false')
    expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
    expect(document.getElementById('training-level').value).toBe('')
    expect(document.getElementById('training-runs').value).toBe('1')
    expect(document.body.querySelector('.training-picker .row-error')).toBeNull()
    expect(document.getElementById('training-group').getAttribute('aria-invalid')).toBe('false')
    expect(document.getElementById('training-group').hasAttribute('aria-describedby')).toBe(false)
    const settings = document.body.querySelector('.training-level-settings')
    expect(settings.open).toBe(false)
    expect(settings.querySelector('.training-show-all')).not.toBeNull()
    expect(settings.closest('.training-toolbar')).not.toBeNull()
    expect(document.querySelector('.training-help').open).toBe(false)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.error-message').textContent).toContain('请选择风火')
    expect(document.activeElement).toBe(document.getElementById('training-error'))
    await clickElement(document.body.querySelector('.error-message a'))
    expect(document.activeElement).toBe(document.getElementById('training-group'))
    expect(document.getElementById('training-group').getAttribute('aria-describedby')).toBe('training-error')
    expect(document.body.querySelector('.training-picker .row-error').textContent).toContain('请选择风火')
    await setTrainingField('group', 'fh')
    expect(document.body.querySelector('.training-picker .row-error')).toBeNull()
    expect(document.getElementById('training-level').getAttribute('aria-invalid')).toBe('false')
    expect(document.body.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it.each(['代号鸢', '如鸢'])('%s三类十二关依次重算，预览数量一致且不累加，超过6次仍可录入', async game => {
    const wrapper = mountWorkspace({ game })
    await openTraining(wrapper)
    await showAllTrainingLevels()
    const ids = {
      fh: ['juanshan', 'cuishan', 'jinsishan', 'yushan', 'xianmenshan', 'beihuifengshan'],
      ds: ['zhuojiu', 'qingjiu', 'baimozhijiu', 'lingshanquan', 'bawanglei', 'mulanzhuilu'],
      yy: ['tongjing', 'liubojing', 'liujinjing', 'baoshijing', 'shuijing', 'xinghanjing'],
    }
    for (const [group, materials] of Object.entries(ids)) {
      await setTrainingField('group', group)
      for (const [index, [tier, low, high]] of [[0,15], [0,25], [0,25,15], [0,30,20], [1,35,25], [1,40,30], [2,40,30], [2,45,35], [3,45,35], [3,50,40], [4,55,40], [4,60,45]].entries()) {
        const level = index + 1
        await setTrainingField('level', level)
        await setTrainingField('runs', '7')
        const names = materials.slice(tier, tier + (high ? 2 : 1)).map(id => trainingCatalog.find(item => item.id === id).name)
        const lines = document.body.querySelectorAll('.training-draft-rewards .training-reward-chip > span:last-child')
        expect(lines).toHaveLength(high ? 2 : 1)
        expect(lines[0].textContent).toContain(`${names[0]} +${low * 7}`)
        if (high) expect(lines[1].textContent).toContain(`${names[1]} +${high * 7}`)
        await clickElement(bodyButton('预览本次流水'))
        expect(document.body.querySelector('.preview-record').textContent).toContain(`+ ${low * 7}`)
        if (high) expect(document.body.querySelector('.preview-record').textContent).toContain(`+ ${high * 7}`)
        await setTrainingField('runs', '1')
        expect(document.body.querySelector('.preview-section')).toBeNull()
      }
    }
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('按次数清单只读；复制成材料后可修正/加奖励，切回须明确替换', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    expect(document.body.querySelector('.quantity-control')).toBeNull()
    expect(document.body.querySelector('.reward-tile')).toBeNull()
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('按材料填写'))
    expect(document.body.querySelector('.preview-section')).toBeNull()
    const amount = document.body.querySelector('input[aria-label="金丝扇数量"]')
    expect(amount.value).toBe('225')
    amount.value = '999'; amount.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(document.body.querySelector('.reward-tile[aria-label^="添加绢扇"]'))
    await clickElement(bodyButton('按次数填写'))
    expect(document.body.querySelector('.training-replace').textContent).toContain('手工修改及额外奖励不会保留')
    expect(document.body.querySelector('input[aria-label="金丝扇数量"]').value).toBe('999')
    await clickElement(bodyButton('保留按材料填写'))
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.preview-record').textContent).toContain('+ 999')
    await clickElement(bodyButton('按次数填写'))
    await clickElement(bodyButton('替换并按次数填写'))
    expect(document.body.querySelector('.preview-section')).toBeNull()
    expect(document.body.querySelectorAll('.basket-list li')).toHaveLength(2)
    expect(document.body.querySelector('.training-draft-rewards').textContent).toContain('+225')
    await setTrainingField('runs', '1')
    expect(document.body.querySelector('.training-draft-rewards').textContent).toContain('+45')
  })

  it('非法次数和溢出不产生预览或请求，修正时不抢焦点', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    for (const value of ['', '0', '-1', '1.5', '1e2', 'Infinity', 'NaN', '47721859']) {
      await setTrainingField('runs', value)
      await clickElement(bodyButton('预览本次流水'))
      expect(document.body.querySelector('.preview-section')).toBeNull()
      expect(document.body.querySelector('.error-message')).not.toBeNull()
      expect(document.getElementById('training-runs').getAttribute('aria-invalid')).toBe('true')
    }
    document.getElementById('training-runs').focus()
    await setTrainingField('runs', '5')
    expect(document.activeElement).toBe(document.getElementById('training-runs'))
    expect(document.body.querySelector('.error-message')).toBeNull()
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.preview-record')).not.toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('目录缺任一材料整笔阻止，重新读取目录后才允许预览', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValueOnce(trainingCatalog.filter(item => item.id !== 'yushan'))
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    expect(document.body.querySelectorAll('.basket-list li')).toHaveLength(0)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.error-message').textContent).toContain('yushan')
    expect(document.body.querySelector('.preview-section')).toBeNull()
    await clickElement(bodyButton('重新加载奖励目录'))
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelectorAll('.preview-record')).toHaveLength(1)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it.each(['', 'unknown'])('未知游戏%s禁用预设但保留原材料录入', async game => {
    const wrapper = mountWorkspace({ game })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('历练'))
    expect(bodyButton('按次数填写').disabled).toBe(true)
    expect(bodyButton('按材料填写').getAttribute('aria-pressed')).toBe('true')
    expect(document.body.textContent).toContain('没有已核实')
    await clickElement(document.body.querySelector('.reward-tile[aria-label^="添加金丝扇"]'))
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.preview-record').textContent).toContain('金丝扇')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it.each(['代号鸢', '如鸢'])('%s预览后才确认：v2单笔、当前目录名、真实时间和无体力字段，成功仍发刷新事件', async game => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue(trainingCatalog.map(item => item.id === 'jinsishan' ? { ...item, name: '目录中的金丝扇' } : item))
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 1, superseded: 0, warnings: ['已被盘点覆盖'] })
    const wrapper = mountWorkspace({ game, latestInventoryAt: '2026-10-02T00:00:00Z' })
    await openTraining(wrapper)
    const datetime = wrapper.findComponent(RewardDateTimePicker)
    datetime.vm.$emit('update:date', '2026-09-30')
    datetime.vm.$emit('update:clock', '10:12:34')
    await flushPromises()
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.preview-section').textContent).toContain(`游戏：${game}`)
    expect(document.body.querySelector('.preview-section').textContent).toContain('已同步或录入过的同一笔奖励，请勿再次补录')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录 1 条'))
    const documentSent = inventoryApi.importInventory.mock.calls[0][0]
    expect(documentSent.version).toBe(2)
    expect(documentSent.records).toHaveLength(1)
    expect(documentSent.records[0]).toEqual({
      record_id: expect.stringMatching(/^yuanhub:reward:/), account_id: 'acc-1',
      record_type: 'reward_delta', entity_type: 'item', acquisition_channel: '历练',
      effective_at: new Date('2026-09-30T10:12:34').toISOString(),
      entries: [{ id: 'jinsishan', name: '目录中的金丝扇', count: 225 }, { id: 'yushan', name: '羽扇', count: 175 }],
    })
    expect(document.body.querySelector('.result').textContent).toContain('仅历史 1 条')
    expect(document.body.querySelector('.result').textContent).toContain('已被盘点覆盖')
    expect(document.body.querySelector('.result').textContent).not.toContain('库存已增加')
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
    await clickElement(bodyButton('再添加一条'))
    await clickElement(bodyButton('历练'))
    await clickElement(bodyButton('按次数填写'))
    expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
    expect(document.getElementById('training-runs').value).toBe('1')
  })

  it('双击不重复请求，未知网络结果锁定同ID正文重试，重复结果不声称增加库存', async () => {
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValueOnce(pending.promise).mockResolvedValueOnce({ accepted: 0, duplicates: 1, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await clickElement(bodyButton('预览本次流水'))
    const submit = bodyButton('确认补录 1 条')
    submit.click(); submit.click()
    await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const original = JSON.parse(JSON.stringify(inventoryApi.importInventory.mock.calls[0][0]))
    pending.reject(new Error('Failed to fetch'))
    await flushPromises()
    expect(document.getElementById('training-runs').matches(':disabled')).toBe(true)
    expect(bodyButton('按材料填写').matches(':disabled')).toBe(true)
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.importInventory.mock.calls[1][0]).toEqual(original)
    expect(document.body.querySelector('.result').textContent).toContain('记录已存在，未重复补录')
    expect(bodyButton('确认补录')).toBeUndefined()
  })

  it('清空和切渠道清理公式草稿，转换后的材料也不会遗留到其他渠道', async () => {
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(document.body.querySelector('.basket-heading button'))
    expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
    expect(document.getElementById('training-level').value).toBe('')
    expect(document.getElementById('training-runs').value).toBe('1')
    expect(document.body.querySelector('.preview-section')).toBeNull()
    await setTrainingField('group', 'fh'); await setTrainingField('level', 8)
    await clickElement(bodyButton('按材料填写'))
    await clickElement(bodyButton('其他奖励'))
    expect(document.body.querySelectorAll('.basket-list li')).toHaveLength(0)
    await clickElement(bodyButton('历练'))
    await clickElement(bodyButton('按次数填写'))
    expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
  })

  it('同日同关卡的下一批使用新的随机ID，不复用日常固定ID', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    const datetime = wrapper.findComponent(RewardDateTimePicker)
    const fillTime = async () => {
      datetime.vm.$emit('update:date', '2026-10-03')
      datetime.vm.$emit('update:clock', '10:00:00')
      await flushPromises()
    }
    await fillTime()
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    const first = inventoryApi.importInventory.mock.calls[0][0].records[0]
    await clickElement(bodyButton('再添加一条'))
    await clickElement(bodyButton('历练')); await clickElement(bodyButton('按次数填写'))
    await setTrainingField('group', 'fh'); await setTrainingField('level', 8); await setTrainingField('runs', 5)
    await fillTime()
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    const second = inventoryApi.importInventory.mock.calls[1][0].records[0]
    expect(first.record_id).not.toBe(second.record_id)
    expect(first.effective_at).toBe(second.effective_at)
    expect(first.entries).toEqual(second.entries)
  })

  it('响应无有效计数时原样重试；明确422拒绝后允许修正数量', async () => {
    inventoryApi.importInventory.mockResolvedValueOnce({ accepted: 1 })
      .mockRejectedValueOnce(Object.assign(new Error('服务端校验拒绝'), { status: 422 }))
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    expect(document.body.querySelector('.error-message').textContent).toContain('未收到有效')
    expect(document.getElementById('training-runs').matches(':disabled')).toBe(true)
    const first = JSON.stringify(inventoryApi.importInventory.mock.calls[0][0])
    await clickElement(bodyButton('原样重试补录'))
    expect(JSON.stringify(inventoryApi.importInventory.mock.calls[1][0])).toBe(first)
    expect(document.getElementById('training-runs').matches(':disabled')).toBe(false)
    await setTrainingField('runs', 7)
    expect(document.body.querySelector('.preview-section')).toBeNull()
    expect(document.body.querySelector('.training-draft-rewards').textContent).toContain('+315')
  })

  it.each([{ accountId: 'acc-2' }, { game: '如鸢' }, { accountId: '' }])('账号/版本变化%s清理草稿，晚到提交不能误刷新', async changed => {
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValue(pending.promise)
    const wrapper = mountWorkspace({ game: '代号鸢' })
    await openTraining(wrapper)
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 1 条'))
    await wrapper.setProps(changed)
    pending.resolve({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    await flushPromises()
    expect(document.body.querySelector('[role="dialog"]')).toBeNull()
    expect(wrapper.emitted('imported')).toBeUndefined()
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    expect(document.body.querySelectorAll('.basket-list li')).toHaveLength(0)
    if (changed.game) {
      await clickElement(bodyButton('历练'))
      expect(bodyButton('按次数填写').disabled).toBe(false)
      await clickElement(bodyButton('按次数填写'))
      expect(document.querySelector('#training-group [aria-pressed="true"]')).toBeNull()
      expect(document.getElementById('training-level').value).toBe('')
      expect(document.getElementById('training-runs').value).toBe('1')
    }
  })

  it('无账号、目录读取失败和卸载期间不产生错误导入或刷新', async () => {
    const wrapper = mountWorkspace({ accountId: '', game: '代号鸢' })
    await openTraining(wrapper)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.error-message').textContent).toContain('子账号')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await wrapper.setProps({ accountId: 'acc-1' })
    rewardCatalogApi.getRewardCatalog.mockRejectedValueOnce(new Error('目录读取失败'))
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    expect(document.body.querySelector('.manual-form')).toBeNull()
    expect(document.body.querySelector('.error-message').textContent).toContain('目录读取失败')
    await clickElement(bodyButton('重新加载奖励目录'))
    await clickElement(bodyButton('历练'))
    await clickElement(bodyButton('按次数填写'))
    await setTrainingField('group', 'fh'); await setTrainingField('level', 8)
    await clickElement(bodyButton('预览本次流水'))
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValue(pending.promise)
    await clickElement(bodyButton('确认补录 1 条'))
    wrapper.unmount()
    pending.resolve({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
    await flushPromises()
    expect(wrapper.emitted('imported')).toBeUndefined()
    expect(document.body.querySelector('[role="dialog"]')).toBeNull()
  })
})

describe('奖励补录工作台弹层', () => {
  it('白金币日常与月卡按钮每次加减10，保留月卡65的个位', async () => {
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    const select = document.body.querySelector('[aria-label="月卡奖励档位"]')
    select.value = 'xingguang'
    select.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    await clickElement(bodyButton('密探日常 50'))
    for (const [channel, initial] of [['月卡奖励', 65], ['密探日常', 50]]) {
      const input = document.querySelector(`input[aria-label="${channel}白金币数量"]`)
      expect(input.value).toBe(String(initial))
      await clickElement(document.querySelector(`[aria-label="增加白金币 · ${channel}"]`))
      expect(input.value).toBe(String(initial + 10))
      await clickElement(document.querySelector(`[aria-label="减少白金币 · ${channel}"]`))
      expect(input.value).toBe(String(initial))
    }
  })

  it.each([['xingguang', 65], ['yuehua', 80], ['zhaoyang', 90]])('月卡档位%s可与日常50同时录入，保留来源游戏日ID', async (tier, count) => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 2, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    const select = document.body.querySelector('[aria-label="月卡奖励档位"]')
    select.value = tier; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    expect(document.body.querySelector('input[aria-label="月卡奖励白金币数量"]').value).toBe(String(count))
    await clickElement(bodyButton('密探日常 50'))
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录 2 条'))
    const records = inventoryApi.importInventory.mock.calls[0][0].records
    expect(records.map(record => record.entries[0].count)).toEqual([count, 50])
    expect(records[0].record_id).toBe('yuanhub:daily-whitecoin:monthly-card:2026-09-30')
    expect(records[0].record_type).toBe('reward_delta')
  })

  it('云端档位只预填建议、不勾选或入账；迟到的账号A设置不污染B', async () => {
    const request = deferred()
    plannerApi.getTrainingWorkspace.mockReturnValueOnce(request.promise)
    const wrapper = mountWorkspace()
    await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
    expect(document.body.querySelector('.basket-empty')).not.toBeNull()
    await wrapper.setProps({ accountId: 'acc-2' })
    plannerApi.getTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc-2', revision: 1,
      stamina_sources: { monthly_card: { tier: 'xingguang' }, fixed_sources: [] } })
    await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
    request.resolve({ schema_version: 1, account_id: 'acc-1', revision: 2,
      stamina_sources: { monthly_card: { tier: 'zhaoyang' }, fixed_sources: [] } }); await flushPromises()
    expect(document.body.querySelector('[aria-label="月卡奖励档位"]').value).toBe('xingguang')
    expect(bodyButton('月卡奖励 65')).toBeDefined()
    expect(document.body.querySelector('.basket-empty')).not.toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('云端默认值读取失败仍可手选；迟到的默认值不改写已录入65', async () => {
    const request = deferred(); plannerApi.getTrainingWorkspace.mockReturnValueOnce(request.promise)
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    const quantity = document.body.querySelector('input[aria-label="月卡奖励白金币数量"]')
    quantity.value = '65'; quantity.dispatchEvent(new Event('input', { bubbles: true })); await flushPromises()
    request.resolve({ schema_version: 1, account_id: 'acc-1', revision: 2,
      stamina_sources: { monthly_card: { tier: 'zhaoyang' }, fixed_sources: [] } }); await flushPromises()
    expect(quantity.value).toBe('65')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.preview-record').textContent).toContain('+ 65')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })
  it('快捷预填来源数量，但没有选择记录用途时不能预览或提交', async () => {
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper)
    expect(document.body.querySelector('input[aria-label="月卡奖励白金币数量"]').value).toBe('60')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.error-message').textContent).toContain('请选择新增收入或补标')
    expect(document.body.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('同一天可以同时勾选密探50和月卡60，一次提交合计110且分别保存来源及ID', async () => {
    inventoryApi.importInventory.mockResolvedValue({ accepted: 2, duplicates: 0, history_only: 0, superseded: 0 })
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    await clickElement(bodyButton('密探日常 50'))
    const receipt = document.body.querySelector('.reward-receipt')
    expect(document.body.querySelector('.manual-columns .reward-picker')).not.toBeNull()
    expect(receipt).not.toBeNull()
    expect(receipt.querySelectorAll('.basket-list li')).toHaveLength(2)
    expect(receipt.textContent).toContain('月卡奖励')
    expect(receipt.textContent).toContain('密探日常')
    expect(receipt.textContent).toContain('合计 110 白金币')
    expect(receipt.querySelector('.preview-button')).not.toBeNull()
    expect(document.body.querySelector('.daily-source-list')).toBeNull()
    expect(document.body.querySelectorAll('.shortcut-options [aria-pressed="true"]')).toHaveLength(2)
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelectorAll('.preview-record')).toHaveLength(2)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录 2 条'))
    const records = inventoryApi.importInventory.mock.calls[0][0].records
    expect(records.map(record => [record.acquisition_channel, record.entries[0].count])).toEqual([['月卡奖励', 60], ['密探日常', 50]])
    expect(new Set(records.map(record => record.record_id)).size).toBe(2)
    expect(records.every(record => record.account_id === 'acc-1')).toBe(true)
  })

  it('快捷来源数量可分别调整，取消月卡不会移除或改写密探数量', async () => {
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    await clickElement(bodyButton('密探日常 50'))
    const amount = document.body.querySelector('input[aria-label="密探日常白金币数量"]')
    amount.value = '70'; amount.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelector('.reward-receipt').textContent).toContain('合计 130 白金币')
    await clickElement(bodyButton('月卡奖励 60'))
    expect(document.body.querySelector('.reward-receipt').textContent).toContain('合计 70 白金币')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelectorAll('.preview-record')).toHaveLength(1)
    expect(document.body.querySelector('.preview-record').textContent).toContain('密探日常')
    expect(document.body.querySelector('.preview-record').textContent).toContain('+ 70')
  })

  it('快捷来源复用本次入账的数量、移除和清空操作，清空后恢复普通选取', async () => {
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    await clickElement(bodyButton('密探日常 50'))
    const receipt = document.body.querySelector('.reward-receipt')
    const labelButton = label => receipt.querySelector(`button[aria-label="${label}"]`)
    expect(document.body.querySelector('.reward-tile').disabled).toBe(true)
    await clickElement(labelButton('增加白金币 · 月卡奖励'))
    expect(receipt.querySelector('input[aria-label="月卡奖励白金币数量"]').value).toBe('70')
    await clickElement(labelButton('减少白金币 · 月卡奖励'))
    expect(receipt.querySelector('input[aria-label="月卡奖励白金币数量"]').value).toBe('60')
    await clickElement(labelButton('移除白金币 · 月卡奖励'))
    expect(receipt.querySelectorAll('.basket-list li')).toHaveLength(1)
    expect(receipt.textContent).toContain('合计 50 白金币')
    expect(document.body.querySelector('.shortcut-options button[aria-pressed="true"]').textContent).toContain('密探日常')
    await clickElement(receipt.querySelector('.text-button'))
    expect(receipt.querySelector('.basket-empty')).not.toBeNull()
    expect(receipt.querySelector('.preview-button').disabled).toBe(true)
    expect(document.body.querySelector('select[aria-label="日常记录用途"]')).toBeNull()
    const coin = document.body.querySelector('.reward-tile[aria-label^="添加白金币"]')
    expect(coin.disabled).toBe(false)
    await clickElement(coin)
    expect(receipt.querySelector('input[aria-label="白金币数量"]').value).toBe('10')
  })

  it('新增日常收入复用同一来源/游戏日 ID，重复提交冲突不换 ID 绕过去重', async () => {
    inventoryApi.importInventory.mockResolvedValueOnce({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0 })
      .mockRejectedValueOnce(Object.assign(new Error('conflict'), { status: 409 }))
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'income')
    await clickElement(bodyButton('预览本次流水'))
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('确认补录'))
    const original = inventoryApi.importInventory.mock.calls[0][0].records[0]
    expect(original.record_id).toBe('yuanhub:daily-whitecoin:monthly-card:2026-09-30')
    expect(original.acquisition_channel).toBe('月卡奖励')
    expect(original.entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 60 }])
    expect(inventoryApi.getCurrent).not.toHaveBeenCalled()
    await clickElement(bodyButton('再添加一条'))
    await clickElement(bodyButton('月卡奖励 60'))
    const datetime = wrapper.findComponent(RewardDateTimePicker)
    datetime.vm.$emit('update:date', '2026-09-30')
    datetime.vm.$emit('update:clock', '10:00:01')
    await flushPromises()
    const select = document.body.querySelector('select[aria-label="日常记录用途"]')
    select.value = 'income'; select.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录'))
    expect(inventoryApi.importInventory.mock.calls[1][0].records[0].record_id).toBe(original.record_id)
    expect(document.body.querySelector('.error-message').textContent).toContain('未重复入账')
  })

  it.each([
    [[], '尚无白金币'],
    [[{ entity_type: 'item', full_baseline_at: new Date(2026, 8, 30, 9).toISOString() }], '晚于白金币'],
    [[{ entity_type: 'agent', full_baseline_at: new Date(2026, 8, 30, 11).toISOString() }], '尚无白金币'],
  ])('补标拒绝无效或未覆盖白金币的基线 %#', async (current, message) => {
    inventoryApi.getCurrent.mockResolvedValue(current)
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'annotation')
    await clickElement(bodyButton('预览本次流水'))
    expect(document.body.querySelector('.error-message').textContent).toContain(message)
    expect(document.body.querySelector('.preview-section')).toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('补标发送真实发生时间，网络失败后原样重试，覆盖基线前奖励由服务端仅记历史', async () => {
    inventoryApi.getCurrent.mockResolvedValue(coveredCoin())
    inventoryApi.importInventory.mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockResolvedValueOnce({ accepted: 1, duplicates: 0, history_only: 1, superseded: 0 })
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'annotation')
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录'))
    const payload = inventoryApi.importInventory.mock.calls[0][0]
    expect(payload.records[0].effective_at).toBe(new Date(2026, 8, 30, 10).toISOString())
    expect(inventoryApi.getCurrent).toHaveBeenCalledTimes(2)
    expect(inventoryApi.getCurrent).toHaveBeenCalledWith({ accountId: 'acc-1', entityType: 'item' }, { fresh: true })
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.importInventory.mock.calls[1][0]).toBe(payload)
    expect(inventoryApi.getCurrent).toHaveBeenCalledTimes(2)
    expect(document.body.querySelector('.result').textContent).toContain('仅历史 1')
  })

  it('预览后白金币基线失效时阻止补标提交', async () => {
    inventoryApi.getCurrent.mockResolvedValueOnce(coveredCoin()).mockResolvedValueOnce([])
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'annotation')
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录'))
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(document.body.querySelector('.error-message').textContent).toContain('尚无白金币')
    expect(document.body.querySelector('#reward-dialog-lock-status')).toBeNull()
  })

  it('核对基线期间切换账号，晚到响应不会生成新账号预览或写请求', async () => {
    const pending = deferred()
    inventoryApi.getCurrent.mockReturnValueOnce(pending.promise)
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'annotation')
    await clickElement(bodyButton('预览本次流水'))
    await wrapper.setProps({ accountId: 'acc-2' })
    pending.resolve(coveredCoin())
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).toBeNull()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it.each(['roundtrip', 'unmount'])('首次提交核对基线期间 %s，旧确认不会再发入账请求', async change => {
    const pending = deferred()
    inventoryApi.getCurrent.mockResolvedValueOnce(coveredCoin()).mockReturnValueOnce(pending.promise)
    const wrapper = mountWorkspace()
    await openQuickCoin(wrapper, 'annotation')
    await clickElement(bodyButton('预览本次流水'))
    await clickElement(bodyButton('确认补录'))
    if (change === 'unmount') wrapper.unmount()
    else { await wrapper.setProps({ accountId: 'acc-2' }); await wrapper.setProps({ accountId: 'acc-1' }) }
    pending.resolve(coveredCoin())
    await flushPromises()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(wrapper.emitted('imported')).toBeUndefined()
  })

  it('拖入三段快照只预览，默认选失败心纸，跨游戏零值原样补传', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([...catalog, { entity_type: 'agent', id: 'char_100_zhouzhong', name: '周忠', games: ['代号鸢'] }])
    inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: ['已忽略如鸢不支持的零值密探：周忠'] })
    const wrapper = mountWorkspace({ game: '如鸢' })
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    await dropReport()

    const rows = Array.from(document.body.querySelectorAll('.preview-record'))
    expect(rows).toHaveLength(3)
    expect(rows.map(row => row.querySelector('input[type="checkbox"]').checked)).toEqual([false, false, true])
    expect(rows.every(row => row.textContent.includes('库存快照 · 列出条目'))).toBe(true)
    expect(rows[2].textContent).toContain('周忠= 0')
    expect(document.body.querySelector('.confirm-bar').textContent).toContain('库存总量')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()

    await clickElement(bodyButton('确认补传 1 条'))
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const payload = inventoryApi.importInventory.mock.calls[0][0]
    expect(payload.records).toEqual([{
      record_id: 'myshare:bag-agents', account_id: 'acc-1', record_type: 'stock_snapshot', entity_type: 'agent', snapshot_scope: 'listed',
      acquisition_channel: '背包-心纸', effective_at: '2026-09-30T12:34:04.680+08:00',
      entries: [{ id: 'agent_test', name: '测试密探', count: 4 }, { id: 'char_100_zhouzhong', name: '周忠', count: 0 }],
    }])
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
    expect(window.document.body.querySelector('.result').textContent).toContain('报告已补传')
    expect(window.document.body.querySelector('.result').textContent).toContain('已忽略如鸢不支持的零值密探：周忠')
  })

  it('报告全选跳过错误和重复项，可清空恢复且锁定后不能改选', async () => {
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    const report = snapshotReport.replace('测试密探 × 4\n周忠 × 0', '测试密探 × 4')
    await dropReport(`${report}\n${report}\n========== MaaYuan 库存记录 ==========\n无效记录`)
    const count = () => document.querySelector('.preview-count').textContent
    const checked = () => document.querySelectorAll('.record-checkbox input:checked').length
    expect(count()).toBe('已选 1 / 可选 3 条')
    await clickElement(bodyButton('全选'))
    expect(count()).toBe('已选 3 / 可选 3 条')
    expect(checked()).toBe(3)
    expect(document.querySelectorAll('.record-checkbox input:disabled:checked')).toHaveLength(0)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('清空选择'))
    expect(checked()).toBe(0)
    await clickElement(bodyButton('全选'))
    expect(checked()).toBe(3)
    await clickElement(bodyButton('仅选失败'))
    expect(checked()).toBe(1)
    await wrapper.setProps({ resourceBusy: true })
    expect(Array.from(document.querySelectorAll('.preview-tools button')).every(node => node.disabled)).toBe(true)
    await wrapper.setProps({ resourceBusy: false })
    await clickElement(bodyButton('全选'))
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValueOnce(pending.promise)
    await clickElement(bodyButton('确认补传 3 条'))
    expect(Array.from(document.querySelectorAll('.preview-tools button')).every(node => node.disabled)).toBe(true)
    expect(inventoryApi.importInventory.mock.calls[0][0].records).toHaveLength(3)
    pending.resolve({ accepted: 3, duplicates: 0, history_only: 0, superseded: 0, warnings: [] })
    await flushPromises()
    expect(Array.from(document.querySelectorAll('.preview-tools button')).every(node => node.disabled)).toBe(true)
  })

  it('报告全选超过上限时说明原因并禁止提交', async () => {
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    const records = Array.from({ length: 1001 }, (_, index) => ({ record_id: `myshare:limit-${index}`, record_type: 'stock_snapshot', snapshot_scope: 'full', entity_type: 'item', effective_at: '2026-09-30T12:00:00+08:00', entries: [] }))
    await dropReport(JSON.stringify({ format: 'myshare-inventory-exchange', version: 2, records }))
    await clickElement(bodyButton('全选'))
    expect(document.querySelector('.preview-count').textContent).toBe('已选 1001 / 可选 1001 条')
    expect(document.querySelector('.preview-section [role="alert"]').textContent).toContain('单次最多补传 1000 条')
    expect(document.querySelector('.submit-button').disabled).toBe(true)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(document.querySelector('.record-checkbox input'))
    expect(document.querySelector('.preview-section [role="alert"]')).toBeNull()
    expect(document.querySelector('.submit-button').disabled).toBe(false)
  })

  it('JSON 完整空快照可明确选择，确认前说明未列出条目归零', async () => {
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    await dropReport(JSON.stringify({ format: 'myshare-inventory-exchange', version: 2, records: [{ record_id: 'myshare:clear', record_type: 'stock_snapshot', snapshot_scope: 'full', entity_type: 'item', effective_at: '2026-09-30T12:00:00+08:00', entries: [] }] }))
    expect(document.body.querySelector('.preview-record').textContent).toContain('完整库存')
    expect(document.body.querySelector('.submit-button').disabled).toBe(true)
    await clickElement(document.body.querySelector('.record-checkbox input'))
    expect(document.body.querySelector('.confirm-bar').textContent).toContain('未列出的条目归零')
    expect(document.body.querySelector('.submit-button').disabled).toBe(false)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('报告可还原跨游戏零值，但手动奖励选择仍只显示当前游戏的密探', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([...catalog,
      { entity_type: 'agent', id: 'char_100_zhouzhong', name: '周忠', games: ['代号鸢'] },
      { entity_type: 'agent', id: 'current_agent', name: '当前游戏密探', games: ['如鸢'] },
    ])
    const wrapper = mountWorkspace({ game: '如鸢' })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('寿春'))
    expect(document.body.querySelector('[aria-label^="添加周忠"]')).toBeNull()
    expect(document.body.querySelector('[aria-label^="添加当前游戏密探"]')).not.toBeNull()
  })

  it('快照补传网络失败后保持原 ID、时间、零值和请求正文原样重试', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([...catalog, { entity_type: 'agent', id: 'char_100_zhouzhong', name: '周忠', games: ['代号鸢'] }])
    inventoryApi.importInventory.mockRejectedValueOnce(new TypeError('Failed to fetch')).mockResolvedValueOnce({ accepted: 0, duplicates: 1, history_only: 0, superseded: 0, warnings: [] })
    const wrapper = mountWorkspace({ game: '如鸢' })
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    await dropReport()
    await clickElement(bodyButton('确认补传'))
    const firstDocument = inventoryApi.importInventory.mock.calls[0][0]
    expect(document.body.querySelector('#reward-dialog-lock-status').textContent).toContain('原样重试')
    expect(document.body.querySelector('.record-checkbox input').disabled).toBe(true)
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.importInventory.mock.calls[1][0]).toBe(firstDocument)
    expect(document.body.querySelector('.result').textContent).toContain('记录已存在')
  })

  it('读取快照报告期间切换账号，晚到的文件内容不进入新账号预览', async () => {
    const pending = deferred()
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    await dropReport(snapshotReport, () => pending.promise)
    await wrapper.setProps({ accountId: 'acc-2', accountName: '另一个账号' })
    pending.resolve(snapshotReport)
    await flushPromises()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    expect(document.body.querySelector('.preview-section')).toBeNull()
    await dropReport()
    expect(document.body.querySelector('.row-error').textContent).toContain('记录属于账号 acc-1')
    expect(document.body.querySelector('.submit-button').disabled).toBe(true)
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  })

  it('账号切换后不接受旧目录响应，也不把旧账号补传结果归到新账号', async () => {
    const catalogPending = deferred()
    rewardCatalogApi.getRewardCatalog.mockReturnValueOnce(catalogPending.promise)
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await wrapper.setProps({ accountId: 'acc-2' })
    catalogPending.resolve(catalog)
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).toBeNull()

    await wrapper.setProps({ accountId: 'acc-1' })
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValueOnce(pending.promise)
    await dropReport(snapshotReport.replace('测试密探 × 4\n周忠 × 0', '测试密探 × 4'))
    await clickElement(bodyButton('确认补传'))
    await wrapper.setProps({ accountId: 'acc-2' })
    pending.resolve({ accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: [] })
    await flushPromises()
    expect(wrapper.emitted('imported')).toBeUndefined()
    expect(document.body.querySelector('.result')).toBeNull()
    expect(inventoryApi.importInventory.mock.calls[0][0].records[0].account_id).toBe('acc-1')
  })

  it.each(['派遣 · 洛阳', '其他奖励'])('%s白金币图标和数量按钮步进 10，普通道具步进 1，减至零后移除', async channel => {
    const wrapper = mountWorkspace()
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()

    await clickElement(bodyButton(channel))
    const tile = name => document.body.querySelector(`.reward-tile[aria-label^="添加${name}，"]`)
    const minus = name => document.body.querySelector(`.tile-minus[aria-label^="减少${name}，"]`)

    await clickElement(tile('鸡汁'))
    expect(tile('鸡汁').getAttribute('aria-label')).toContain('当前已选 1')
    await clickElement(tile('鸡汁'))
    expect(tile('鸡汁').getAttribute('aria-label')).toContain('当前已选 2')
    await clickElement(minus('鸡汁'))
    expect(tile('鸡汁').getAttribute('aria-label')).toContain('当前已选 1')
    minus('鸡汁').focus()
    await clickElement(minus('鸡汁'))
    expect(minus('鸡汁')).toBeNull()
    expect(tile('鸡汁').getAttribute('aria-label')).toContain('当前已选 0')
    expect(document.activeElement).toBe(tile('鸡汁'))

    await clickElement(tile('白金币'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 10')
    await clickElement(tile('白金币'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 20')
    await clickElement(minus('白金币'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 10')
    await clickElement(document.querySelector('.quantity-control [aria-label="增加白金币"]'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 20')
    await clickElement(document.querySelector('.quantity-control [aria-label="减少白金币"]'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 10')
    const quantity = document.querySelector('input[aria-label="白金币数量"]')
    quantity.value = '65'
    quantity.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 65')
    await clickElement(minus('白金币'))
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 55')
    quantity.value = '10'
    quantity.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    await clickElement(minus('白金币'))
    expect(minus('白金币')).toBeNull()
    expect(tile('白金币').getAttribute('aria-label')).toContain('当前已选 0')
  })

  it('如鸢账号只提供所属游戏的密探心纸，切换游戏后重新筛选', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([
      catalog[0],
      { entity_type: 'agent', id: 'char_shared', name: '共同密探', rarity: 5, games: ['如鸢', '代号鸢'] },
      { entity_type: 'agent', id: 'char_daihao', name: '代号鸢密探', rarity: 5, games: ['代号鸢'] },
    ])
    const wrapper = mountWorkspace({ game: '如鸢' })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('据点情报'))

    expect(document.body.querySelector('[aria-label^="添加共同密探"]')).not.toBeNull()
    expect(document.body.querySelector('[aria-label^="添加代号鸢密探"]')).toBeNull()

    await wrapper.setProps({ game: '代号鸢' })
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('据点情报'))
    expect(document.body.querySelector('[aria-label^="添加代号鸢密探"]')).not.toBeNull()
  })

  it('密探心纸可按属性、品质和姓名组合筛选，切换渠道后重置属性', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([
      { entity_type: 'agent', id: 'char_fire_gold', name: '火系金卡', rarity: 5, prof: ['火'] },
      { entity_type: 'agent', id: 'char_fire_purple', name: '火系紫卡', rarity: 4, prof: ['火'] },
      { entity_type: 'agent', id: 'char_water_gold', name: '水系金卡', rarity: 5, prof: ['水'] },
    ])
    const wrapper = mountWorkspace()
    await button(wrapper, '添加奖励流水').trigger('click')
    await flushPromises()
    await clickElement(bodyButton('据点情报'))

    const prof = document.body.querySelector('.prof-filter select')
    expect(prof?.value).toBe('')
    prof.value = '火'
    prof.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelectorAll('.reward-tile')).toHaveLength(2)

    await clickElement(Array.from(document.body.querySelectorAll('.rarity-options button')).find(node => node.textContent === '金'))
    expect(document.body.querySelectorAll('.reward-tile')).toHaveLength(1)
    expect(document.body.querySelector('[aria-label^="添加火系金卡"]')).not.toBeNull()

    const search = document.body.querySelector('input[aria-label="搜索密探姓名"]')
    search.value = '水系'
    search.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelectorAll('.reward-tile')).toHaveLength(0)
    search.value = '火系'
    search.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelectorAll('.reward-tile')).toHaveLength(1)

    await clickElement(document.body.querySelector('[aria-label^="添加火系金卡"]'))
    search.value = ''
    search.dispatchEvent(new Event('input', { bubbles: true }))
    prof.value = '水'
    prof.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelector('[aria-label^="添加水系金卡"]')).not.toBeNull()
    expect(document.body.querySelector('.basket-list')?.textContent).toContain('火系金卡')

    await clickElement(bodyButton('其他奖励'))
    expect(document.body.querySelector('.prof-filter select')?.value).toBe('')
  })

  it.each([
    ['添加奖励流水', '添加奖励流水'],
    ['导入本地报告', '导入本地报告'],
  ])('%s 从操作历史入口打开独立 dialog', async (entryText, title) => {
    const wrapper = mountWorkspace()
    await button(wrapper, entryText).trigger('click')
    await flushPromises()

    const dialog = document.body.querySelector('#reward-entry-panel')
    expect(dialog).not.toBeNull()
    expect(dialog.getAttribute('role')).toBe('dialog')
    expect(dialog.getAttribute('aria-modal')).toBe('true')
    expect(dialog.querySelector('#reward-entry-title')?.textContent).toContain(title)
    expect(wrapper.element.querySelector('#reward-entry-panel')).toBeNull()
    expect(document.body.style.overflow).toBe('hidden')
    expect(document.documentElement.style.overflow).toBe('hidden')
  })

  it('Esc 关闭普通状态工作台，恢复背景滚动并把焦点还给原触发按钮', async () => {
    const wrapper = mountWorkspace()
    const trigger = button(wrapper, '添加奖励流水')
    trigger.element.focus()

    await trigger.trigger('click')
    await flushPromises()
    const dialog = document.body.querySelector('#reward-entry-panel')
    expect(dialog).not.toBeNull()

    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    await flushPromises()

    expect(document.body.querySelector('#reward-entry-panel')).toBeNull()
    expect(document.body.style.overflow).toBe('')
    expect(document.documentElement.style.overflow).toBe('')
    expect(document.activeElement).toBe(trigger.element)
  })

  it('未修改时点击遮罩退出工作台', async () => {
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()

    const mask = document.body.querySelector('.reward-dialog-mask')
    for (const type of ['pointerdown', 'pointerup', 'click']) mask.dispatchEvent(new MouseEvent(type, { bubbles: true, detail: 1 }))
    await flushPromises()

    expect(document.body.querySelector('#reward-entry-panel')).toBeNull()
  })

  it('提交期间以及保留原样重试草稿时，Esc、遮罩和关闭按钮都不会意外关闭', async () => {
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValue(pending.promise)
    const wrapper = mountWorkspace()
    await openManualWithPreview(wrapper)

    await clickElement(bodyButton('确认补录'))

    let dialog = document.body.querySelector('#reward-entry-panel')
    expect(dialog).not.toBeNull()
    expect(wrapper.emitted('busy')?.at(-1)).toEqual([true])

    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).not.toBeNull()
    expect(document.activeElement?.id).toBe('reward-dialog-lock-status')

    const mask = document.body.querySelector('.reward-dialog-mask')
    for (const type of ['pointerdown', 'pointerup', 'click']) mask.dispatchEvent(new MouseEvent(type, { bubbles: true, detail: 1 }))
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).not.toBeNull()

    const close = document.body.querySelector('.close-button')
    close.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).not.toBeNull()

    pending.reject(new TypeError('Failed to fetch'))
    await flushPromises()
    expect(wrapper.emitted('busy')?.at(-1)).toEqual([true])
    expect(document.body.querySelector('#reward-entry-panel')).not.toBeNull()
    expect(document.body.querySelector('#reward-dialog-lock-status')?.textContent).toContain('原样重试')

    dialog = document.body.querySelector('#reward-entry-panel')
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
    await flushPromises()
    expect(document.body.querySelector('#reward-entry-panel')).not.toBeNull()
  })

  it('导入成功仍向父页面发出 imported，供库存、获得量与操作历史刷新', async () => {
    inventoryApi.importInventory.mockResolvedValue({
      accepted: 1,
      duplicates: 0,
      history_only: 0,
      superseded: 0,
      warnings: [],
    })
    const wrapper = mountWorkspace()
    await openManualWithPreview(wrapper)

    await clickElement(bodyButton('确认补录'))

    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
    expect(document.body.querySelector('.result')?.textContent).toContain('奖励已入簿')
  })

  it('Tab 在工作台内循环，不会把键盘焦点送回背景页面', async () => {
    const wrapper = mountWorkspace()
    await button(wrapper, '导入本地报告').trigger('click')
    await flushPromises()

    const dialog = document.body.querySelector('#reward-entry-panel')
    const focusables = Array.from(dialog.querySelectorAll('button, input, textarea, [tabindex]:not([tabindex="-1"])'))
      .filter(element => !element.disabled && element.getAttribute('aria-disabled') !== 'true')
    const first = focusables[0]
    const last = focusables[focusables.length - 1]

    last.focus()
    last.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }))
    expect(document.activeElement).toBe(first)

    first.focus()
    first.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true }))
    expect(document.activeElement).toBe(last)
  })
})

it('空录入没有草稿；收起和重新打开后仍能检查未保存奖励草稿，换账号清空', async () => {
  const wrapper = mountWorkspace()
  expect(wrapper.vm.hasDraft()).toBe(false)
  await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
  expect(wrapper.vm.hasDraft()).toBe(false)
  await clickElement(bodyButton('月卡奖励 60'))
  expect(wrapper.vm.hasDraft()).toBe(true)
  await clickElement(document.body.querySelector('.close-button'))
  expect(wrapper.vm.hasDraft()).toBe(true)
  await button(wrapper, '添加奖励流水').trigger('click'); await flushPromises()
  expect(wrapper.vm.hasDraft()).toBe(true)
  await wrapper.setProps({ accountId: 'acc-2' }); await flushPromises()
  expect(wrapper.vm.hasDraft()).toBe(false)
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
})

it('提交成功后焦点留在结果区，实际 Escape 事件仍可关闭并返回手工触发器', async () => {
  inventoryApi.importInventory.mockResolvedValue({ accepted: 1, duplicates: 0, history_only: 1, superseded: 0 })
  const wrapper = mountWorkspace()
  const trigger = button(wrapper, '添加奖励流水')
  await openManualWithPreview(wrapper)
  const submit = bodyButton('确认补录')
  submit.focus()
  await clickElement(submit)
  const result = document.body.querySelector('.result')
  expect(document.activeElement === result).toBe(true)
  document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
  await flushPromises()
  expect(document.querySelector('[role="dialog"]')).toBeNull()
  expect(document.activeElement).toBe(trigger.element)
})

describe('普通奖励混合录入', () => {
  const success = { accepted: 2, duplicates: 0, history_only: 0, superseded: 0, warnings: [] }
  const switchType = type => clickElement(Array.from(document.querySelectorAll('.type-options button')).find(node => node.textContent === type))
  async function fillQuantity(name, value) {
    const input = document.querySelector(`[aria-label="${name}数量"]`)
    input.value = String(value); input.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
  }
  async function fillSource(value) {
    if (!document.querySelector('.custom-channel-field input')) await selectCustomChannel()
    const input = document.querySelector('.custom-channel-field input')
    input.value = value; input.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
  }
  async function openMixed(compact = true) {
    const wrapper = mountWorkspace({ compact, game: '代号鸢' })
    await wrapper.vm.openManual(); await flushPromises()
    await clickElement(compact ? document.querySelector('.channel-choices input[value="手动补录"]') : bodyButton('其他奖励'))
    await clickElement(document.querySelector('[aria-label^="添加白金币"]'))
    await fillQuantity('白金币', 65)
    await switchType('密探心纸')
    await clickElement(document.querySelector('[aria-label^="添加测试密探"]'))
    await fillQuantity('测试密探', 7)
    return wrapper
  }

  it.each([true, false])('紧凑模式%s来回切换保留清单，一次请求按类型保存两条', async compact => {
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = await openMixed(compact)
    await fillSource('活动邮件')
    await switchType('密探心纸')
    await switchType('背包道具')
    expect(document.querySelector('.tile-count').textContent).toBe('65')
    await switchType('密探心纸')
    expect(document.querySelector('.tile-count').textContent).toBe('7')
    expect(document.querySelectorAll('.basket-list li')).toHaveLength(2)
    if (compact) expect(Array.from(document.querySelectorAll('.basket-list img')).map(img => img.getAttribute('src'))).toEqual([
      expect.stringContaining('/inventory-icons/items/baijinbi.webp'), expect.stringContaining('/xinzhi/agent_test.png'),
    ])
    await clickElement(document.querySelector(compact ? '.ledger-primary' : '.preview-button'))
    if (!compact) {
      expect(inventoryApi.importInventory).not.toHaveBeenCalled()
      expect(document.querySelectorAll('.preview-list li')).toHaveLength(2)
      await clickElement(bodyButton('确认补录 2 条'))
    }
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const { records } = inventoryApi.importInventory.mock.calls[0][0]
    expect(records).toHaveLength(2)
    expect(records.map(record => record.entity_type)).toEqual(['item', 'agent'])
    expect(new Set(records.map(record => record.record_id)).size).toBe(2)
    expect(new Set(records.map(record => record.effective_at)).size).toBe(1)
    for (const record of records) {
      expect(record.account_id).toBe('acc-1')
      expect(record.record_type).toBe('reward_delta')
      expect(record.acquisition_channel).toBe('活动邮件')
      expect(record).not.toHaveProperty('stamina_cost')
    }
    expect(records[0].entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 65 }])
    expect(records[1].entries).toEqual([{ id: 'agent_test', name: '测试密探', count: 7 }])
    if (compact) expect(document.querySelector('.saved-row button')).not.toBeNull()
    else expect(document.querySelector('.result').textContent).toContain('已保存 2 条流水')
    expect(wrapper.emitted('imported')).toEqual([['acc-1']])
    await clickElement(bodyButton(compact ? '再记一笔' : '再添加一条'))
    expect(document.querySelector('.basket-list')).toBeNull()
  })

  it('只选心纸只生成一条，清空混合清单后不能提交', async () => {
    inventoryApi.importInventory.mockResolvedValue({ ...success, accepted: 1 })
    await openMixed()
    await clickElement(document.querySelector('[aria-label="移除白金币"]'))
    await clickElement(document.querySelector('.ledger-primary'))
    const { records } = inventoryApi.importInventory.mock.calls[0][0]
    expect(records).toHaveLength(1)
    expect(records[0].entity_type).toBe('agent')
    expect(records[0].entries).toEqual([{ id: 'agent_test', name: '测试密探', count: 7 }])
    expect(document.querySelector('.saved-row button')).not.toBeNull()
    await clickElement(bodyButton('再记一笔'))
    await clickElement(document.querySelector('.channel-choices input[value="手动补录"]'))
    await clickElement(document.querySelector('[aria-label^="添加白金币"]'))
    await switchType('密探心纸')
    await clickElement(document.querySelector('[aria-label^="添加测试密探"]'))
    await clickElement(bodyButton('清空'))
    expect(document.querySelector('.basket-list')).toBeNull()
    expect(document.querySelector('.ledger-primary').disabled).toBe(true)
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
  })

  it('跨类型同ID的数量、图标失败和删除互不影响', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue([...catalog, { entity_type: 'agent', id: 'baijinbi', name: '同ID密探', rarity: 5 }])
    const wrapper = mountWorkspace({ compact: true })
    await wrapper.vm.openManual(); await flushPromises()
    await clickElement(document.querySelector('.channel-choices input[value="手动补录"]'))
    await clickElement(document.querySelector('[aria-label^="添加白金币"]'))
    await switchType('密探心纸')
    expect(document.querySelector('[aria-label^="添加同ID密探"]').getAttribute('aria-label')).toContain('当前已选 0')
    await clickElement(document.querySelector('[aria-label^="添加同ID密探"]'))
    await clickElement(document.querySelector('[aria-label="增加同ID密探"]'))
    await clickElement(document.querySelector('[aria-label="增加白金币"]'))
    expect(document.querySelector('[aria-label="白金币数量"]').value).toBe('20')
    expect(document.querySelector('[aria-label="同ID密探数量"]').value).toBe('2')
    document.querySelector('.basket-list img[src*="/items/"]').dispatchEvent(new Event('error'))
    await flushPromises()
    expect(document.querySelector('.basket-list img[src*="/items/"]')).toBeNull()
    expect(document.querySelector('.basket-list img[src*="/xinzhi/baijinbi.png"]')).not.toBeNull()
    await switchType('背包道具')
    await clickElement(document.querySelector('.tile-minus[aria-label^="减少白金币"]'))
    expect(document.querySelector('[aria-label="白金币数量"]').value).toBe('10')
    await clickElement(document.querySelector('[aria-label="移除白金币"]'))
    expect(document.querySelectorAll('.basket-list li')).toHaveLength(1)
    expect(document.querySelector('[aria-label="同ID密探数量"]').value).toBe('2')
    await clickElement(document.querySelector('[aria-label="减少同ID密探"]'))
    await clickElement(document.querySelector('[aria-label="减少同ID密探"]'))
    expect(document.querySelector('.basket-list')).toBeNull()
  })

  it.each(['0', '1.5', '2147483648'])('任一类型数量%s非法时整批不提交，修正后保留另一类数量', async invalid => {
    inventoryApi.importInventory.mockResolvedValue(success)
    await openMixed()
    await fillQuantity('测试密探', invalid)
    await clickElement(document.querySelector('.ledger-primary'))
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(document.querySelector('.error-message').textContent).toContain('测试密探')
    expect(document.querySelector('[aria-label="白金币数量"]').value).toBe('65')
    await fillQuantity('测试密探', 7)
    await clickElement(document.querySelector('.ledger-primary'))
    expect(inventoryApi.importInventory.mock.calls[0][0].records).toHaveLength(2)
  })

  it.each(['移除心纸', '修改来源', '清空体力'])('填写体力的派遣混合清单阻止写入且保留草稿，通过%s可继续', async recovery => {
    inventoryApi.importInventory.mockResolvedValue(success)
    await openMixed()
    await fillSource('活动派遣')
    const stamina = document.querySelector('[aria-label="消耗体力"]')
    stamina.value = '20'; stamina.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(document.querySelector('.ledger-primary'))
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    expect(document.querySelector('.error-message')).not.toBeNull()
    expect(stamina.value).toBe('20')
    expect(document.querySelector('[aria-label="白金币数量"]').value).toBe('65')
    expect(document.querySelector('[aria-label="测试密探数量"]').value).toBe('7')
    if (recovery === '移除心纸') await clickElement(document.querySelector('[aria-label="移除测试密探"]'))
    else if (recovery === '修改来源') await fillSource('活动邮件')
    else {
      stamina.value = ''
      stamina.dispatchEvent(new Event('input', { bubbles: true }))
      await flushPromises()
    }
    await clickElement(document.querySelector('.ledger-primary'))
    const { records } = inventoryApi.importInventory.mock.calls[0][0]
    expect(records).toHaveLength(recovery === '移除心纸' ? 1 : 2)
    if (recovery === '移除心纸') expect(records[0].stamina_cost).toBe(20)
    else for (const record of records) expect(record).not.toHaveProperty('stamina_cost')
  })

  it('洛阳和寿春一起领取时一次提交两条流水，分别记录体力', async () => {
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compact: true, game: '代号鸢' })
    await wrapper.vm.openManual(); await flushPromises()
    await clickElement(document.querySelector('.channel-choices input[value="洛阳+寿春"]'))
    await clickElement(document.querySelector('.luoyang-grid [aria-label^="添加白金币"]'))
    await clickElement(document.querySelector('.agent-grid [aria-label^="添加测试密探"]'))
    for (const [name, value] of [['洛阳', '20'], ['寿春', '40']]) {
      const input = document.querySelector(`input[aria-label="${name}体力"]`)
      input.value = value
      input.dispatchEvent(new Event('input', { bubbles: true }))
    }
    await clickElement(document.querySelector('.ledger-primary'))
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const { records } = inventoryApi.importInventory.mock.calls[0][0]
    expect(records).toMatchObject([
      { acquisition_channel: '派遣-洛阳', entity_type: 'item', stamina_cost: 20, dispatch_hours: 2, entries: [{ id: 'baijinbi', count: 10 }] },
      { acquisition_channel: '派遣-寿春', entity_type: 'agent', stamina_cost: 40, dispatch_hours: 4, entries: [{ id: 'agent_test', count: 1 }] },
    ])
    expect(records[0].effective_at).toBe(records[1].effective_at)
    expect(records[0].record_id).not.toBe(records[1].record_id)
  })

  it.each([['洛阳', '白金币'], ['寿春', '测试密探']])('切换固定%s渠道仅保留匹配类型和ID', async (channel, name) => {
    await openMixed()
    const choice = document.querySelector(`.channel-choices input[value="派遣-${channel}"]`)
    await clickElement(choice)
    expect(choice.checked).toBe(true)
    expect(document.querySelectorAll('.basket-list li')).toHaveLength(1)
    expect(document.querySelector('.basket-list').textContent).toContain(name)
    expect(document.querySelector('[aria-label="消耗体力"]').value).toBe('')
  })

  it('双击只发送一次，网络结果未知时两条流水原ID正文重试', async () => {
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValueOnce(pending.promise).mockResolvedValueOnce({ ...success, accepted: 0, duplicates: 2 })
    await openMixed()
    const save = document.querySelector('.ledger-primary')
    save.click(); save.click(); await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const original = JSON.parse(JSON.stringify(inventoryApi.importInventory.mock.calls[0][0]))
    expect(original.records).toHaveLength(2)
    pending.reject(new Error('Failed to fetch')); await flushPromises()
    expect(document.querySelector('[aria-label="白金币数量"]').matches(':disabled')).toBe(true)
    expect(document.querySelector('[aria-label="测试密探数量"]').matches(':disabled')).toBe(true)
    expect(Array.from(document.querySelectorAll('.type-options button')).every(node => node.matches(':disabled'))).toBe(true)
    await clickElement(bodyButton('原样重试补录'))
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(2)
    expect(inventoryApi.importInventory.mock.calls[1][0]).toEqual(original)
    expect(document.querySelector('.result').textContent).toContain('记录已存在，未重复补录')
  })

  it.each(['account', 'game', 'user'])('混合提交中切换%s，清空草稿且忽略旧结果', async change => {
    const previousUser = auth.userInfo
    const pending = deferred()
    inventoryApi.importInventory.mockReturnValueOnce(pending.promise)
    const wrapper = await openMixed()
    try {
      await clickElement(document.querySelector('.ledger-primary'))
      if (change === 'user') auth.userInfo = { id: 'another-mixed-user' }
      else await wrapper.setProps(change === 'account' ? { accountId: 'acc-2' } : { game: '如鸢' })
      await flushPromises()
      const editor = document.querySelector('#reward-entry-panel')
      if (change === 'user') expect(editor).toBeNull()
      else {
        expect(editor).not.toBeNull()
        expect(editor.querySelector('.basket-list')).toBeNull()
        expect(wrapper.vm.hasDraft()).toBe(false)
      }
      pending.resolve(success); await flushPromises()
      expect(document.querySelector('#reward-entry-panel')).toBe(editor)
      expect(document.querySelector('.saved-row, .result')).toBeNull()
      expect(wrapper.emitted('imported')).toBeUndefined()
      expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
      expect(inventoryApi.importInventory.mock.calls[0][0].records).toMatchObject([
        { account_id: 'acc-1', entries: [{ id: 'baijinbi', count: 65 }] },
        { account_id: 'acc-1', entries: [{ id: 'agent_test', count: 7 }] },
      ])
      if (change === 'user') { await wrapper.vm.openManual(); await flushPromises() }
      expect(document.querySelector('.basket-list')).toBeNull()
      expect(document.querySelector('.ledger-primary').disabled).toBe(true)
    } finally { auth.userInfo = previousUser }
  })
})

describe('库存页紧凑录入', () => {
  let previousUser, preferences
  beforeEach(() => {
    previousUser = auth.userInfo; auth.userInfo = { id: 'compact-user' }; preferences = new Map()
    zhuyuPreference.getDailyZhuyuPreference.mockImplementation(async (account, user) => ({ account_id: account, game: '代号鸢', preference: preferences.get(`${user}:${account}`) ?? null }))
    zhuyuPreference.saveDailyZhuyuPreference.mockImplementation(async (account, user, game, expected, value) => {
      const key = `${user}:${account}`
      if ((preferences.get(key) ?? null) !== expected) throw Object.assign(new Error('conflict'), { status: 409 })
      preferences.set(key, value); return { account_id: account, game, preference: value }
    })
  })
  afterEach(() => { auth.userInfo = previousUser })
  const success = { accepted: 1, duplicates: 0, history_only: 0, superseded: 0, warnings: [] }
  it('鸡炙已扣但公务奖励被拒绝时可关闭并核对撤销，重开保留奖励草稿且不再扣减', async () => {
    rewardCatalogApi.getRewardCatalog.mockResolvedValue(trainingCatalog)
    vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
    vi.spyOn(drawResources, 'getDrawResources').mockResolvedValue({
      account_id: 'acc-1', game: '代号鸢', inventory_revision: 7, balances: { jizhi: 5 },
    })
    const deduct = vi.spyOn(drawResources, 'recordDrawResources').mockImplementation(async body => ({
      account_id: body.account_id, record_id: `yuanhub:draw:${body.operation_id}`,
      record_type: 'resource_delta', entries: [{ id: 'jizhi', count: -2 }],
    }))
    inventoryApi.importInventory.mockRejectedValueOnce(Object.assign(new Error('拒绝'), { status: 422 })).mockResolvedValueOnce(success)
    const wrapper = mountWorkspace({ compact: true, game: '代号鸢' })
    await wrapper.vm.openManual(); await flushPromises()
    await clickElement(document.querySelector('.channel-choices input[value="待办公务"]'))
    await clickElement(bodyButton('决策事件'))
    await setTrainingField('runs', 2)
    const cost = document.querySelector('.official-cost-field input')
    cost.value = '2'; cost.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(document.querySelector('.ledger-primary'))
    expect(deduct).toHaveBeenCalledWith(expect.objectContaining({ account_id: 'acc-1', ticket_id: 'jizhi', quantity: 2 }), 'compact-user')
    expect(inventoryApi.importInventory).toHaveBeenCalledWith(expect.anything(), { expectedUserId: 'compact-user' })
    const message = document.querySelector('.error-message').textContent
    expect(message).toContain('已扣减 2 个鸡炙')
    expect(message).toContain('库存「历史」')
    expect(message).toContain('删除本次「鸡炙使用 · 待办公务」')
    expect(document.querySelector('.ledger-primary').disabled).toBe(true)
    await clickElement(document.querySelector('[aria-label="关闭奖励工作台"]'))
    expect(document.querySelector('#reward-entry-panel')).toBeNull()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    await wrapper.vm.openManual(); await flushPromises()
    expect(document.querySelector('.official-cost-field input').value).toBe('')
    expect(document.getElementById('training-runs').value).toBe('2')
    await setTrainingField('runs', 3)
    await clickElement(document.querySelector('.ledger-primary'))
    expect(deduct).toHaveBeenCalledTimes(1)
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(2)
    expect(inventoryApi.importInventory.mock.lastCall[0].records[0].entries[0]).toMatchObject({ id: 'bingshucanjuan', count: 60 })
  })
  it('首次获得不预选来源，切换补录时间后可恢复现在并直接保存奖励', async () => {
    localStorage.removeItem('yuanhub:inventory:reward-entry:compact-user:acc-1')
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compact: true })
    await wrapper.vm.openManual(); await flushPromises()
    const channels = document.querySelectorAll('.channel-choices input[type="radio"]')
    expect(Array.from(channels, input => input.value)).toEqual(REWARD_CHANNELS.flatMap(({ id }) => id === '派遣-寿春' ? [id, '洛阳+寿春'] : [id]))
    expect(document.querySelector('.channel-choices input:checked')).toBeNull()
    expect(document.body.querySelector('.whitecoin-shortcuts')).toBeNull()
    const now = bodyButton('现在')
    const backfill = bodyButton('选时间')
    const editor = document.getElementById(backfill.getAttribute('aria-controls'))
    expect(now.getAttribute('aria-pressed')).toBe('true')
    expect(backfill.getAttribute('aria-expanded')).toBe('false')
    expect(editor.querySelector('input')).toBeNull()
    await clickElement(backfill)
    expect(backfill.getAttribute('aria-pressed')).toBe('true')
    expect(backfill.getAttribute('aria-expanded')).toBe('true')
    expect(wrapper.vm.hasDraft()).toBe(false)
    const date = editor.querySelector('input[aria-label="发生日期"]')
    date.value = '2020-01-02'
    date.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(wrapper.vm.hasDraft()).toBe(true)
    await clickElement(now)
    expect(now.getAttribute('aria-pressed')).toBe('true')
    expect(backfill.getAttribute('aria-expanded')).toBe('false')
    expect(editor.querySelector('input')).toBeNull()
    expect(wrapper.vm.hasDraft()).toBe(false)
    await clickElement(document.querySelector('.channel-choices input[value="手动补录"]'))
    await clickElement(document.querySelector('[aria-label^="添加白金币"]'))
    expect(document.querySelector('.basket-list img').getAttribute('src')).toContain('/inventory-icons/items/baijinbi.webp')
    const quantity = document.querySelector('[aria-label="白金币数量"]')
    quantity.value = '65'; quantity.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(document.querySelector('.ledger-primary'))
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    const record = inventoryApi.importInventory.mock.lastCall[0].records[0]
    expect(record.acquisition_channel).toBe('手动记录')
    expect(record.entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 65 }])
    expect(document.querySelector('.saved-row button')).not.toBeNull()
  })
  it('紧凑心纸清单保留数量、搜索与来源草稿，使用和兑换不展示获得说明', async () => {
    const wrapper = mountWorkspace({ compact: true })
    await wrapper.vm.openManual(); await flushPromises()
    expect(bodyButton('获得').getAttribute('aria-pressed')).toBe('true')
    expect(document.querySelector('.ledger-primary').matches(':disabled')).toBe(true)
    await clickElement(document.querySelector('.channel-choices input[value="手动补录"]'))
    await clickElement(Array.from(document.querySelectorAll('.type-options button')).find(node => node.textContent === '密探心纸'))
    await clickElement(document.querySelector('[aria-label^="添加测试密探"]'))
    expect(document.querySelector('.basket-list img').getAttribute('src')).toContain('/xinzhi/agent_test.png')
    const quantity = document.querySelector('[aria-label="测试密探数量"]')
    quantity.value = '7'; quantity.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(document.querySelector('.tile-count').textContent).toBe('7')
    const search = document.querySelector('[aria-label="搜索密探姓名"]')
    search.value = '无匹配'; search.dispatchEvent(new Event('input', { bubbles: true }))
    await selectCustomChannel()
    const source = document.querySelector('.custom-channel-field input')
    source.value = '活动补记'; source.dispatchEvent(new Event('input', { bubbles: true }))
    await flushPromises()
    expect(document.querySelectorAll('.reward-tile')).toHaveLength(0)
    expect(document.querySelector('.basket-list').textContent).toContain('测试密探')
    for (const operation of ['使用', '兑换']) {
      await clickElement(bodyButton(operation))
      expect(document.querySelector('.panel-footnote')).toBeNull()
    }
    await clickElement(bodyButton('获得'))
    expect(quantity.value).toBe('7')
    expect(search.value).toBe('无匹配')
    expect(source.value).toBe('活动补记')
    expect(document.querySelector('.channel-choices input:checked').value).toBe('手动补录')
    expect(document.querySelector('.ledger-metadata dd').textContent).toBe('活动补记')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await clickElement(bodyButton('清空'))
    expect(document.querySelector('.basket-list')).toBeNull()
    expect(document.querySelector('.ledger-primary').matches(':disabled')).toBe(true)
  })
  it('今日奖励直接提交并复用原游戏日键，已记录项目禁止重复选择', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
    expect(document.querySelector('[role="dialog"]')).toBeNull()
    expect(document.body.style.overflow).toBe('')
    await wrapper.findAll('.daily-quick-option input')[1].setValue(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    const record = inventoryApi.importInventory.mock.lastCall[0].records[0]
    expect(record.record_id).toMatch(/^yuanhub:daily-whitecoin:agent-daily:\d{4}-\d{2}-\d{2}$/)
    expect(record.entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 50 }])
    expect(wrapper.findAll('.daily-quick-option')[1].text()).toContain('已记录')
    expect(wrapper.get('.daily-quick button[type="submit"]').element.disabled).toBe(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    inventoryApi.listRecords.mockResolvedValue({ items: [record], next_cursor: null })
    await button(wrapper, '继续选择').trigger('click')
    await vi.waitFor(() => expect(wrapper.get('.daily-quick fieldset').element.disabled).toBe(false))
    expect(wrapper.findAll('.daily-quick-option input')[1].element.disabled).toBe(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    await button(wrapper, '补记历史').trigger('click'); await flushPromises()
    await clickElement(document.querySelector('[aria-label=关闭补记历史奖励]')); await flushPromises()
    expect(wrapper.vm.hasDraft()).toBe(false)
    expect(wrapper.findAll('.daily-quick-option:not(.recorded) input:checked')).toHaveLength(0)
  })
  it('今日茱萸可记录已领取白金币且沿用每日来源键', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    const select = document.querySelector('.quick-reward-editor select')
    select.value = 'baijinbi'; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    await clickElement(bodyButton('保存设置')); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    const record = inventoryApi.importInventory.mock.lastCall[0].records[0]
    expect(record.record_id).toMatch(/^yuanhub:daily-reward:daily-zhuyu:/)
    expect(record.entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 50 }])
  })
  it('茱萸记账方式跨页面保留，按用户和子账号隔离且不自动勾选', async () => {
    const previousUser = auth.userInfo
    auth.userInfo = { id: 'zhuyu-preference-test' }
    const key = 'yuanhub:inventory:daily-zhuyu:zhuyu-preference-test:%E4%BB%A3%E5%8F%B7%E9%B8%A2:acc-1'
    localStorage.removeItem(key)
    try {
      inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
      let wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
      await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
      const select = document.querySelector('.quick-reward-editor select')
      select.value = 'baijinbi'; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
      await clickElement(bodyButton('保存设置')); await flushPromises()
      expect(preferences.get('zhuyu-preference-test:acc-1')).toBe('baijinbi')
      wrapper.unmount()
      wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
      expect(wrapper.findAll('.daily-quick-option input')[0].element.checked).toBe(false)
      await wrapper.setProps({ accountId: 'acc-2' }); await flushPromises()
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
      await wrapper.setProps({ accountId: 'acc-1' }); await flushPromises()
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
      auth.userInfo = { id: 'another-user' }; await flushPromises()
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
      wrapper.unmount()
    } finally { auth.userInfo = previousUser; localStorage.removeItem(key) }
  })
  it('云端无设置时迁移本机偏好，已有云端设置优先', async () => {
    const key = 'yuanhub:inventory:daily-zhuyu:compact-user:%E4%BB%A3%E5%8F%B7%E9%B8%A2:acc-1'
    localStorage.setItem(key, 'baijinbi')
    try {
      let wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
      expect(preferences.get('compact-user:acc-1')).toBe('baijinbi')
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
      wrapper.unmount(); preferences.set('compact-user:acc-1', 'zhuyu')
      wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
      expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
      wrapper.unmount()
    } finally { localStorage.removeItem(key) }
  })
  it('云端设置读取失败时阻止选择茱萸，重试后恢复', async () => {
    zhuyuPreference.getDailyZhuyuPreference.mockRejectedValueOnce(new Error('offline'))
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    expect(wrapper.text()).toContain('云端茱萸记账设置读取失败')
    expect(wrapper.findAll('.daily-quick-option input')[0].element.disabled).toBe(true)
    await wrapper.findAll('button').find(b => b.text() === '重试').trigger('click'); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option input')[0].element.disabled).toBe(false)
    wrapper.unmount()
  })
  it('账号切换忽略旧读取，保存冲突不覆盖云端', async () => {
    const late = deferred()
    zhuyuPreference.getDailyZhuyuPreference.mockReturnValueOnce(late.promise)
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.setProps({ accountId: 'acc-2' }); await flushPromises()
    late.resolve({ account_id: 'acc-1', game: '代号鸢', preference: 'baijinbi' }); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    const select = document.querySelector('.quick-reward-editor select')
    select.value = 'baijinbi'; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    preferences.set('compact-user:acc-2', 'zhuyu')
    await clickElement(bodyButton('保存设置')); await flushPromises()
    expect(document.body.textContent).toContain('设置已在其他页面变更')
    expect(preferences.get('compact-user:acc-2')).toBe('zhuyu')
    wrapper.unmount()
  })
  it('设置冲突后取消旧币种选择，再选择时记录新的币种', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    preferences.set('compact-user:acc-1', 'baijinbi')
    await clickElement(bodyButton('保存设置'))
    expect(document.body.textContent).toContain('设置已在其他页面变更')
    await clickElement(bodyButton('取消'))
    expect(wrapper.findAll('.daily-quick-option input')[0].element.checked).toBe(false)
    expect(wrapper.text()).toContain('请重新选择本次奖励')
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory.mock.lastCall[0].records[0].entries).toEqual([{ id: 'baijinbi', name: '白金币', count: 50 }])
  })
  it('设置冲突后读取失败时阻止提交旧币种，但允许取消选择', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    preferences.set('compact-user:acc-1', 'baijinbi')
    zhuyuPreference.getDailyZhuyuPreference.mockRejectedValueOnce(new Error('offline'))
    await clickElement(bodyButton('保存设置'))
    expect(document.querySelector('.quick-reward-editor [role="alert"]').textContent).toContain('读取失败')
    await clickElement(bodyButton('取消'))
    expect(wrapper.text()).toContain('云端茱萸记账设置读取失败')
    expect(wrapper.get('.daily-quick button[type="submit"]').element.disabled).toBe(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    const checkbox = wrapper.findAll('.daily-quick-option input')[0]
    expect(checkbox.element.disabled).toBe(false)
    await checkbox.setValue(false)
    expect(checkbox.element.checked).toBe(false)
  })
  it('历史补记提交期间迟到的偏好读取不会改变保留草稿的币种', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    const save = deferred(), reading = deferred()
    inventoryApi.importInventory.mockImplementationOnce(() => save.promise).mockResolvedValue(success)
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    preferences.set('compact-user:acc-1', 'baijinbi')
    zhuyuPreference.getDailyZhuyuPreference.mockRejectedValueOnce(new Error('offline'))
    await clickElement(bodyButton('保存设置'))
    await clickElement(bodyButton('取消'))
    await button(wrapper, '补记历史').trigger('click'); await flushPromises()
    zhuyuPreference.getDailyZhuyuPreference.mockReturnValueOnce(reading.promise)
    await clickElement(document.querySelector('.quick-history-form [role="alert"] button'))
    const history = document.querySelector('.quick-history-form')
    const checkbox = history.querySelectorAll('.history-rewards input')[1]
    checkbox.checked = true; checkbox.dispatchEvent(new Event('change', { bubbles: true }))
    const purpose = history.querySelector('select')
    purpose.value = 'income'; purpose.dispatchEvent(new Event('change', { bubbles: true }))
    await flushPromises()
    history.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(1)
    reading.resolve({ account_id: 'acc-1', game: '代号鸢', preference: 'baijinbi' }); await flushPromises()
    expect(history.textContent).toContain('请先完成当前奖励记录')
    save.resolve(success); await flushPromises()
    await clickElement(bodyButton('完成'))
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
    expect(wrapper.get('.daily-quick button[type="submit"]').element.disabled).toBe(true)
    const retry = wrapper.findAll('button').find(node => node.text() === '重试')
    await retry.trigger('click'); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option input')[0].element.checked).toBe(false)
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+50 白金币')
  })
  it.each(['', '0'])('历史补记数量为 %s 时仍可取消该项', async value => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await button(wrapper, '补记历史').trigger('click'); await flushPromises()
    const history = document.querySelector('.quick-history-form')
    const checkbox = history.querySelectorAll('.history-rewards input')[1]
    checkbox.checked = true; checkbox.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    const count = history.querySelector('input[type="number"]')
    count.value = value; count.dispatchEvent(new Event('input', { bubbles: true })); await flushPromises()
    expect(checkbox.disabled).toBe(false)
    checkbox.checked = false; checkbox.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    expect(history.querySelector('input[type="number"]')).toBeNull()
  })
  it('临时数量只用于当前一次记录，继续选择恢复默认值', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    inventoryApi.importInventory.mockRejectedValueOnce(Object.assign(new Error('保存失败'), { status: 422 })).mockResolvedValueOnce(success)
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    const input = document.querySelector('.quick-reward-editor input[type="number"]')
    input.value = '3'; input.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(bodyButton('保存设置'))
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+3 茱萸')
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+3 茱萸')
    expect(wrapper.text()).toContain('保存失败')
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory.mock.lastCall[0].records[0].entries[0].count).toBe(3)
    await button(wrapper, '继续选择').trigger('click'); await flushPromises()
    await vi.waitFor(() => expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸'))
  })
  it('输入历史日期时临时数量不跨游戏日沿用', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    const count = document.querySelector('.quick-reward-editor input[type="number"]')
    count.value = '3'; count.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(bodyButton('保存设置'))
    await button(wrapper, '补记历史').trigger('click'); await flushPromises()
    const date = document.querySelector('.quick-history-form input[aria-label="发生日期"]')
    date.value = '2026'; date.dispatchEvent(new Event('input', { bubbles: true })); await flushPromises()
    date.value = '2025-01-01'; date.dispatchEvent(new Event('input', { bubbles: true })); await flushPromises()
    expect(document.querySelector('.history-rewards').textContent).toContain('每日茱萸 +1')
  })
  it('提交其他奖励后直接勾选茱萸时不沿用上一笔临时数量', async () => {
    inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
    inventoryApi.importInventory.mockResolvedValue(success)
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.get('[aria-label="编辑每日茱萸"]').trigger('click'); await flushPromises()
    const count = document.querySelector('.quick-reward-editor input[type="number"]')
    count.value = '3'; count.dispatchEvent(new Event('input', { bubbles: true }))
    await clickElement(bodyButton('保存设置'))
    await wrapper.findAll('.daily-quick-option input')[1].setValue(true)
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option')[0].text()).toContain('+1 茱萸')
    await vi.waitFor(() => expect(wrapper.get('.daily-quick button[type="submit"]').element.disabled).toBe(false))
    await wrapper.get('.daily-quick').trigger('submit'); await flushPromises()
    expect(inventoryApi.importInventory).toHaveBeenCalledTimes(2)
    expect(inventoryApi.importInventory.mock.lastCall[0].records[0].entries[0]).toMatchObject({ id: 'zhuyu', count: 1 })
  })
  it('今日状态读取失败可重试且不写入，未知提交只重试同一份文档', async () => {
    inventoryApi.listRecords.mockRejectedValueOnce(new Error('离线')).mockResolvedValue({ items: [], next_cursor: null })
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    expect(wrapper.text()).toContain('已记录状态读取失败')
    expect(inventoryApi.importInventory).not.toHaveBeenCalled()
    await wrapper.findAll('button').find(b => b.text() === '重试').trigger('click'); await flushPromises()
    await wrapper.findAll('.daily-quick-option input')[0].setValue(true)
    inventoryApi.importInventory.mockRejectedValueOnce(new Error('超时')).mockResolvedValueOnce(success)
    await wrapper.get('form').trigger('submit'); await flushPromises()
    const original = JSON.parse(JSON.stringify(inventoryApi.importInventory.mock.lastCall[0]))
    expect(wrapper.get('fieldset').element.matches(':disabled')).toBe(true)
    await wrapper.findAll('button').find(b => b.text() === '原样重试').trigger('click'); await flushPromises()
    expect(inventoryApi.importInventory.mock.lastCall[0]).toEqual(original)
  })
  it('今日补记被较新数量包含时核对基准，账号切换忽略迟到状态', async () => {
    const late = deferred()
    inventoryApi.listRecords.mockReturnValueOnce(late.promise).mockResolvedValue({ items: [], next_cursor: null })
    const wrapper = mountWorkspace({ compactDaily: true }); await flushPromises()
    await wrapper.setProps({ accountId: 'acc-2' }); await flushPromises()
    late.resolve({ items: [{ record_id: 'old-account' }], next_cursor: null }); await flushPromises()
    expect(wrapper.findAll('.daily-quick-option input')[1].element.matches(':disabled')).toBe(false)
    await clickElement(button(wrapper, '补记历史').element)
    await clickElement(document.querySelectorAll('.history-rewards input')[1])
    const picker = wrapper.getComponent(RewardDateTimePicker)
    picker.vm.$emit('update:date', '2026-09-30'); picker.vm.$emit('update:clock', '10:00:00'); await flushPromises()
    inventoryApi.getCurrent.mockResolvedValue(coveredCoin())
    inventoryApi.importInventory.mockResolvedValue({ ...success, history_only: 1 })
    document.querySelector('.quick-history-form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flushPromises()
    expect(inventoryApi.getCurrent).toHaveBeenCalledWith({ accountId: 'acc-2', entityType: 'item' }, { fresh: true })
    expect(inventoryApi.importInventory.mock.lastCall[0].records[0].effective_at).toBe(new Date(2026, 8, 30, 10).toISOString())
    expect(document.body.textContent).toContain('未重复增加')
  })
})

it('紧凑日常等待真实月卡配置，失败后可在独立编辑面板保存档位', async () => {
  inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
  const preference = deferred()
  plannerApi.getTrainingWorkspace.mockReturnValueOnce(preference.promise)
  const wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
  const monthly = () => wrapper.findAll('.daily-quick-option input')[2]
  expect(monthly().element.disabled).toBe(true)
  preference.reject(new Error('离线')); await flushPromises()
  expect(wrapper.text()).toContain('云端月卡设置暂不可用')
  expect(monthly().element.disabled).toBe(true)
  await wrapper.get('[aria-label=编辑月卡奖励]').trigger('click'); await flushPromises()
  const select = document.querySelector('.quick-reward-editor select')
  select.value = 'yinghuo'; select.dispatchEvent(new Event('change', { bubbles: true }))
  plannerApi.putTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc-1', revision: 1 })
  document.querySelector('.quick-reward-editor').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flushPromises()
  expect(plannerApi.putTrainingWorkspace.mock.lastCall[1].stamina_sources.monthly_card.tier).toBe('yinghuo')
  expect(document.querySelector('.quick-reward-editor')).toBeNull()
  expect(monthly().element.disabled).toBe(false)
})

it('月卡编辑先读取最新计划并保留其他配置，版本冲突留在面板且不写库存', async () => {
  inventoryApi.listRecords.mockResolvedValue({ items: [], next_cursor: null })
  plannerApi.getTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc-1', revision: 6,
    stamina_sources: { monthly_card: { tier: 'yinghuo' } } })
  const wrapper = mountWorkspace({ compactDaily: true, game: '代号鸢' }); await flushPromises()
  expect(wrapper.find('.daily-quick-settings').exists()).toBe(false)
  expect(wrapper.find('select').exists()).toBe(false)
  await wrapper.get('[aria-label=编辑月卡奖励]').trigger('click'); await flushPromises()
  const select = document.querySelector('.quick-reward-editor select')
  select.value = 'yuehua'; select.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
  plannerApi.getTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc-1', revision: 7, training_levels: { fh: 4 },
    stamina_sources: { monthly_card: { tier: 'yinghuo', end_date: '2026-12-31' }, fixed_sources: [{ id: 'manual-gift', label: '固定补充', value: 25, enabled: true }] } })
  plannerApi.putTrainingWorkspace.mockRejectedValueOnce(Object.assign(new Error('冲突'), { status: 409 }))
  const submit = () => document.querySelector('.quick-reward-editor').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  submit(); await flushPromises()
  const body = plannerApi.putTrainingWorkspace.mock.lastCall[1]
  expect(body.expected_revision).toBe(7)
  expect(body.stamina_sources.monthly_card.tier).toBe('yuehua')
  expect(body.training_levels.fh).toBe(4)
  expect(body.stamina_sources.monthly_card.end_date).toBe('2026-12-31')
  expect(body.stamina_sources.fixed_sources).toEqual([{ id: 'manual-gift', label: '固定补充', value: 25, enabled: true }])
  expect(document.querySelector('.quick-reward-editor').textContent).toContain('设置已在其他页面变更')
  expect(inventoryApi.importInventory).not.toHaveBeenCalled()
  plannerApi.putTrainingWorkspace.mockResolvedValue({ schema_version: 1, account_id: 'acc-1', revision: 8 })
  submit(); await flushPromises()
  expect(document.querySelector('.quick-reward-editor')).toBeNull()
})

vi.mock('../src/api/mailboxReserve.js', () => ({ getMailboxDailyStatus: vi.fn(async () => ({ monthly_claimed: false, monthly_coins: null })) }))
beforeEach(() => { getMailboxDailyStatus.mockResolvedValue({ monthly_claimed: false, monthly_coins: null }) })

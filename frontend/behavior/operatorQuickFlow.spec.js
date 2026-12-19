import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import QuickPage from '../src/pages/operator/quick.vue'
import { dialog } from '../src/utils/dialog.js'
import { getOperatorCatalog, listOperatorAccounts, getOperatorCurrent, importOperator } from '../src/api/operator.js'
import { useRouter } from 'vue-router'
import { activeAccount } from '../src/store/activeAccount.js'
import { auth } from '../src/store/auth.js'
import { installViewport } from '../test-support/viewport.js'

const router = vi.hoisted(() => ({ push: vi.fn() }))
const route = vi.hoisted(() => ({ query: {} }))
const guards = vi.hoisted(() => ({ leave: null, update: null }))
vi.mock('vue-router', () => ({
  useRouter: () => router,
  useRoute: () => route,
  onBeforeRouteLeave: guard => { guards.leave = guard }, onBeforeRouteUpdate: guard => { guards.update = guard },
}))
vi.mock('../src/api/operator.js', () => ({
  getOperatorCatalog: vi.fn(), listOperatorAccounts: vi.fn(), getOperatorCurrent: vi.fn(), importOperator: vi.fn(),
}))
vi.mock('../src/api/images.js', () => ({ avatarUrl: value => value || '' }))
vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: true, userInfo: { id: 'synthetic-user' } }) }
})
vi.mock('../src/store/activeAccount.js', async () => {
  const { reactive } = await import('vue')
  return { activeAccount: reactive({ id: 'acc', games: { acc: '如鸢', other: '如鸢' },
    gameFor(id) { return this.games[id] || '如鸢' }, set(id) { this.id = id }, syncAccounts: vi.fn() }) }
})
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn(), choose: vi.fn() } }))

beforeEach(() => {
  vi.resetAllMocks()
  route.query = {}
  guards.leave = guards.update = null
  activeAccount.id = 'acc'
  activeAccount.games = { acc: '如鸢', other: '如鸢' }
  auth.isLoggedIn = true
  auth.userInfo = { id: 'synthetic-user' }
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'op', name: '测试密探', rarity: 3, games: ['如鸢'] }] })
  listOperatorAccounts.mockResolvedValue([{ id: 'acc', name: '测试账号', game: '如鸢' }, { id: 'other', name: '另一账号', game: '如鸢' }])
  getOperatorCurrent.mockResolvedValue([])
  importOperator.mockResolvedValue({ accepted: 1 })
  dialog.confirm.mockResolvedValue(true)
  dialog.choose.mockResolvedValue({ value: 'skip', checked: false })
})

const wrappers = new Set()
afterEach(() => {
  wrappers.forEach(wrapper => wrapper.unmount())
  wrappers.clear()
  vi.useRealTimers()
})
const render = (reveal = () => {}) => {
  const wrapper = mount(QuickPage, { global: {
  stubs: { IslandSidebar: true, SiteFooter: true, DataAccountContextBar: true, RouterLink: true },
  directives: { reveal },
} })
  wrappers.add(wrapper)
  return wrapper
}

const saveButton = wrapper => wrapper.get('.staging-desktop .staging-save-btn')
async function stageFirst(wrapper) {
  await wrapper.get('.op-tile-check').setValue(true)
  await wrapper.get('.stamp-btn').trigger('click')
  expect(wrapper.find('.staging-item').exists()).toBe(true)
}
async function stageRemoval() {
  // 只有移除已拥有的密探才走保存确认。
  getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 80, elite: 12, star_level: 7 } } }])
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.unowned-btn').trigger('click')
  expect(wrapper.find('.staging-tag.removed').exists()).toBe(true)
  return wrapper
}

it.each([390, 1440])('快捷录入勾选及批量输入跨布局保留，resize 不保存：%ipx', async width => {
  const viewport = installViewport(width)
  const wrapper = render(); document.body.append(wrapper.element)
  await flushPromises()
  const check = wrapper.get('.op-tile-check')
  await check.setValue(true)
  const input = wrapper.findAll('.growth-inputs input')[0]
  await input.setValue('37')
  input.element.focus()
  const reads = getOperatorCurrent.mock.calls.length
  for (const next of [640, 641, 900, 1080, 1081, 320, 1440]) {
    viewport.resize(next); await flushPromises()
    expect(wrapper.get('.op-tile-check').element).toBe(check.element)
    expect(check.element.checked).toBe(true)
    expect(input.element.value).toBe('37')
    expect(document.activeElement).toBe(input.element)
    expect(getOperatorCurrent).toHaveBeenCalledTimes(reads)
    expect(importOperator).not.toHaveBeenCalled()
  }
})

it('快捷录入逐字改等级不提前清空修为，结束编辑后按最终等级校正', async () => {
  const wrapper = render(); await flushPromises()
  await wrapper.findAll('.preset-chip').find(button => button.text() === '100/17').trigger('click')
  const [level, elite] = wrapper.findAll('.growth-inputs input')
  level.element.value = ''; await level.trigger('input')
  expect(elite.element.value).toBe('17')
  level.element.value = '9'; await level.trigger('input')
  expect(elite.element.value).toBe('17')
  level.element.value = '90'; await level.trigger('input')
  await level.trigger('change')
  expect(elite.element.value).toBe('15')
  expect(importOperator).not.toHaveBeenCalled()
})

it('所有星级步骤默认1级1修为，未勾选不产生导入', async () => {
  const wrapper = render()
  await flushPromises()
  for (let index = 0; index < 6; index++) {
    const inputs = wrapper.findAll('.growth-inputs input')
    expect(inputs.map(input => input.element.value)).toEqual(['1', '1'])
    await wrapper.findAll('.star-pill')[index].trigger('click')
    expect(wrapper.get('.stamp-btn').element.disabled).toBe(true)
    expect(saveButton(wrapper).element.disabled).toBe(true)
  }
  expect(importOperator).not.toHaveBeenCalled()
})

it('快捷录入页头展示账号与实际模式，模式切换保留工作区操作', async () => {
  route.query = { mode: 'supplement' }
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('.quick-workspace').exists()).toBe(true)
  const account = wrapper.getComponent({ name: 'DataAccountContextBar' })
  expect(account.props()).toMatchObject({ compact: true, accountId: 'acc', game: '如鸢' })
  await wrapper.get('.row-star-btn[title="1星"]').trigger('click')
  await wrapper.findAll('.path-tab')[1].trigger('click')
  expect(wrapper.find('.batch-workspace').exists()).toBe(true)
  expect(wrapper.get('.op-tile').classes()).toContain('staged')
  expect(importOperator).not.toHaveBeenCalled()
})

it('一星加入待保存后使用1级1修为，保留已有命盘星石', async () => {
  getOperatorCurrent.mockResolvedValue([{ entries: {
    op: { level: 0, elite: 0, starLevel: 0, discs: [{ otName: '测试命盘' }], starStones: [] },
  } }])
  const wrapper = render()
  await flushPromises()
  expect(importOperator).not.toHaveBeenCalled()
  await wrapper.get('.star-pill').trigger('click')
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator).toHaveBeenCalledTimes(1)
  expect(importOperator.mock.calls[0][0].records[0].entries).toEqual([
    expect.objectContaining({ id: 'op', level: 1, elite: 1, starLevel: 1, discs: [{ otName: '测试命盘' }], starStones: [] }),
  ])
})

it.each([[100, 17], [90, 15]])('练度预设 %i+%i 只填当前页草稿，保存时仅提交勾选密探', async (level, elite) => {
  getOperatorCatalog.mockResolvedValue({ operators: ['op', 'op2', 'op3'].map(id => ({
    id, name: id, rarity: 3, games: ['如鸢'],
  })) })
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.star-pill').trigger('click')
  const checks = wrapper.findAll('.op-tile-check')
  await checks[0].setValue(true)
  await checks[1].setValue(true)
  const selectedIds = wrapper.findAll('.op-tile.checked .op-tile-name').map(name => name.text())
  await wrapper.findAll('.preset-chip').find(button => button.text() === `${level}/${elite}`).trigger('click')
  await flushPromises()
  expect(wrapper.findAll('.growth-inputs input').map(input => input.element.value)).toEqual([String(level), String(elite)])
  expect(checks.map(input => input.element.checked)).toEqual([true, true, false])
  expect(importOperator).not.toHaveBeenCalled()
  await wrapper.get('.stamp-btn').trigger('click')
  expect(importOperator).not.toHaveBeenCalled()
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  const entries = importOperator.mock.calls[0][0].records[0].entries
  expect(entries).toHaveLength(2)
  expect(entries.map(entry => entry.id)).toEqual(selectedIds)
  expect(entries).toEqual(selectedIds.map(id => expect.objectContaining({ id, level, elite, starLevel: 1 })))
  expect(wrapper.findAll('.growth-inputs input').map(input => input.element.value)).toEqual([String(level), String(elite)])
  wrapper.unmount()
})

it('清空勾选不提交，保存后停在摘要直到用户返回', async () => {
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.op-tile-check').setValue(true)
  await wrapper.get('.shortcut-btn.ghost').trigger('click')
  expect(wrapper.get('.op-tile-check').element.checked).toBe(false)
  expect(importOperator).not.toHaveBeenCalled()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(wrapper.find('.staging-saved-box').exists()).toBe(true)
  expect(useRouter().push).not.toHaveBeenCalled()
  await wrapper.get('.staging-saved-actions button').trigger('click')
  expect(useRouter().push).toHaveBeenCalledWith('/operator')
  wrapper.unmount()
})

function deferred() {
  let resolve, reject
  const promise = new Promise((yes, no) => { resolve = yes; reject = no })
  return { promise, resolve, reject }
}

it('养成读取未完成或失败时不允许写入，成功重试后才可录入', async () => {
  const read = deferred()
  getOperatorCurrent.mockReturnValueOnce(read.promise)
  const wrapper = render()
  await flushPromises()
  expect(wrapper.text()).toContain('正在读取已有养成')
  expect(wrapper.find('.staging-save-btn').exists()).toBe(false)
  read.reject(new Error('合成读取失败'))
  await flushPromises()
  expect(wrapper.text()).toContain('合成读取失败')
  expect(wrapper.find('.op-tile-check').exists()).toBe(false)
  expect(importOperator).not.toHaveBeenCalled()
  await wrapper.findAll('button').find(button => button.text() === '重试读取养成').trigger('click')
  await flushPromises()
  expect(wrapper.find('.op-tile-check').exists()).toBe(true)
})

it('快速补录直接选择5星，默认保留已有练度、双命盘兼容字段与非空星石', async () => {
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'op', name: '测试密探', rarity: 4, games: ['如鸢'] }] })
  route.query = { mode: 'supplement' }
  const discs = [{ ot_name: '初始能量+2' }]
  const stones = [{ name: '太阳', type: 'main1', level: 60 }]
  getOperatorCurrent.mockResolvedValue([{ entries: {
    op: { level: 90, elite: 15, star_level: 7, discs, star_stones: stones },
  } }])
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.row-star-btn[title="5星"]').trigger('click')
  expect(dialog.confirm).not.toHaveBeenCalled()
  expect(wrapper.get('.staging-target').text()).toContain('测试账号')
  await wrapper.get('.rule-info-btn').trigger('click')
  expect(wrapper.get('.rule-popover').text()).toContain('命盘二')
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  const record = importOperator.mock.calls[0][0].records[0]
  expect(record).toEqual(expect.objectContaining({ account_id: 'acc', snapshot_scope: 'listed' }))
  expect(record.entries).toEqual([expect.objectContaining({ level: 90, elite: 15, starLevel: 25, discs, starStones: stones })])
  expect(wrapper.find('.staging-saved-box').exists()).toBe(true)
})

it('补录跨星阶保留草稿，取消移除确认不写入', async () => {
  route.query = { mode: 'supplement' }
  getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 80, elite: 12, star_level: 7 } } }])
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.row-star-btn[title="3星"]').trigger('click')
  await wrapper.get('.row-star-btn[title="4星"]').trigger('click')
  expect(wrapper.get('.row-num-field.lv input').element.value).toBe('80')
  await wrapper.get('.unowned-btn').trigger('click')
  dialog.confirm.mockResolvedValueOnce(false)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  expect(importOperator).not.toHaveBeenCalled()
  expect(wrapper.find('.staging-tag.removed').exists()).toBe(true)
})

it.each([390, 1440])('连续两次返回修改后表单不等待滚动显现，草稿保留且不提交：%ipx', async width => {
  installViewport(width)
  // 模拟滚动观察器尚未通知：显现指令挂载后先透明，不派发滚动事件。
  const hidden = []
  const wrapper = render({ mounted(element) { element.style.opacity = '0'; hidden.push(element) } })
  document.body.append(wrapper.element)
  await flushPromises()
  hidden.forEach(element => { element.style.opacity = '1' })
  await wrapper.get('.growth-inputs input').setValue('37')
  await stageFirst(wrapper)

  for (let attempt = 0; attempt < 2; attempt++) {
    dialog.confirm.mockResolvedValueOnce(false)
    expect(await guards.leave()).toBe(false)
    await flushPromises()
    for (const selector of ['.brush-panel', '.batch-grid', '.filter-bar', '.op-tile-check']) {
      for (let element = wrapper.get(selector).element; element; element = element.parentElement) {
        expect(getComputedStyle(element).opacity, selector).not.toBe('0')
      }
    }
    expect(wrapper.find('.staging-item').exists()).toBe(true)
    expect(wrapper.get('.growth-inputs input').element.value).toBe('37')
    expect(importOperator).not.toHaveBeenCalled()
  }
  expect(dialog.confirm).toHaveBeenCalledTimes(2)
})

it('选择统一练度后提交批量等级修为', async () => {
  route.query = { mode: 'batch' }
  getOperatorCurrent.mockResolvedValue([{ entries: { op: { level: 90, elite: 15, star_level: 7 } } }])
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.op-tile-check').setValue(true)
  await wrapper.get('.policy-seg button').trigger('click')
  await wrapper.get('.stamp-btn').trigger('click')
  expect(wrapper.get('.diff-before').text()).toContain('90')
  expect(wrapper.get('.diff-after').text()).not.toContain('90')
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator.mock.calls[0][0].records[0].entries[0]).toEqual(expect.objectContaining({ level: 1, elite: 1 }))
})

it('失败重试复用完整请求和record_id，草稿保留在待保存清单', async () => {
  importOperator.mockRejectedValueOnce(new Error('synthetic response lost'))
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  const original = importOperator.mock.calls[0][0]
  expect(wrapper.find('.staging-item').exists()).toBe(true)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator.mock.calls[1][0]).toEqual(original)
  expect(getOperatorCurrent).toHaveBeenCalledTimes(3)
})

it('失败后修改草稿必须重新读取养成并生成新请求', async () => {
  importOperator.mockRejectedValueOnce(new Error('synthetic failure'))
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  const original = importOperator.mock.calls[0][0]
  await wrapper.get('.growth-inputs input').setValue('80')
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  const changed = importOperator.mock.calls[1][0]
  expect(changed.records[0].record_id).not.toBe(original.records[0].record_id)
  expect(changed.records[0].entries[0].level).toBe(80)
  expect(getOperatorCurrent).toHaveBeenCalledTimes(4)
})

it('重复点击在刷新和写入期间只保存一次', async () => {
  const read = deferred(), write = deferred()
  importOperator.mockReturnValueOnce(write.promise)
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  getOperatorCurrent.mockReturnValueOnce(read.promise)
  const button = saveButton(wrapper)
  await button.trigger('click')
  await button.trigger('click')
  expect(getOperatorCurrent).toHaveBeenCalledTimes(2)
  read.resolve([])
  await flushPromises()
  await button.trigger('click')
  expect(importOperator).toHaveBeenCalledTimes(1)
  write.resolve({ accepted: 1 })
  await flushPromises()
  expect(wrapper.find('.staging-saved-box').exists()).toBe(true)
})

it.each([{ accepted: 0, superseded: 1 }, { accepted: 0 }])('未应用结果不冒充保存成功 %#', async result => {
  importOperator.mockResolvedValueOnce(result)
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(wrapper.find('.staging-error-box').exists()).toBe(true)
  expect(wrapper.find('.staging-saved-box').exists()).toBe(false)
  expect(wrapper.find('.staging-item').exists()).toBe(true)
})

it.each(['first', 'supplement'])('%s幂等重复返回可确认成功，warning保留展示', async mode => {
  route.query = { mode }
  importOperator.mockResolvedValueOnce({ accepted: 0, duplicates: 1, warnings: ['synthetic warning'] })
  const wrapper = render()
  await flushPromises()
  if (mode === 'supplement') await wrapper.get('.row-star-btn[title="1星"]').trigger('click')
  else await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(wrapper.get('.staging-saved-warn').text()).toContain('synthetic warning')
  expect(wrapper.find('.staging-error-box').exists()).toBe(false)
})

it('A→B→A隔离草稿并丢弃迟到读取', async () => {
  const readA = deferred()
  getOperatorCurrent.mockReturnValueOnce(readA.promise)
  const wrapper = render()
  await flushPromises()
  activeAccount.set('other')
  await flushPromises()
  await stageFirst(wrapper)
  readA.resolve([{ entries: { op: { level: 99, elite: 17, star_level: 25 } } }])
  await flushPromises()
  expect(wrapper.find('.staging-tag.added').exists()).toBe(true)
  activeAccount.set('acc')
  await flushPromises()
  expect(wrapper.find('.staging-item').exists()).toBe(false)
  activeAccount.set('other')
  await flushPromises()
  expect(wrapper.find('.staging-item').exists()).toBe(true)
})

it('A的保存确认迟到不能写入B，切回A保留未保存草稿', async () => {
  const confirmation = deferred()
  dialog.confirm.mockReturnValueOnce(confirmation.promise)
  const wrapper = await stageRemoval()
  await saveButton(wrapper).trigger('click')
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  activeAccount.set('other')
  await flushPromises()
  confirmation.resolve(true)
  await flushPromises()
  expect(importOperator).not.toHaveBeenCalled()
  expect(wrapper.find('.staging-item').exists()).toBe(false)
  activeAccount.set('acc')
  await flushPromises()
  expect(wrapper.find('.staging-item').exists()).toBe(true)
})

it('A的保存回调不能推进B或更新B的保存统计', async () => {
  const write = deferred()
  importOperator.mockReturnValueOnce(write.promise)
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  activeAccount.set('other')
  await flushPromises()
  write.resolve({ accepted: 1 })
  await flushPromises()
  expect(wrapper.find('.staging-item').exists()).toBe(false)
  expect(wrapper.find('.staging-saved-box').exists()).toBe(false)
  expect(wrapper.find('.session-badge').exists()).toBe(false)
  expect(importOperator.mock.calls[0][0].records[0].account_id).toBe('acc')
})

it.each(['logout', 'clear', 'user', 'game', 'unmount'])('上下文%s使待确认保存失效', async action => {
  const confirmation = deferred()
  dialog.confirm.mockReturnValueOnce(confirmation.promise)
  const wrapper = await stageRemoval()
  await saveButton(wrapper).trigger('click')
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  if (action === 'logout') auth.isLoggedIn = false
  if (action === 'clear') activeAccount.set('')
  if (action === 'user') auth.userInfo = { id: 'another-synthetic-user' }
  if (action === 'game') activeAccount.games.acc = '代号鸢'
  if (action === 'unmount') wrapper.unmount()
  confirmation.resolve(true)
  await flushPromises()
  expect(importOperator).not.toHaveBeenCalled()
})

it('读取账号失败显示重试，不误报尚未创建账号', async () => {
  listOperatorAccounts.mockRejectedValueOnce(new Error('合成账号读取失败'))
  const wrapper = render()
  await flushPromises()
  expect(wrapper.text()).toContain('合成账号读取失败')
  expect(wrapper.text()).not.toContain('尚未创建游戏账号')
  expect(wrapper.find('.staging-desktop').exists()).toBe(false)
})

it('保存前刷新已有装备，刷新失败保留草稿并阻止导入', async () => {
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  getOperatorCurrent.mockRejectedValueOnce(new Error('合成刷新失败'))
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator).not.toHaveBeenCalled()
  expect(wrapper.text()).toContain('合成刷新失败')
  expect(wrapper.find('.staging-item').exists()).toBe(true)
  const stones = [{ name: '太阳', type: 'main2', level: 80 }]
  getOperatorCurrent.mockResolvedValueOnce([{ entries: { op: { level: 80, elite: 12, star_level: 7, star_stones: stones } } }])
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator.mock.calls[0][0].records[0].entries[0].starStones).toEqual(stones)
})

it('SP补录使用独立星阶编码并提示本体联动，觉醒不提供SP', async () => {
  route.query = { mode: 'supplement' }
  getOperatorCatalog.mockResolvedValue({ operators: [
    { id: 'base', name: '本体', rarity: 3, games: ['如鸢'] },
    { id: 'opsp', name: 'SP角色', rarity: 3, games: ['如鸢'], sp_of: 'base' },
  ] })
  const wrapper = render()
  await flushPromises()
  const row = wrapper.get('#quick-row-opsp')
  await row.get('[title="5星"]').trigger('click')
  expect(wrapper.get('.staging-sp-note').text()).toContain('本体')
  expect(row.get('.row-star-btn.wide').element.disabled).toBe(true)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(importOperator.mock.calls[0][0].records[0].entries).toEqual([expect.objectContaining({ id: 'opsp', starLevel: 5 })])
})

it('409失败保持草稿与当前星阶，不标记已存', async () => {
  importOperator.mockRejectedValueOnce(Object.assign(new Error('synthetic record conflict'), { status: 409 }))
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  expect(wrapper.find('.staging-item').exists()).toBe(true)
  expect(wrapper.get('.star-pill.on').text()).toBe('4星')
  expect(wrapper.find('.staging-saved-box').exists()).toBe(false)
  expect(wrapper.find('.staging-error-box').exists()).toBe(true)
})

it('其他账号仍有草稿时离开也需确认，保存后不残留旧脏标记', async () => {
  const wrapper = render()
  await flushPromises()
  await stageFirst(wrapper)
  activeAccount.set('other')
  await flushPromises()
  dialog.confirm.mockResolvedValueOnce(false)
  expect(await guards.leave()).toBe(false)
  expect(dialog.confirm.mock.calls[0][0].message).toContain('尚未保存')
  activeAccount.set('acc')
  await flushPromises()
  await saveButton(wrapper).trigger('click')
  await flushPromises()
  dialog.confirm.mockClear()
  expect(await guards.leave()).toBe(true)
  expect(dialog.confirm).not.toHaveBeenCalled()
})

it.each(['蓝卡全选', '紫卡全选', '全选当前'].flatMap(button =>
  ['skip', 'overwrite', null].map(value => ({ button, value })),
))('$button 遇到多星阶冲突只询问一次，处理 $value 后保留正确选择', async ({ button, value }) => {
  route.query = { mode: 'batch' }
  getOperatorCatalog.mockResolvedValue({ operators: ['旧一', '旧二', '本阶', '剩余'].map(id => ({
    id, name: id, rarity: button === '紫卡全选' ? 4 : 3, games: ['如鸢'],
  })) })
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.star-pill').trigger('click')
  const check = name => wrapper.findAll('.op-tile').find(card => card.get('.op-tile-name').text() === name).get('.op-tile-check')
  const selected = () => wrapper.findAll('.op-tile.checked .op-tile-name').map(name => name.text()).sort()
  await check('旧一').setValue(true)
  await wrapper.findAll('.star-pill')[1].trigger('click')
  await check('旧二').setValue(true)
  await wrapper.findAll('.star-pill')[2].trigger('click')
  await check('本阶').setValue(true)
  dialog.choose.mockResolvedValueOnce({ value, checked: false })
  await wrapper.findAll('.shortcut-btn').find(item => item.text() === button).trigger('click')
  await flushPromises()
  expect(dialog.choose).toHaveBeenCalledTimes(1)
  expect(dialog.choose.mock.calls[0][0].message).toContain('2 位')
  expect(dialog.choose.mock.calls[0][0].choices.map(choice => choice.label)).toEqual(['跳过全部已选', '覆盖全部'])
  expect(dialog.confirm).not.toHaveBeenCalled()
  const expected = value === 'overwrite' ? ['旧一', '旧二', '本阶', '剩余']
    : value === 'skip' ? ['本阶', '剩余'] : ['本阶']
  expect(selected()).toEqual(expected.sort())
  await wrapper.findAll('.star-pill')[0].trigger('click')
  expect(selected()).toEqual(value === 'overwrite' ? [] : ['旧一'])
  await wrapper.findAll('.star-pill')[1].trigger('click')
  expect(selected()).toEqual(value === 'overwrite' ? [] : ['旧二'])
  expect(importOperator).not.toHaveBeenCalled()
})

it.each([false, true])('单个密探跨阶勾选仍单独确认：%s', async overwrite => {
  route.query = { mode: 'batch' }
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.star-pill').trigger('click')
  await wrapper.get('.op-tile-check').setValue(true)
  await wrapper.findAll('.star-pill')[2].trigger('click')
  dialog.confirm.mockResolvedValueOnce(overwrite)
  await wrapper.get('.op-tile-check').setValue(true)
  await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  expect(dialog.choose).not.toHaveBeenCalled()
  expect(wrapper.get('.op-tile-check').element.checked).toBe(overwrite)
  await wrapper.findAll('.star-pill')[0].trigger('click')
  expect(wrapper.get('.op-tile-check').element.checked).toBe(!overwrite)
  expect(importOperator).not.toHaveBeenCalled()
})

it.each(['skip', 'overwrite'])('批量选择的 %s 决定迟到不修改新账号或原账号草稿', async value => {
  route.query = { mode: 'batch' }
  getOperatorCatalog.mockResolvedValue({ operators: ['已选', '剩余'].map(id => ({
    id, name: id, rarity: 3, games: ['如鸢'],
  })) })
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.star-pill').trigger('click')
  const check = name => wrapper.findAll('.op-tile').find(card => card.get('.op-tile-name').text() === name).get('.op-tile-check')
  await check('已选').setValue(true)
  await wrapper.findAll('.star-pill')[2].trigger('click')
  const confirmation = deferred()
  dialog.choose.mockReturnValueOnce(confirmation.promise)
  await wrapper.findAll('.shortcut-btn').find(button => button.text() === '全选当前').trigger('click')
  expect(dialog.choose).toHaveBeenCalledTimes(1)
  activeAccount.set('other')
  await flushPromises()
  confirmation.resolve({ value, checked: false })
  await flushPromises()
  expect(wrapper.findAll('.op-tile.checked')).toHaveLength(0)
  activeAccount.set('acc')
  await flushPromises()
  expect(wrapper.findAll('.op-tile.checked')).toHaveLength(0)
  await wrapper.findAll('.star-pill')[0].trigger('click')
  expect(check('已选').element.checked).toBe(true)
  expect(check('剩余').element.checked).toBe(false)
  expect(importOperator).not.toHaveBeenCalled()
})

it('跨星阶选择确认迟到不修改新账号的勾选', async () => {
  route.query = { mode: 'batch' }
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.star-pill').trigger('click')
  await wrapper.get('.op-tile-check').setValue(true)
  await wrapper.findAll('.star-pill')[2].trigger('click')
  const confirmation = deferred()
  dialog.confirm.mockReturnValueOnce(confirmation.promise)
  await wrapper.get('.op-tile-check').setValue(true)
  activeAccount.set('other')
  await flushPromises()
  confirmation.resolve(true)
  await flushPromises()
  expect(wrapper.get('.op-tile-check').element.checked).toBe(false)
  activeAccount.set('acc')
  await flushPromises()
  expect(wrapper.get('.star-pill.on').text()).toContain('3星')
  expect(wrapper.get('.op-tile-check').element.checked).toBe(false)
  await wrapper.findAll('.star-pill')[0].trigger('click')
  expect(wrapper.get('.op-tile-check').element.checked).toBe(true)
})

it('账号切换入口复用快捷录入草稿确认，取消不切账号', async () => {
  const wrapper = render(); await flushPromises()
  await stageFirst(wrapper)
  dialog.confirm.mockResolvedValueOnce(false)
  const context = wrapper.findComponent({ name: 'DataAccountContextBar' })
  expect(await context.props('beforeSwitch')('acc-b')).toBe(false)
  expect(activeAccount.id).toBe('acc')
  expect(importOperator).not.toHaveBeenCalled()
})

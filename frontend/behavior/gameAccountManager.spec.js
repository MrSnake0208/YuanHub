import { beforeEach, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, ref } from 'vue'
import { matchedRouteKey } from 'vue-router'
import { flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import GameAccountManager from '../src/components/GameAccountManager.vue'
import AppDialog from '../src/components/AppDialog.vue'
import { activeAccount } from '../src/store/activeAccount.js'
import { auth } from '../src/store/auth.js'
import { checkAccountGame, createAccount, updateAccount, deleteAccount } from '../src/api/accounts.js'
import { revokeAccountShare } from '../src/api/accountShare.js'
import { dialog } from '../src/utils/dialog.js'

vi.mock('../src/api/accounts.js', () => ({ checkAccountGame: vi.fn(), createAccount: vi.fn(), updateAccount: vi.fn(), deleteAccount: vi.fn() }))
vi.mock('../src/api/accountShare.js', () => ({ revokeAccountShare: vi.fn() }))
vi.mock('../src/store/auth.js', async () => { const { reactive } = await import('vue'); return { auth: reactive({ userInfo: { id: 'owner-a' }, accessToken: 'synthetic-token' }) } })
const rows = [{ id: 'a', name: '大号', game: '代号鸢' }, { id: 'b', name: '小号', game: '如鸢' }]
const deferred = () => { let resolve; const promise = new Promise(done => { resolve = done }); return { promise, resolve } }
function render(accounts = rows, props = {}) {
  const config = ref({ ...props })
  const list = ref(accounts.map(item => ({ ...item })))
  const wrapper = mount(defineComponent({ setup() {
    const accountId = computed(() => activeAccount.id)
    return () => h(GameAccountManager, { ...config.value, accounts: list.value, accountId: accountId.value,
      'onUpdate:accounts': value => { list.value = value }, 'onUpdate:accountId': value => activeAccount.set(value) })
  } }), {
    attachTo: document.body,
    global: {
      stubs: { RouterLink: RouterLinkStub },
      provide: { [matchedRouteKey]: ref({ leaveGuards: new Set(), updateGuards: new Set() }) }
    }
  })
  return { wrapper, list, config, manager: wrapper.findComponent(GameAccountManager) }
}
const panel = () => document.querySelector('.account-panel')
async function more(wrapper, index = 0) { await wrapper.findAll('.more-trigger')[index].trigger('click'); await flushPromises() }
async function action(index) { panel().querySelectorAll('.more-actions button')[index].click(); await flushPromises() }
async function inputName(value) { const input = panel().querySelector('.name-field input'); input.value = value; input.dispatchEvent(new Event('input', { bubbles: true })); await nextTick() }
async function submit() { panel().querySelector('form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flushPromises() }
async function escape() { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await flushPromises() }
beforeEach(() => {
  vi.resetAllMocks()
  checkAccountGame.mockResolvedValue({ name: '大号', game: '代号鸢', requires_revocation: false, version: '"fresh"' })
  auth.userInfo = { id: 'owner-a' }; auth.accessToken = 'synthetic-token'
  activeAccount.set('a'); activeAccount.games = {}; activeAccount.syncAccounts(rows)
  // Use the composable's width/resize fallback so breakpoint changes are observable in jsdom.
  vi.stubGlobal('matchMedia', undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: vi.fn().mockResolvedValue() } })
})

it('浏览态只有身份与更多，不提供切换、编辑表单、删除或技术编号', async () => {
  const { wrapper, manager } = render()
  expect(wrapper.findAll('.account-row')).toHaveLength(2)
  expect(wrapper.get('.account-row').text()).toContain('代号鸢 · 当前账号')
  expect(wrapper.find('input, select, .danger, code').exists()).toBe(false)
  expect(wrapper.text()).not.toMatch(/设为当前|查看账号编号|删除/)
  await more(wrapper, 1)
  expect(activeAccount.id).toBe('a'); expect(manager.emitted('update:accountId')).toBeUndefined()
  expect(panel().textContent).toContain('编辑账号')
  document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })); await nextTick()
  expect(document.activeElement.textContent).toContain('查看账号编号')
  document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true })); await nextTick()
  expect(document.activeElement.textContent).toContain('删除账号')
  await escape()
  expect(document.activeElement).toBe(wrapper.findAll('.more-trigger')[1].element)
})

it('创建失败保留输入，重复提交受保护；成功更新列表与唯一当前账号', async () => {
  const { wrapper, list } = render()
  createAccount.mockRejectedValueOnce(new Error('synthetic create failure'))
  await wrapper.get('.primary-action').trigger('click'); await flushPromises()
  await inputName('创建测试账号')
  const radio = panel().querySelector('input[value="如鸢"]'); radio.checked = true; radio.dispatchEvent(new Event('change', { bubbles: true })); await nextTick()
  await submit()
  expect(panel().querySelector('.name-field input').value).toBe('创建测试账号')
  expect(radio.checked).toBe(true); expect(panel().querySelector('[role="alert"]').textContent).toContain('synthetic create failure')
  const pending = deferred(); createAccount.mockReturnValueOnce(pending.promise)
  await submit(); await submit()
  expect(createAccount).toHaveBeenCalledTimes(2)
  expect(createAccount).toHaveBeenLastCalledWith('创建测试账号', '如鸢')
  expect(panel().querySelector('button[type="submit"]').disabled).toBe(true)
  pending.resolve({ id: 'c', name: '创建测试账号', game: '如鸢' }); await flushPromises()
  expect(panel()).toBeNull(); expect(list.value.map(item => item.id)).toEqual(['a', 'b', 'c'])
  expect(activeAccount.id).toBe('c'); expect(activeAccount.gameFor('c')).toBe('如鸢')
  expect(wrapper.get('[role="status"]').text()).toContain('已创建')
  expect(document.activeElement).toBe(wrapper.get('.primary-action').element)
})

it('名称和游戏一次 PATCH 保存，锁定失败不产生部分改名，也不提前改游戏状态', async () => {
  const { wrapper, list } = render()
  await more(wrapper); await action(0); await inputName('新名字')
  const radio = panel().querySelector('input[value="如鸢"]'); radio.checked = true; radio.dispatchEvent(new Event('change', { bubbles: true })); await nextTick()
  checkAccountGame.mockRejectedValueOnce(new Error('已有招募档案，不能修改所属游戏；请使用另一个游戏账号'))
  await submit()
  expect(checkAccountGame).toHaveBeenCalledWith('a', { name: '新名字', game: '如鸢' })
  expect(updateAccount).not.toHaveBeenCalled()
  expect(revokeAccountShare).not.toHaveBeenCalled()
  expect(list.value[0]).toEqual(rows[0]); expect(activeAccount.gameFor('a')).toBe('代号鸢')
  expect(panel().querySelector('[role="alert"]').textContent).toContain('已有招募档案')
  expect(panel().querySelector('.name-field input').value).toBe('新名字')
  updateAccount.mockResolvedValueOnce({ id: 'a', name: '新名字', game: '如鸢' }); await submit()
  expect(updateAccount).toHaveBeenCalledWith('a', { name: '新名字', game: '如鸢' }, '"fresh"')
  expect(list.value[0].name).toBe('新名字'); expect(activeAccount.id).toBe('a'); expect(activeAccount.gameFor('a')).toBe('如鸢')
  expect(panel()).toBeNull(); expect(wrapper.get('[role="status"]').text()).toContain('已保存')
})

it('编号只在次级面板显示，可复制并反馈复制失败，Escape 恢复 More 焦点', async () => {
  const { wrapper } = render(); await more(wrapper); await action(1)
  expect(panel().querySelector('code').textContent).toBe('a')
  expect(panel().textContent).toContain('内部账号编号')
  panel().querySelector('.secondary-action').click(); await flushPromises()
  expect(navigator.clipboard.writeText).toHaveBeenCalledWith('a')
  expect(panel().querySelector('[role="status"]').textContent).toBe('已复制')
  navigator.clipboard.writeText.mockRejectedValueOnce(new Error('denied'))
  panel().querySelector('.secondary-action').click(); await flushPromises()
  expect(panel().querySelector('[role="alert"]').textContent).toContain('手动选择编号')
  await escape(); expect(document.activeElement).toBe(wrapper.get('.more-trigger').element)
})

it.each([['b', 'a'], ['a', 'b']])('删除 %s 保留或回退到 %s，复用危险确认', async (deleted, current) => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  deleteAccount.mockResolvedValue()
  const { wrapper, list } = render(); await more(wrapper, deleted === 'a' ? 0 : 1); await action(2)
  expect(confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger', confirmText: '确认删除', message: expect.stringContaining('且不可恢复') }))
  expect(deleteAccount).toHaveBeenCalledWith(deleted)
  expect(list.value.map(item => item.id)).toEqual([current]); expect(activeAccount.id).toBe(current)
  expect(activeAccount.games[deleted]).toBeUndefined()
  expect(wrapper.get('[role="status"]').text()).toContain('已删除')
  expect(document.activeElement).toBe(wrapper.get('.primary-action').element)
})

it('删除最后一个账号清空当前 Context', async () => {
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true); deleteAccount.mockResolvedValue()
  const { wrapper, list } = render([rows[0]]); await more(wrapper); await action(2)
  expect(list.value).toEqual([]); expect(activeAccount.id).toBe(''); expect(localStorage.getItem('yh_active_account')).toBeNull()
  expect(wrapper.text()).toContain('还没有游戏账号')
})

it('删除普通账号期间切换到该账号，返回后不能留下已删除 Context', async () => {
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  const pending = deferred(); deleteAccount.mockReturnValue(pending.promise)
  const { wrapper } = render(); await more(wrapper, 1); await action(2)
  activeAccount.set('b'); pending.resolve(); await flushPromises()
  expect(activeAccount.id).toBe('a')
})

it('删除期间切到另一有效账号，完成时保留新的选择', async () => {
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  const pending = deferred(); deleteAccount.mockReturnValue(pending.promise)
  const { wrapper } = render([...rows, { id: 'c', name: '第三个', game: '如鸢' }]); await more(wrapper); await action(2)
  activeAccount.set('c'); pending.resolve(); await flushPromises(); expect(activeAccount.id).toBe('c')
})

it('取消与删除失败保留账号；确认期间列表移除目标不发请求', async () => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(false)
  const { wrapper, list } = render(); await more(wrapper); await action(2)
  expect(deleteAccount).not.toHaveBeenCalled(); expect(list.value).toHaveLength(2)
  confirm.mockResolvedValueOnce(true); deleteAccount.mockRejectedValueOnce(new Error('delete failed')); await action(2)
  expect(panel().querySelector('[role="alert"]').textContent).toContain('delete failed'); expect(activeAccount.id).toBe('a')
  const pending = deferred(); confirm.mockReturnValueOnce(pending.promise); await action(2)
  list.value = [rows[1]]; pending.resolve(true); await flushPromises(); expect(deleteAccount).toHaveBeenCalledTimes(1)
})

it.each(['create', 'edit', 'delete'])('%s 的晚到响应不写入新用户的列表或 Context', async operation => {
  const { wrapper, list, manager } = render(), pending = deferred()
  if (operation === 'create') { createAccount.mockReturnValue(pending.promise); await wrapper.get('.primary-action').trigger('click'); await inputName('新账号'); await submit() }
  else { await more(wrapper); if (operation === 'edit') { updateAccount.mockReturnValue(pending.promise); await action(0); await inputName('新名字'); await submit() } else { vi.spyOn(dialog, 'confirm').mockResolvedValue(true); deleteAccount.mockReturnValue(pending.promise); await action(2) } }
  auth.userInfo = { id: 'owner-b' }; await nextTick(); activeAccount.set('new-owner-account')
  pending.resolve({ id: 'a', name: '旧响应', game: '如鸢' }); await flushPromises()
  expect(list.value).toEqual(rows); expect(activeAccount.id).toBe('new-owner-account'); expect(manager.emitted('changed')).toBeUndefined()
})

it.each(['identity', 'roundtrip', 'unmount'])('危险确认期间 %s 变化后不执行删除', async change => {
  const pending = deferred(); vi.spyOn(dialog, 'confirm').mockReturnValue(pending.promise)
  const { wrapper } = render(); await more(wrapper); await action(2)
  if (change === 'unmount') wrapper.unmount()
  else { auth.userInfo = { id: 'owner-b' }; if (change === 'roundtrip') auth.userInfo = { id: 'owner-a' } }
  pending.resolve(true); await flushPromises(); expect(deleteAccount).not.toHaveBeenCalled()
})

it('卸载后创建结果被忽略，滚动锁及 visual viewport 监听清理', async () => {
  const viewport = new EventTarget(); Object.assign(viewport, { height: 480, offsetTop: 12 })
  const remove = vi.spyOn(viewport, 'removeEventListener'); vi.stubGlobal('visualViewport', viewport)
  const pending = deferred(); createAccount.mockReturnValue(pending.promise)
  const { wrapper, manager } = render([])
  await wrapper.get('.primary-action').trigger('click'); await inputName('新账号'); await submit()
  expect(document.body.style.overflow).toBe('hidden')
  expect(document.querySelector('.account-panel-mask').style.height).toBe('480px')
  viewport.height = 280; viewport.offsetTop = 24; viewport.dispatchEvent(new Event('resize')); await nextTick()
  expect(document.querySelector('.account-panel-mask').style.height).toBe('280px')
  expect(document.querySelector('.account-panel-mask').style.top).toBe('24px')
  wrapper.unmount(); pending.resolve({ id: 'c', name: '新账号' }); await flushPromises()
  expect(manager.emitted('changed')).toBeUndefined(); expect(activeAccount.id).toBe('a')
  expect(document.body.style.overflow).toBe(''); expect(remove).toHaveBeenCalledWith('resize', expect.any(Function))
})

it('创建面板 Tab 环绕，危险确认初始焦点在取消，Escape 只关顶层并归还焦点', async () => {
  const dialogWrapper = mount(AppDialog, { attachTo: document.body })
  const { wrapper } = render()
  await wrapper.get('.primary-action').trigger('click'); await flushPromises()
  expect(document.activeElement).toBe(panel().querySelector('.name-field input'))
  const cancel = panel().querySelector('button[type="button"]'); cancel.focus()
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true })); await nextTick()
  expect(document.activeElement).toBe(panel().querySelector('.modal-foot .secondary-action'))
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true })); await nextTick()
  expect(document.activeElement).toBe(panel().querySelector('.panel-close'))
  await escape(); await more(wrapper); const deletion = panel().querySelector('.danger'); deletion.click(); await flushPromises()
  expect(document.activeElement).toBe(document.querySelector('.dlg-btn.ghost'))
  await escape(); expect(dialog._state.visible).toBe(false); expect(panel()).not.toBeNull()
  expect(panel().contains(document.activeElement)).toBe(true)
  await escape(); expect(document.activeElement).toBe(wrapper.get('.more-trigger').element)
  dialogWrapper.unmount()
})

it('同用户正常刷新 token 不丢弃成功的 CRUD 响应', async () => {
  const pending = deferred(); createAccount.mockReturnValue(pending.promise)
  const { wrapper, list } = render()
  await wrapper.get('.primary-action').trigger('click'); await inputName('新账号'); await submit()
  auth.accessToken = 'synthetic-refreshed-token'
  pending.resolve({ id: 'c', name: '新账号', game: '代号鸢' }); await flushPromises()
  expect(list.value.at(-1).id).toBe('c'); expect(activeAccount.id).toBe('c')
})


it('Dialog 内列表/更多/编辑/编号切换始终只有一个 CRUD Dialog', async () => {
  const { wrapper } = render(rows, { presentation: 'dialog' }); await flushPromises()
  const originalPanel = panel()
  expect(document.body.style.overflow).toBe('hidden')
  expect(panel().querySelectorAll('.account-row')).toHaveLength(2)
  panel().querySelector('.more-trigger').click(); await flushPromises()
  expect(panel()).toBe(originalPanel); await action(0)
  expect(panel()).toBe(originalPanel); expect(panel().querySelector('input').value).toBe('大号')
  panel().querySelector('[aria-label="返回账号列表"]').click(); await flushPromises()
  panel().querySelector('.more-trigger').click(); await flushPromises(); await action(1)
  expect(panel().querySelector('code').textContent).toBe('a')
  expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
  expect(panel()).toBe(originalPanel)
  await escape(); expect(panel()).toBeNull(); expect(wrapper.findComponent(GameAccountManager).emitted('close')).toHaveLength(1)
})

it('真实 dirty 才确认放弃；取消放弃保留字段，未改列表可直接关闭', async () => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(false).mockResolvedValueOnce(true)
  const { wrapper } = render(rows, { presentation: 'dialog', initialView: 'create' }); await flushPromises()
  await inputName('未保存'); await escape()
  expect(confirm).toHaveBeenCalledTimes(1); expect(panel().querySelector('input').value).toBe('未保存')
  panel().querySelector('[aria-label="返回账号列表"]').click(); await flushPromises()
  expect(panel().textContent).toContain('新建账号'); await escape()
  expect(confirm).toHaveBeenCalledTimes(2); expect(panel()).toBeNull()
})

it.each(['create', 'game', 'delete'])('%s 遵守 Workspace 草稿取消，不写 API 或 Context', async operation => {
  const beforeSwitch = vi.fn().mockResolvedValue(false)
  render(rows, { presentation: 'dialog', initialView: operation === 'create' ? 'create' : 'list', beforeSwitch }); await flushPromises()
  if (operation === 'create') { await inputName('新账号'); await submit() }
  else {
    panel().querySelector('.more-trigger').click(); await flushPromises()
    if (operation === 'delete') await action(2)
    else { await action(0); const radio = panel().querySelector('input[value="如鸢"]'); radio.checked = true; radio.dispatchEvent(new Event('change', { bubbles: true })); await submit() }
  }
  expect(beforeSwitch).toHaveBeenCalledTimes(1)
  expect(createAccount).not.toHaveBeenCalled(); expect(updateAccount).not.toHaveBeenCalled(); expect(deleteAccount).not.toHaveBeenCalled()
  expect(activeAccount.id).toBe('a'); expect(activeAccount.gameFor()).toBe('代号鸢')
})

it.each(['switch', 'roundtrip', 'locked'])('创建草稿确认中 %s 后不 POST', async change => {
  const gate = deferred()
  const { config } = render(rows, { presentation: 'dialog', initialView: 'create', beforeSwitch: () => gate.promise }); await flushPromises()
  await inputName('新账号'); await submit()
  if (change === 'locked') {
    config.value.contextDisabled = true; await nextTick()
  } else { activeAccount.set('b'); if (change === 'roundtrip') activeAccount.set('a') }
  gate.resolve(true); await flushPromises(); expect(createAccount).not.toHaveBeenCalled()
})

it('创建请求期间另选账号，列表接收结果但不抢占后来的 Context', async () => {
  const pending = deferred(); createAccount.mockReturnValue(pending.promise)
  const { list } = render(rows, { presentation: 'dialog', initialView: 'create' }); await flushPromises()
  await inputName('新账号'); await submit(); activeAccount.set('b')
  pending.resolve({ id: 'c', name: '新账号', game: '代号鸢' }); await flushPromises()
  expect(list.value.map(row => row.id)).toEqual(['a', 'b', 'c']); expect(activeAccount.id).toBe('b')
})

it('POST 返回前列表已读到新账号时，只保留一行创建结果', async () => {
  const pending = deferred(); createAccount.mockReturnValue(pending.promise)
  const { list } = render(rows, { presentation: 'dialog', initialView: 'create' }); await flushPromises()
  await inputName('新账号'); await submit()
  list.value = [...rows, { id: 'c', name: '新账号', game: '代号鸢' }]
  pending.resolve({ id: 'c', name: '新账号', game: '代号鸢' }); await flushPromises()
  expect(list.value.map(row => row.id)).toEqual(['a', 'b', 'c']); expect(activeAccount.id).toBe('c')
})

it('删除确认期间账号 A→B→A，不发 DELETE', async () => {
  const gate = deferred(); vi.spyOn(dialog, 'confirm').mockReturnValue(gate.promise)
  const { wrapper } = render(); await more(wrapper); await action(2)
  activeAccount.set('b'); activeAccount.set('a'); gate.resolve(true); await flushPromises()
  expect(deleteAccount).not.toHaveBeenCalled()
})

it('Dialog 结束创建/保存/删除回列表，空账号仍可创建', async () => {
  createAccount.mockResolvedValue({ id: 'c', name: '新账号', game: '如鸢' })
  updateAccount.mockResolvedValue({ id: 'c', name: '改名', game: '如鸢' }); deleteAccount.mockResolvedValue()
  vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  const { list } = render([], { presentation: 'dialog', initialView: 'create' }); await flushPromises()
  await inputName('新账号'); await submit()
  expect(list.value).toHaveLength(1); expect(panel().textContent).toContain('当前账号')
  panel().querySelector('.more-trigger').click(); await flushPromises(); await action(0); await inputName('改名'); await submit()
  expect(panel().querySelector('.account-name').textContent).toBe('改名')
  panel().querySelector('.more-trigger').click(); await flushPromises(); await action(2)
  expect(list.value).toEqual([]); expect(activeAccount.id).toBe(''); expect(panel().textContent).toContain('还没有游戏账号')
  expect(panel().querySelector('.primary-action').disabled).toBe(false)
})


it.each([390, 1440])('游戏账号草稿在%s起步跨断点保持名称、游戏和唯一弹层', async width => {
  const originalWidth = window.innerWidth
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  const { wrapper, manager } = render(rows, { presentation: 'dialog', initialView: 'create' }); await flushPromises()
  try {
    await inputName('跨布局未保存账号')
    const dialogPanel = panel()
    const input = panel().querySelector('.name-field input')
    const game = panel().querySelector('input[value="如鸢"]')
    game.checked = true; game.dispatchEvent(new Event('change', { bubbles: true })); await nextTick()
    input.focus()
    for (const nextWidth of [640, 767, 768, 1080, 1081, width]) {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: nextWidth })
      window.dispatchEvent(new Event('resize')); await flushPromises()
      expect(panel()).toBe(dialogPanel)
      expect(panel().querySelector('.name-field input')).toBe(input)
      expect(input.value).toBe('跨布局未保存账号')
      expect(game.checked).toBe(true)
      expect(document.activeElement).toBe(input)
      expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
    }
    expect(manager.emitted('update:accountId')).toBeUndefined()
    expect(createAccount).not.toHaveBeenCalled()
    expect(updateAccount).not.toHaveBeenCalled()
    expect(deleteAccount).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: originalWidth })
  }
})

async function chooseDifferentGame(wrapper) {
  await more(wrapper); await action(0)
  const radio = panel().querySelector('input[value="如鸢"]')
  radio.checked = true
  radio.dispatchEvent(new Event('change', { bubbles: true }))
  await nextTick()
}

const needsRevoke = { name: '大号', game: '代号鸢', requires_revocation: true, version: '"old"', revocation_version: '"revoke-a"' }

it('撤销必须单独确认，提交成功后再次保存才会重新预判和修改游戏', async () => {
  const { wrapper, list } = render()
  await chooseDifferentGame(wrapper)
  checkAccountGame.mockResolvedValueOnce(needsRevoke).mockResolvedValueOnce(needsRevoke)
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(false).mockResolvedValueOnce(true)
  await submit()
  expect(confirm).toHaveBeenCalledWith(expect.objectContaining({ message: expect.stringContaining('永久失效') }))
  expect(revokeAccountShare).not.toHaveBeenCalled()
  expect(updateAccount).not.toHaveBeenCalled()
  revokeAccountShare.mockResolvedValueOnce({ account_id: 'a', requires_revocation: false })
  await submit()
  expect(revokeAccountShare).toHaveBeenCalledWith('a', '"revoke-a"')
  expect(updateAccount).not.toHaveBeenCalled()
  expect(list.value[0].game).toBe('代号鸢')
  expect(panel().textContent).toContain('所属游戏尚未修改')
  updateAccount.mockResolvedValueOnce({ ...rows[0], game: '如鸢' })
  await submit()
  expect(checkAccountGame).toHaveBeenCalledTimes(3)
  expect(updateAccount).toHaveBeenCalledWith('a', { game: '如鸢' }, '"fresh"')
  expect(list.value[0].game).toBe('如鸢')
})

it('等待预判时切档，迟到结果不能代替新档案同意撤销', async () => {
  const { wrapper } = render()
  await chooseDifferentGame(wrapper)
  const pending = deferred()
  checkAccountGame.mockReturnValueOnce(pending.promise)
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(true)
  await submit()
  activeAccount.set('b')
  pending.resolve(needsRevoke)
  await flushPromises()
  expect(confirm).not.toHaveBeenCalled()
  expect(revokeAccountShare).not.toHaveBeenCalled()
  expect(updateAccount).not.toHaveBeenCalled()
})

it('残留分享或未明确返回撤销状态时不改游戏', async () => {
  const { wrapper } = render()
  await chooseDifferentGame(wrapper)
  checkAccountGame.mockResolvedValueOnce({ version: '"stale"' }).mockResolvedValueOnce(needsRevoke)
  await submit()
  expect(panel().querySelector('[role="alert"]').textContent).toContain('重新检查')
  vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(true)
  revokeAccountShare.mockResolvedValueOnce({ account_id: 'b', requires_revocation: false })
  await submit()
  expect(panel().querySelector('[role="alert"]').textContent).toContain('未能确认')
  expect(updateAccount).not.toHaveBeenCalled()
})

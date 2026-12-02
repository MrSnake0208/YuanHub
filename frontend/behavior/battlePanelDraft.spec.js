import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { defineComponent, ref } from 'vue'
import { flushPromises, mount } from '@vue/test-utils'
import { useBattleDraft } from '../src/composables/useBattleDraft.js'
import { battlePanelDraftModel as model, createBattlePanelDraft, validateBattlePanelDraft } from '../src/utils/battlePanelDraft.js'
import { panelCloud } from '../test-support/battlePanelCloud.js'
import { dialog } from '../src/utils/dialog.js'

vi.mock('../src/api/battlePanelDrafts.js', async () => (await import('../test-support/battlePanelCloud.js')).panelCloud.api)
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
const mounted = []
const start = async (user = 'u1', account = 'a') => {
  const owner = ref(user), selected = ref(account)
  let state
  const wrapper = mount(defineComponent({ setup() { state = useBattleDraft(owner, selected, ref('代号鸢'), model); return () => null } }))
  mounted.push(wrapper); await flushPromises()
  return { state, owner, selected, wrapper }
}
const cache = (user = 'u1', account = 'a') => model.decodeCache(localStorage.getItem(model.cacheKey(user, account)))
beforeEach(() => { localStorage.clear(); panelCloud.reset(); dialog.confirm.mockResolvedValue(false); vi.useFakeTimers() })
afterEach(async () => { mounted.splice(0).forEach(wrapper => wrapper.unmount()); await flushPromises(); vi.useRealTimers() })

it('完整且未填完的养成都能保存，跨设备恢复；原配队表缓存不受影响', async () => {
  localStorage.setItem('yh_battle_cloud_draft:v1:["u1","a"]', '原配队表缓存')
  const first = await start()
  const member = { id: 1, level: '', breakthrough: null, potential: 17, star: 13, awakened: false, discs: [2],
    oddities: { 101: null, 102: 500 }, stones: [{ id: 9, level: 40, breakthrough: null }], base_override: null, energy_cap: null, entry_energy: 1 }
  first.state.draft.value.workspace = { slots: [1], drafts: { 1: member }, imported: { 1: { training: true, discIndex: 0, missing: ['待核词条'], notes: ['未确定品质'] } }, active: 0, enemies: 3, starColor: 'purple', hanLayers: 3 }
  first.state.draft.value.title = '未填完的张角队'
  expect(cache().pending).toBe(true)
  await vi.advanceTimersByTimeAsync(1600)
  expect(first.state.status.value).toBe('已同步到云端')
  const expected = JSON.parse(JSON.stringify(first.state.draft.value))
  first.wrapper.unmount(); localStorage.removeItem(model.cacheKey('u1', 'a'))
  const second = await start()
  expect(second.state.draft.value).toEqual(expected)
  expect(localStorage.getItem('yh_battle_cloud_draft:v1:["u1","a"]')).toBe('原配队表缓存')
})

it('新建、复制、切换和删除只影响目标草稿，名称与战斗条件可以恢复', async () => {
  const { state } = await start()
  const firstId = state.currentId.value
  state.draft.value.title = '主力队'; state.draft.value.workspace.enemies = 3
  await state.create({ ...JSON.parse(JSON.stringify(state.draft.value)), title: '主力队副本' })
  const copyId = state.currentId.value
  state.draft.value.workspace.enemies = 5
  await state.switchTo(firstId)
  expect(state.draft.value.workspace.enemies).toBe(3)
  expect(state.draft.value.title).toBe('主力队')
  await state.remove(copyId)
  expect(panelCloud.rows.has(firstId)).toBe(true)
  expect(panelCloud.rows.has(copyId)).toBe(false)
  await state.create()
  expect(state.draft.value.workspace.slots).toEqual([])
  expect(state.draft.value.workspace.enemies).toBe(1)
})

it('断网保留未同步副本并阻止覆盖式切换，重新进入后恢复并补同步', async () => {
  const { state, wrapper } = await start()
  const id = state.currentId.value
  panelCloud.api.saveBattleDraft.mockRejectedValue(new Error('断网'))
  state.draft.value.title = '断网中修改'
  expect(await state.flush()).toBe(false)
  expect(await state.create()).toBe(false)
  expect(cache().draft.title).toBe('断网中修改')
  wrapper.unmount(); await flushPromises()
  panelCloud.api.saveBattleDraft.mockImplementation(async (user, account, target, revision, draft) => {
    const row = panelCloud.rows.get(target)
    expect([user, account, revision]).toEqual([row.user, row.account, row.revision])
    row.draft = JSON.parse(JSON.stringify(draft)); row.revision++
    return { ...row, title: draft.title, game: draft.game }
  })
  const next = await start()
  expect(next.state.currentId.value).toBe(id)
  expect(next.state.draft.value.title).toBe('断网中修改')
  await next.state.flush()
  expect(panelCloud.rows.get(id).draft.title).toBe('断网中修改')
  expect(cache().pending).toBe(false)
})

it('另一台设备更新时不静默覆盖，用户可选择云端版本或保留本机内容', async () => {
  const { state } = await start()
  const id = state.currentId.value, row = panelCloud.rows.get(id)
  state.draft.value.title = '电脑'
  await panelCloud.api.saveBattleDraft('u1', 'a', id, row.revision, { ...createBattlePanelDraft(), title: '手机' })
  await state.flush()
  expect(state.conflict.value).toBe(true)
  expect(row.draft.title).toBe('手机')
  expect(cache().draft.title).toBe('电脑')
  await state.resolveConflict(false)
  expect(state.draft.value.title).toBe('手机')
  state.draft.value.title = '保留电脑'
  await panelCloud.api.saveBattleDraft('u1', 'a', id, row.revision, { ...createBattlePanelDraft(), title: '再次更新' })
  await state.flush(); await state.resolveConflict(true)
  expect(row.draft.title).toBe('保留电脑')
  expect(state.conflict.value).toBe(false)
})

it('切换账号或用户后，迟到的云端内容不能写进新范围', async () => {
  const { state, selected, owner } = await start()
  state.draft.value.title = 'A 的私有配队'; await state.flush()
  let finish
  panelCloud.api.listBattleDrafts.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  selected.value = 'b'; await flushPromises()
  owner.value = 'u2'; await flushPromises()
  state.draft.value.title = '用户2'; await state.flush()
  finish({ limit: 100, drafts: [] }); await flushPromises()
  expect(state.draft.value.title).toBe('用户2')
  expect([...panelCloud.rows.values()].filter(row => row.user === 'u1' && row.account === 'b')).toHaveLength(0)
  expect([...panelCloud.rows.values()].find(row => row.user === 'u1' && row.account === 'a').draft.title).toBe('A 的私有配队')
})

it('损坏缓存与本机存储失败不显示假成功，原存档保留', async () => {
  const key = model.cacheKey('u1', 'a')
  localStorage.setItem(key, '损坏但需要保留的原文')
  const { state } = await start()
  expect(state.blocked.value).toBe(true)
  expect(localStorage.getItem(key)).toBe('损坏但需要保留的原文')
  state.overwrite(); await state.flush()
  const before = localStorage.getItem(key)
  const set = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('存储已满') })
  panelCloud.api.saveBattleDraft.mockRejectedValue(new Error('断网'))
  try {
    state.draft.value.title = '尚未保存'; await state.flush()
    expect(state.dirty.value).toBe(true)
    expect(state.saveError.value).not.toBe('')
    expect(localStorage.getItem(key)).toBe(before)
  } finally { set.mockRestore() }
})

it('草稿校验拒绝跳位引用和其他格式，剔除账号响应与预测结果', () => {
  const value = createBattlePanelDraft()
  value.user_id = '私有标识'; value.result = { attack: 999 }
  expect(validateBattlePanelDraft(value)).toEqual(createBattlePanelDraft())
  value.workspace.slots = [1]
  expect(() => validateBattlePanelDraft(value)).toThrow()
  expect(() => model.decode(JSON.stringify({ ...createBattlePanelDraft(), version: 2 }))).toThrow()
})

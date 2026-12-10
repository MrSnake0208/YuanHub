import { chooseBattleMember, battleField, battleCell } from '../test-support/battleEditor.js'
import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import { reactive } from 'vue'
import BattleImages from '../src/pages/tools/battle-images.vue'
import BattleImageExport from '../src/components/work/BattleImageExport.vue'
import BattleImageSheet from '../src/components/work/BattleImageSheet.vue'
import { createBattleDraft, buildBattleImageModel } from '../src/utils/battleImages.js'
import { renderBattleImage } from '../src/utils/battleImageCapture.js'
import { dialog } from '../src/utils/dialog.js'
import { getOperatorCatalog } from '../src/api/operator.js'
import { AGENT_CATALOG } from '../src/data/inventory/catalog.js'
import { battleDraftKey, decodeBattleDraft } from '../src/utils/battleDraft.js'
import { beta } from '../src/store/beta.js'

const hooks = vi.hoisted(() => ({ leave: null }))
vi.mock('vue-router', () => ({ onBeforeRouteLeave: fn => { hooks.leave = fn }, useRouter: () => ({ replace: vi.fn(), currentRoute: { value: { fullPath: '/tools/battle-images' } } }) }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
vi.mock('../src/utils/battleImageCapture.js', () => ({ renderBattleImage: vi.fn() }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn(), getOperatorCurrent: vi.fn(), getCurrentOperatorPanels: vi.fn() }))
// 攻略云端草稿走同一套内存夹具：未登录时页面仍按本机草稿工作，但读取失败不会切断编辑区。
vi.mock('../src/api/battleDrafts.js', async () => (await import('../test-support/battlePanelCloud.js')).panelCloud.api)

beforeEach(() => {
  vi.clearAllMocks()
  beta.campaign = { accessMode: 'OPEN' }; beta.publicError = ''
  URL.createObjectURL = vi.fn(() => `blob:test-${URL.createObjectURL.mock.calls.length}`)
  URL.revokeObjectURL = vi.fn()
  renderBattleImage.mockResolvedValue(new Blob(['png']))
  dialog.confirm.mockResolvedValue(true)
  getOperatorCatalog.mockResolvedValue({ operators: AGENT_CATALOG })
})
// 编辑弹窗经 Teleport 挂到 body；VTU 的 teleport 桩会重挂其内容，故用真实 Teleport 并从 body 查询。
const page = () => {
  const w = mount(BattleImages, { attachTo: document.body, global: { stubs: { IslandSidebar: true, SiteFooter: true } } })
  return Object.assign(new DOMWrapper(document.body), { unmount: w.unmount.bind(w) })
}
const button = (wrapper, text) => wrapper.findAll('button').find(button => button.text() === text)
// 已有动作的格子不再是按钮；点整格只切换列，不会把已有步骤改成正在编辑。
const battleColumn = async (wrapper, round = 1, slot = 1) => {
  const row = wrapper.findAll('.battle-action-matrix tbody > tr')[round - 1]
  await row.findAll('td')[slot - 1].trigger('click')
}
const actionButton = (wrapper, type) => {
  const buttons = wrapper.findAll(`[data-action="${type}"]`)
  return buttons.find(button => !button.attributes('disabled')) || buttons[0]
}
const draftWithActions = () => {
  const draft = reactive(createBattleDraft())
  draft.operators[0].name = '杨修'
  draft.rounds[0].actions = [{ slot: 0, type: 'attack', target: 2 }]
  return draft
}

it('游客可完成两种出图；已保存草稿可离开，保存失败时保护输入', async () => {
  const wrapper = page()
  expect(hooks.leave()).toBe(true)
  await chooseBattleMember(wrapper, '杨修', 1)
  await wrapper.get('[aria-label="1号位生命"]').setValue('0')
  await button(wrapper, '生成配队图').trigger('click'); await flushPromises()
  expect(wrapper.get('.battle-image-result img').attributes('alt')).toBe('上阵密探')
  expect(renderBattleImage).toHaveBeenCalledTimes(1)
  await wrapper.get('[aria-label="关闭图片预览，返回编辑"]').trigger('click')
  await button(wrapper, '操作表').trigger('click'); await battleCell(wrapper)
  await actionButton(wrapper, 'attack').trigger('click')
  await wrapper.get('[aria-label="动作目标"] button').trigger('click')
  expect(wrapper.get('[aria-label="动作目标"] button').attributes('aria-pressed')).toBe('true')
  await actionButton(wrapper, 'ultimate').trigger('click')
  await wrapper.get('[aria-label="第1回合备注"]').setValue('先打左二')
  await button(wrapper, '生成操作图').trigger('click'); await flushPromises()
  expect(wrapper.get('.battle-image-result img').attributes('alt')).toBe('操作记录 · 第1—1回合')
  const snapshot = renderBattleImage.mock.calls.at(-1)[0]
  expect(snapshot.textContent).toContain('先打左二')
  expect([...snapshot.querySelectorAll('.action-chip b')].map(node => node.textContent)).toEqual(['1', '2'])
  expect(snapshot.querySelectorAll('.action-chip .action-symbol')[0].textContent).toBe('A')
  expect(snapshot.querySelectorAll('.action-chip .action-symbol')[1].classList.contains('is-up')).toBe(true)
  await wrapper.get('[aria-label="关闭图片预览，返回编辑"]').trigger('click')
  expect(await hooks.leave()).toBe(true)
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('quota') })
  await wrapper.get('[aria-label="第1回合备注"]').setValue('未保存的修改')
  dialog.confirm.mockResolvedValueOnce(false)
  expect(await hooks.leave()).toBe(false)
  const event = new Event('beforeunload', { cancelable: true })
  window.dispatchEvent(event)
  expect(event.defaultPrevented).toBe(true)
  wrapper.unmount()
  expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:test-2')
})

it('名称尚未触发确认时，刷新仍保护未提交的输入', async () => {
  const wrapper = page()
  await wrapper.get('[aria-label="编辑1号位"]').trigger('click')
  const input = wrapper.get('[aria-label="1号位密探"]')
  input.element.value = '正在输入'
  await input.trigger('input')
  const event = new Event('beforeunload', { cancelable: true })
  window.dispatchEvent(event)
  expect(event.defaultPrevented).toBe(true)
  await wrapper.get('.battle-draft-import-export button:last-child').trigger('click')
  expect(wrapper.text()).toContain('请先确认密探名称')
  dialog.confirm.mockResolvedValueOnce(false)
  await button(wrapper, '完成').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-label="1号位密探"]').element.value).toBe('正在输入')
  await button(wrapper, '完成').trigger('click'); await flushPromises()
  expect(wrapper.find('[aria-label="1号位密探"]').exists()).toBe(false)
})

it('清空槽位取消后保留配置，确认后保留动作但禁止缺人出图', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修')
  await wrapper.get('[aria-label="1号位生命"]').setValue('200')
  await button(wrapper, '操作表').trigger('click'); await battleCell(wrapper)
  await actionButton(wrapper, 'attack').trigger('click')
  await button(wrapper, '配队表').trigger('click')
  await wrapper.get('[aria-label="编辑1号位"]').trigger('click')
  expect(wrapper.get('#battle-member-detail [aria-pressed="true"]').text()).toBe('练度')
  // 页签只保留配置项；更换入口在头像上，清空槽位与重新带入同属整位密探操作。
  expect(wrapper.findAll('#battle-member-detail .battle-subnav button').map(item => item.text())).toEqual(['练度', '命盘', '星石'])
  dialog.confirm.mockResolvedValueOnce(false)
  await button(wrapper, '清空该槽位').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('200')
  await button(wrapper, '清空该槽位').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('')
  expect(decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).rounds[0].actions).toHaveLength(1)
  await button(wrapper, '操作表').trigger('click')
  await button(wrapper, '生成操作图').trigger('click'); await flushPromises()
  expect(renderBattleImage).not.toHaveBeenCalled()
  expect(wrapper.text()).toContain('请先填写至少一位密探')
})

it('操作可修改、重排、撤回；删除回合取消后不丢记录', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  await button(wrapper, '操作表').trigger('click'); await battleCell(wrapper)
  await actionButton(wrapper, 'attack').trigger('click')
  await actionButton(wrapper, 'ultimate').trigger('click')
  await wrapper.get('.battle-sequence-chips li:nth-child(2) button').trigger('click')
  expect(wrapper.get('[aria-label="第2步延后"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="第2步提前"]').trigger('click')
  expect(wrapper.get('.battle-sequence-chips li:first-child button').attributes('aria-label')).toBe('第1步：杨修 大招 BOSS，点按修改')
  expect(wrapper.get('[aria-label="第1步提前"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="第1步延后"]').trigger('click')
  expect(wrapper.get('.battle-sequence-chips li:first-child button').attributes('aria-label')).toBe('第1步：杨修 普攻 BOSS，点按修改')
  await wrapper.get('[aria-label="第2步提前"]').trigger('click')
  expect(wrapper.get('.battle-sequence-chips li:first-child button').attributes('aria-label')).toBe('第1步：杨修 大招 BOSS，点按修改')
  await wrapper.get('[aria-label="撤回最后一步"]').trigger('click')
  expect(wrapper.findAll('.battle-sequence-chips li')).toHaveLength(1)
  await button(wrapper, '新增回合').trigger('click')
  await actionButton(wrapper, 'defense').trigger('click')
  dialog.confirm.mockResolvedValueOnce(false)
  await button(wrapper, '删除本回合').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.battle-action-matrix tbody > tr > th[scope="row"]')).toHaveLength(2)
  await button(wrapper, '删除本回合').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.battle-action-matrix tbody > tr > th[scope="row"]')).toHaveLength(1)
  expect(wrapper.get('.battle-sequence-chips li:first-child button').attributes('aria-label')).toBe('第1步：杨修 大招 BOSS，点按修改')
})

it('更换密探需要确认，确认后清空旧练度，取消不改名', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  await wrapper.get('[aria-label="1号位生命"]').setValue('1000')
  dialog.confirm.mockResolvedValueOnce(false)
  await chooseBattleMember(wrapper, '贾诩', 1); await flushPromises()
  expect(wrapper.get('[aria-label="编辑1号位"]').text()).toContain('杨修')
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('1000')
  await chooseBattleMember(wrapper, '贾诩', 1); await flushPromises()
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('')
})

it('输入变化或取消后，旧异步出图不能重新出现', async () => {
  let finish
  renderBattleImage.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  const draft = draftWithActions()
  const wrapper = mount(BattleImageExport, { props: { draft, kind: 'actions' } })
  const generating = wrapper.vm.generate()
  await flushPromises()
  draft.title = '新标题'
  await flushPromises()
  finish(new Blob(['old'])); await generating; await flushPromises()
  expect(URL.createObjectURL).not.toHaveBeenCalled()
  expect(wrapper.find('.battle-image-result').exists()).toBe(false)
  expect(button(wrapper, '生成图片').attributes('disabled')).toBeUndefined()
})

it('过长操作图自动拆分并保留全部回合，失败可重试', async () => {
  const draft = draftWithActions()
  draft.rounds = Array.from({ length: 6 }, () => ({ actions: [{ slot: 0, type: 'attack', target: 2 }], remark: '' }))
  renderBattleImage.mockRejectedValueOnce(Object.assign(new Error('too tall'), { code: 'IMAGE_TOO_TALL' }))
  const wrapper = mount(BattleImageExport, { props: { draft, kind: 'actions' } })
  await wrapper.vm.generate(); await flushPromises()
  expect(wrapper.findAll('figcaption').map(item => item.text())).toEqual([
    '操作记录 · 第1—3回合保存第 1 张', '操作记录 · 第4—6回合保存第 2 张',
  ])
  renderBattleImage.mockRejectedValueOnce(new Error('图片加载失败'))
  await wrapper.vm.generate(); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('图片加载失败')
  expect(draft.rounds).toHaveLength(6)
  await button(wrapper, '重新生成').trigger('click'); await flushPromises()
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
})

it('分享图以文字渲染用户内容，五槽位与明确的零均保留', () => {
  const draft = draftWithActions()
  draft.title = '<img src=x onerror=alert(1)>'
  draft.operators[0].hp = '0'
  draft.operators[0].forbiddenDiscs = '<script>坏内容</script>'
  const wrapper = mount(BattleImageSheet, { props: { model: buildBattleImageModel(draft), kind: 'team' } })
  expect(wrapper.get('h1').text()).toBe(draft.title)
  expect(wrapper.find('h1 img').exists()).toBe(false)
  expect(wrapper.find('script').exists()).toBe(false)
  expect(wrapper.findAll('.team-card-head')).toHaveLength(5)
  const cell = (slot, stat) => wrapper.get(`.team-card-cell[data-slot="${slot}"][data-stat="${stat}"]`)
  expect(cell(0, 'hp').text()).toBe('0')
  expect(cell(1, 'hp').text()).toBe('')
  expect(cell(0, 'forbiddenDiscs').text()).toContain('<script>坏内容</script>')
})

it('五列表格直接编辑对应密探，切换槽位不丢数据，预览按需打开', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  await wrapper.get('[aria-label="1号位生命"]').setValue('12345')
  expect(wrapper.find('.battle-preview-paper').exists()).toBe(false)
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('12345')
  await wrapper.get('[aria-label="编辑2号位"]').trigger('click')
  expect(wrapper.get('[aria-label="编辑2号位"]').attributes('aria-expanded')).toBe('true')
  await chooseBattleMember(wrapper, '贾诩', 2)
  await wrapper.get('[aria-label="2号位攻击"]').setValue('6789')
  await wrapper.get('[aria-label="编辑1号位"]').trigger('click')
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('12345')
  expect(wrapper.get('[aria-label="2号位攻击"]').element.value).toBe('6789')
  expect(wrapper.findAll('.battle-slot-art img')).toHaveLength(2)
  expect(renderBattleImage).not.toHaveBeenCalled()
})

it('第六回合生成到同一张完整图片，可打开原图并保存', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  await button(wrapper, '操作表').trigger('click'); await battleCell(wrapper)
  for (let index = 0; index < 5; index++) await button(wrapper, '新增回合').trigger('click')
  await wrapper.get('[aria-label="第6回合备注"]').setValue('第六回合说明')
  await actionButton(wrapper, 'attack').trigger('click')
  await button(wrapper, '生成操作图').trigger('click'); await flushPromises()
  expect(wrapper.findAll('.battle-image-result')).toHaveLength(1)
  const snapshot = renderBattleImage.mock.calls.at(-1)[0]
  expect([...snapshot.querySelectorAll('.action-round-label')].map(node => node.textContent)).toEqual(['1', '2', '3', '4', '5', '6'])
  expect(snapshot.textContent).toContain('第六回合说明')
  expect(wrapper.find('button[aria-label="放大查看：操作记录 · 第1—6回合"]').exists()).toBe(true)
  expect(wrapper.get('.battle-export-save').attributes('href')).toBe('blob:test-1')
  expect(wrapper.get('.battle-export-save').attributes('download')).toBe('YuanHub-操作记录 · 第1—6回合.png')
})

const savedOperator = () => decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).operators[0]
const removeTerm = (wrapper, label, index) => wrapper.get(`[aria-label^="移除${label}第${index}项："]`).trigger('click')

it('超限命盘草稿不覆盖已保存内容，阻止草稿导出和两种出图，移除多余词条后恢复保存与生成', async () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '贾诩'
  draft.operators[0].discs = '冷酷毒计\n初始能量+2\n技能伤害大幅增加\n抽到吉时伤害提升'
  const key = battleDraftKey('', ''), raw = JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft })
  localStorage.setItem(key, raw)
  const wrapper = page(); await flushPromises()
  await battleField(wrapper, '携带命盘')
  expect(wrapper.get('#battle-member-detail .battle-error').text()).toContain('当前 4 项')
  expect(localStorage.getItem(key)).toBe(raw)
  await wrapper.get('.battle-draft-import-export button:last-child').trigger('click')
  expect(wrapper.text()).toContain('最多 3 项')
  expect(URL.createObjectURL).not.toHaveBeenCalled()
  await button(wrapper, '生成配队图').trigger('click'); await flushPromises()
  await button(wrapper, '操作表').trigger('click'); await battleCell(wrapper)
  await actionButton(wrapper, 'attack').trigger('click')
  await button(wrapper, '生成操作图').trigger('click'); await flushPromises()
  expect(renderBattleImage).not.toHaveBeenCalled()
  dialog.confirm.mockResolvedValueOnce(false)
  expect(await hooks.leave()).toBe(false)
  await button(wrapper, '配队表').trigger('click')
  await battleField(wrapper, '携带命盘')
  await removeTerm(wrapper, '图鉴外携带', 4)
  expect(wrapper.text()).not.toContain('携带命盘最多 3 项')
  expect(savedOperator().discs).toBe('冷酷毒计\n初始能量+2\n技能伤害大幅增加')
  expect(hooks.leave()).toBe(true)
  await button(wrapper, '生成配队图').trigger('click'); await flushPromises()
  expect(renderBattleImage).toHaveBeenCalledTimes(1)
})

it('旧版六词条草稿完整恢复，修正前保留原文且不能生成', async () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '贾诩'
  draft.operators[0].discs = '甲\n乙\n丙\n丁\n戊\n己'
  const key = battleDraftKey('', ''), raw = JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft })
  localStorage.setItem(key, raw)
  const wrapper = page(); await flushPromises()
  await battleField(wrapper, '携带命盘')
  expect(wrapper.findAll('.battle-selected-terms button').map(item => item.text())).toEqual(['甲', '乙', '丙', '丁', '戊', '己'])
  expect(wrapper.text()).toContain('当前 6 项')
  expect(localStorage.getItem(key)).toBe(raw)
  await button(wrapper, '生成配队图').trigger('click'); await flushPromises()
  expect(renderBattleImage).not.toHaveBeenCalled()
  for (let index = 6; index > 3; index -= 1) await removeTerm(wrapper, '图鉴外携带', index)
  expect(savedOperator().discs).toBe('甲\n乙\n丙')
})

it('命盘按词条标记携带、必须或禁用：携带最多三项，必须属于携带，禁用不计入且与携带互斥', async () => {
  const names = ['冷酷毒计', '初始能量+2', '技能伤害大幅增加', '抽到吉时伤害提升']
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char_002_jiaxu', name: '贾诩', games: ['如鸢'], discs: names.map(ot_name => ({ ot_name })) }] })
  const wrapper = page(); await flushPromises()
  await chooseBattleMember(wrapper, '贾诩', 1)
  await battleField(wrapper, '携带命盘')
  expect(wrapper.find('#battle-member-detail textarea').exists()).toBe(false)
  expect(wrapper.findAll('.battle-subnav button').map(item => item.text())).toEqual(['练度', '命盘', '星石'])
  const pick = (state, name) => wrapper.get(`[aria-label="${state}命盘：${name}"]`)
  await pick('携带', names[0]).trigger('click')
  await pick('必须', names[1]).trigger('click')
  await pick('携带', names[2]).trigger('click')
  expect(savedOperator().discs).toBe(names.slice(0, 3).join('\n'))
  expect(savedOperator().requiredDiscs).toBe(names[1])
  expect(pick('携带', names[3]).attributes('disabled')).toBeDefined()
  expect(pick('必须', names[3]).attributes('disabled')).toBeDefined()
  await pick('禁用', names[3]).trigger('click')
  expect(savedOperator().forbiddenDiscs).toBe(names[3])
  expect(savedOperator().discs).toBe(names.slice(0, 3).join('\n'))
  // 禁用一个携带中的必须项：同时移出携带与必须，腾出携带位。
  await pick('禁用', names[1]).trigger('click')
  expect(savedOperator()).toMatchObject({ discs: [names[0], names[2]].join('\n'), requiredDiscs: '', forbiddenDiscs: [names[3], names[1]].join('\n') })
  expect(pick('携带', names[3]).attributes('disabled')).toBeUndefined()
  // 再点亮起的必须只取消要求，仍保留携带；必须项点携带退回携带，再点一次移出携带。
  await pick('必须', names[0]).trigger('click')
  expect(savedOperator().requiredDiscs).toBe(names[0])
  await pick('必须', names[0]).trigger('click')
  expect(savedOperator()).toMatchObject({ discs: [names[0], names[2]].join('\n'), requiredDiscs: '' })
  await pick('必须', names[2]).trigger('click')
  await pick('携带', names[2]).trigger('click')
  expect(savedOperator()).toMatchObject({ discs: [names[0], names[2]].join('\n'), requiredDiscs: '' })
  await pick('携带', names[2]).trigger('click')
  expect(savedOperator()).toMatchObject({ discs: names[0], requiredDiscs: '' })
  // 图鉴命盘都在列表里标记，顶部不再重复列出；标记过程中条目留在原位，不重排。
  expect(wrapper.find('#battle-member-detail .battle-selected-terms').exists()).toBe(false)
  expect(wrapper.findAll('#battle-member-detail .battle-catalog-terms strong').map(item => item.text())).toEqual(names)
})

it('旧草稿中必须未携带、禁用仍携带的冲突只提示不改写，可在命盘分区修正', async () => {
  const draft = createBattleDraft()
  Object.assign(draft.operators[0], { name: '贾诩', discs: '甲\n乙', requiredDiscs: '丙', forbiddenDiscs: '乙' })
  const key = battleDraftKey('', ''), raw = JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft })
  localStorage.setItem(key, raw)
  const wrapper = page(); await flushPromises()
  await battleField(wrapper, '携带命盘')
  expect(wrapper.text()).toContain('「丙」标为必须但未携带')
  expect(wrapper.text()).toContain('「乙」标为禁用却仍在携带')
  expect(localStorage.getItem(key)).toBe(raw)
  await removeTerm(wrapper, '必须未携带', 1)
  await removeTerm(wrapper, '图鉴外携带', 2)
  expect(wrapper.text()).not.toContain('标为必须但未携带')
  expect(wrapper.text()).not.toContain('标为禁用却仍在携带')
  expect(savedOperator()).toMatchObject({ discs: '甲', requiredDiscs: '', forbiddenDiscs: '乙' })
})

it('表格按槽位编辑多动，重排是全队移动而非覆盖，边界按钮保留原数据', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  await chooseBattleMember(wrapper, '贾诩', 2)
  await button(wrapper, '操作表').trigger('click')
  await battleCell(wrapper, 1, 1)
  await actionButton(wrapper, 'attack').trigger('click')
  await battleCell(wrapper, 1, 2)
  await wrapper.get('[aria-label="贾诩 大招"]').trigger('click')
  await battleColumn(wrapper, 1, 1)
  await wrapper.get('[aria-label="动作目标"] button').trigger('click')
  await actionButton(wrapper, 'defense').trigger('click')
  expect(wrapper.findAll('.battle-action-mark b').map(mark => mark.text())).toContain('3↓')
  await wrapper.get('.battle-sequence-chips li:nth-child(3) button').trigger('click')
  await wrapper.get('[aria-label="第3步提前"]').trigger('click')
  await wrapper.get('[aria-label="第2步提前"]').trigger('click')
  const saved = () => decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).rounds[0].actions
  expect(saved()).toEqual([{ slot: 0, type: 'defense', target: 0 }, { slot: 0, type: 'attack', target: 2 }, { slot: 1, type: 'ultimate', target: 2 }])
  expect(wrapper.findAll('.battle-action-mark[data-order="3"] b').map(mark => mark.text())).toEqual(['3↑'])
  expect(wrapper.get('[aria-label="第1步提前"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="第1步提前"]').trigger('click')
  expect(saved()).toEqual([{ slot: 0, type: 'defense', target: 0 }, { slot: 0, type: 'attack', target: 2 }, { slot: 1, type: 'ultimate', target: 2 }])
  await wrapper.get('[aria-label="动作目标"] button:nth-of-type(5)').trigger('click')
  expect(saved()[0].target).toBe(4)
  expect(saved()[2].slot).toBe(1)
})

it('旧草稿中的重复、违规或图鉴外星石保留为当前值并标注，改选后才写入', async () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '杨修'; draft.operators[0].stars = '主星1：武曲\n主星2：紫微\n主星3：武曲\n辅星1：自造星'
  const key = battleDraftKey('', ''), raw = JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft })
  localStorage.setItem(key, raw)
  const wrapper = page(); await flushPromises()
  await battleField(wrapper, '星石 / 辅星')
  expect(wrapper.text()).toContain('主星2「紫微」仅限龙盾密探；主星3「武曲」与主星1重复')
  const current = label => wrapper.get(`[aria-label="${label}名称"]`).find('option:checked').text()
  expect(current('主星2')).toBe('紫微（不符合佩戴规则）')
  expect(current('主星3')).toBe('武曲（不符合佩戴规则）')
  expect(current('辅星1')).toBe('自造星（图鉴外）')
  expect(localStorage.getItem(key)).toBe(raw)
  await wrapper.get('[aria-label="主星3名称"]').setValue('天府')
  expect(decodeBattleDraft(localStorage.getItem(key)).operators[0].stars).toBe('主星1：武曲\n主星2：紫微\n主星3：天府\n辅星1：自造星')
  expect(wrapper.text()).not.toContain('与主星1重复')
})

it('星石六槽位使用现有草稿文本，旧说明不丢失，超限输入不能覆盖原值', async () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '杨修'; draft.operators[0].stars = '原作者说明：未填写不等于零'
  localStorage.setItem(battleDraftKey('', ''), JSON.stringify({ format: 'yuanhub-battle-draft', version: 1, draft }))
  const wrapper = page(); await flushPromises()
  await battleField(wrapper, '星石 / 辅星')
  expect(wrapper.findAll('.battle-star-slots .battle-star-row:not(.battle-star-head)')).toHaveLength(6)
  await wrapper.get('[aria-label="主星1名称"]').setValue('太阳')
  await wrapper.get('[aria-label="主星1等级"]').setValue('40')
  expect(wrapper.find('[aria-label="主星1品质"]').exists()).toBe(false)
  expect(wrapper.find('[aria-label="主星1突破"]').exists()).toBe(false)
  await wrapper.get('[aria-label="辅星3名称"]').setValue('文曲')
  const saved = () => decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).operators[0].stars
  expect(saved()).toContain('原作者说明：未填写不等于零')
  expect(saved()).toBe('主星1：太阳 · 40级\n辅星3：文曲\n原作者说明：未填写不等于零')
  const before = saved()
  await wrapper.get('[aria-label="主星1等级"]').setValue('-1')
  expect(saved()).toBe(before)
  expect(wrapper.get('[aria-label="主星1等级"]').element.value).toBe('40')
  expect(wrapper.text()).toContain('非负整数')
  // 名称只能下拉选择：已被其它槽位选中的太阳、杨修（神纪）不能佩戴的紫微都不在候选中。
  const select = wrapper.get('[aria-label="主星2名称"]')
  expect(select.element.tagName).toBe('SELECT')
  const options = select.findAll('option').map(option => option.text())
  expect(options[0]).toBe('未选择')
  expect(options).not.toContain('太阳'); expect(options).not.toContain('紫微'); expect(options).toContain('天机')
  await select.setValue('天机')
  expect(saved()).toBe('主星1：太阳 · 40级\n主星2：天机\n辅星3：文曲\n原作者说明：未填写不等于零')
  await select.setValue('')
  expect(saved()).toBe(before)
  // 表格只显示“星名+等级”，完整槽位描述保留在 title 中。
  expect(wrapper.get('[aria-label="编辑1号位主星"]').text()).toBe('太阳40')
  const support = wrapper.get('[aria-label="编辑1号位辅星"] span')
  expect(support.text()).toBe('文曲')
  expect(support.attributes('title')).toContain('辅星3：文曲')
  expect(wrapper.get('.battle-team-matrix').text()).toContain('原作者说明')
})

it('选人可搜索别名、按来源筛选，打开和关闭编辑弹窗恢复焦点', async () => {
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'char_001_yangxiu', name: '杨修', alias: '杨少主', games: ['如鸢'] }, { id: 'char_002_jiaxu', name: '贾诩', games: ['如鸢'] }] })
  const wrapper = page(); await flushPromises()
  const trigger = wrapper.get('[aria-label="编辑1号位"]')
  await trigger.trigger('click'); await flushPromises()
  expect(document.activeElement).toBe(wrapper.get('#battle-member-detail h3').element)
  await wrapper.get('[aria-label="搜索密探"]').setValue('杨少主')
  expect(wrapper.findAll('.battle-picker-grid button')).toHaveLength(1)
  await button(wrapper, '已招募').trigger('click')
  expect(wrapper.findAll('.battle-picker-grid button')).toHaveLength(0)
  expect(wrapper.text()).toContain('尚无账号候选')
  await button(wrapper, '全部').trigger('click')
  await wrapper.get('[aria-label="选择杨修，需手动填写"]').trigger('click'); await flushPromises()
  expect(trigger.text()).toContain('杨修')
  // 点击头像进入选人：当前密探有标记，可返回原配置页；搜不到时可直接用搜索词作自定义名称。
  await wrapper.get('[aria-label="更换1号位密探"]').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-label="选择杨修，当前"]').attributes('aria-current')).toBe('true')
  expect(wrapper.get('[aria-label="选择杨修，当前"]').text()).toContain('当前')
  await button(wrapper, '返回配置').trigger('click'); await flushPromises()
  expect(wrapper.get('#battle-member-detail [aria-pressed="true"]').text()).toBe('练度')
  await wrapper.get('[aria-label="更换1号位密探"]').trigger('click'); await flushPromises()
  await wrapper.get('[aria-label="搜索密探"]').setValue('图鉴外角色')
  await button(wrapper, '使用“图鉴外角色”作为自定义名称').trigger('click'); await flushPromises()
  expect(trigger.text()).toContain('图鉴外角色')
  await button(wrapper, '完成').trigger('click'); await flushPromises()
  expect(document.activeElement).toBe(trigger.element)
  wrapper.unmount()
})

it('草稿菜单选择后、点外部或按 Esc 收起；导出文件名带标题', async () => {
  const wrapper = page()
  const menu = wrapper.get('.battle-draft-menu').element
  menu.open = true
  document.body.dispatchEvent(new Event('pointerdown', { bubbles: true }))
  expect(menu.open).toBe(false)
  menu.open = true
  await wrapper.get('.battle-draft-menu').trigger('keydown', { key: 'Escape' })
  expect(menu.open).toBe(false)
  expect(document.activeElement).toBe(menu.querySelector('summary'))
  await wrapper.get('[aria-label="标题或关卡"]').setValue('主线 7-12')
  await chooseBattleMember(wrapper, '杨修', 1)
  let downloaded = ''
  const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function () { downloaded = this.download })
  menu.open = true
  await wrapper.get('.battle-draft-import-export button:last-child').trigger('click')
  expect(menu.open).toBe(false)
  expect(downloaded).toBe('YuanHub-主线 7-12-配队草稿.json')
  click.mockRestore()
  wrapper.unmount()
})

it('编辑内容是可用方向键切换的标签页，账号带入不混在标签中', async () => {
  const wrapper = page()
  const tabs = wrapper.findAll('[role="tab"]')
  expect(tabs.map(tab => tab.text())).toEqual(['配队表', '操作表'])
  expect(tabs[0].attributes('aria-selected')).toBe('true')
  await tabs[0].trigger('keydown', { key: 'ArrowRight' }); await flushPromises()
  expect(tabs[1].attributes('aria-selected')).toBe('true')
  expect(document.activeElement).toBe(tabs[1].element)
  expect(wrapper.get('[role="tabpanel"]').attributes('aria-labelledby')).toBe('battle-tab-actions')
  await tabs[1].trigger('keydown', { key: 'Home' }); await flushPromises()
  expect(tabs[0].attributes('aria-selected')).toBe('true')
  expect(wrapper.find('.battle-scroll-hint').exists()).toBe(false)
  wrapper.unmount()
})

it('密探编辑可填写练度和切换槽位；点击遮罩或按 Esc 关闭并恢复焦点与页面滚动', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  const dialogEl = wrapper.get('#battle-member-detail')
  expect(dialogEl.attributes('role')).toBe('dialog')
  expect(dialogEl.attributes('aria-modal')).toBe('true')
  expect(wrapper.get('#battle-member-detail [aria-pressed="true"]').text()).toBe('练度')
  expect(document.body.style.overflow).toBe('hidden')
  const hp = wrapper.findAll('#battle-member-detail .battle-stat-fields label').find(label => label.text().startsWith('生命')).get('input')
  await hp.setValue('31415')
  expect(wrapper.get('[aria-label="1号位生命"]').element.value).toBe('31415')
  expect(decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).operators[0].hp).toBe('31415')
  await wrapper.get('[aria-label="下一位：2号位"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#battle-member-detail h3').text()).toBe('2号位 · 选择密探')
  expect(wrapper.find('[aria-label="2号位密探"]').exists()).toBe(true)
  await wrapper.get('[aria-label="上一位：1号位 · 杨修"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#battle-member-detail [aria-pressed="true"]').text()).toBe('练度')
  await button(wrapper, '完成').trigger('click'); await flushPromises()
  const trigger = wrapper.get('[aria-label="编辑1号位"]')
  trigger.element.focus()
  await trigger.trigger('click'); await flushPromises()
  const mask = wrapper.get('.battle-dialog-mask')
  for (const type of ['pointerdown', 'pointerup', 'click']) mask.element.dispatchEvent(new MouseEvent(type, { bubbles: true, detail: 1 }))
  await flushPromises()
  expect(wrapper.find('#battle-member-detail').exists()).toBe(false)
  expect(document.activeElement).toBe(trigger.element)
  expect(document.body.style.overflow).toBe('')
  await trigger.trigger('click'); await flushPromises()
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); await flushPromises()
  expect(wrapper.find('#battle-member-detail').exists()).toBe(false)
  expect(document.activeElement).toBe(trigger.element)
  expect(document.body.style.overflow).toBe('')
  wrapper.unmount()
})

it('练度页等级与修为可选择或逐级调整，修为按等级规则限制；化极按星级、节点与觉醒选择', async () => {
  const wrapper = page()
  await chooseBattleMember(wrapper, '杨修', 1)
  const select = id => wrapper.get(`#battle-member-detail #battle-stat-${id}`)
  const control = label => wrapper.get(`#battle-member-detail [aria-label="${label}"]`)
  const choice = (group, text) => control(group).findAll('button').find(item => item.text() === text)
  expect(select('level').findAll('option').map(item => item.text())).not.toContain('未知')
  await select('level').setValue('80')
  expect(wrapper.get('[aria-label="1号位等级"]').element.value).toBe('80')
  expect(select('elite').findAll('option')).toHaveLength(1 + 13)
  expect(wrapper.get('#battle-member-detail').text()).toContain('Lv.80 修为上限 13')
  await control('修为加 1').trigger('click')
  expect(select('elite').element.value).toBe('1')
  await select('elite').setValue('13')
  expect(control('修为加 1').attributes('disabled')).toBeDefined()
  // 等级下调后不静默改动修为，提示规则并提供一键修正。
  await control('等级减 1').trigger('click')
  expect(wrapper.get('[aria-label="1号位等级"]').element.value).toBe('79')
  expect(wrapper.get('[aria-label="1号位修为"]').element.value).toBe('13')
  expect(wrapper.get('#battle-member-detail').text()).toContain('修为 13 需要 Lv.80')
  await button(wrapper, '改为修为 12').trigger('click')
  // 选定后不能回到空值；表格内清空、填 0 或非数字时恢复原值，超出上限按上限保存。
  expect(select('level').find('option[value=""]').exists()).toBe(false)
  const tableLevel = wrapper.get('[aria-label="1号位等级"]')
  for (const value of ['', '0', 'abc']) {
    await tableLevel.trigger('focus'); await tableLevel.setValue(value); await tableLevel.trigger('change')
    expect(tableLevel.element.value).toBe('79')
  }
  await tableLevel.trigger('focus'); await tableLevel.setValue('120'); await tableLevel.trigger('change')
  expect(tableLevel.element.value).toBe('100')
  await tableLevel.trigger('focus'); await tableLevel.setValue('79'); await tableLevel.trigger('change')
  expect(wrapper.get('[aria-label="1号位修为"]').element.value).toBe('12')
  await choice('化极', '4 星').trigger('click')
  await choice('化极节点', '2').trigger('click')
  // 星级与节点是同一单元格里的两段文本，中间的间隔号由样式生成。
  expect(wrapper.get('[aria-label="编辑1号位化极"]').findAll('.battle-huaji-part').map(part => part.text())).toEqual(['4 星', '2 节点'])
  await choice('化极', '5 星').trigger('click')
  expect(wrapper.find('#battle-member-detail [aria-label="化极节点"]').exists()).toBe(false)
  await choice('化极', '觉醒').trigger('click')
  expect(choice('化极', '觉醒').attributes('aria-pressed')).toBe('true')
  expect(choice('化极', '5 星').attributes('aria-pressed')).toBe('false')
  const saved = decodeBattleDraft(localStorage.getItem(battleDraftKey('', ''))).operators[0]
  expect(saved).toMatchObject({ level: '79', elite: '12', huaji: '5 星 · 已觉醒' })
  // 三星密探化极上限为 4 星且无觉醒。
  await chooseBattleMember(wrapper, '蛾使', 2)
  expect(control('化极').findAll('button').map(item => item.text())).toEqual(['1 星', '2 星', '3 星', '4 星'])
  await choice('化极', '4 星').trigger('click')
  expect(wrapper.get('[aria-label="编辑2号位化极"]').text()).toBe('4 星')
  await control('清除化极').trigger('click')
  expect(wrapper.get('[aria-label="编辑2号位化极"]').text()).toBe('选择')
  expect(wrapper.find('#battle-member-detail [aria-label="清除化极"]').exists()).toBe(false)
  wrapper.unmount()
})

import { expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import BattleRecorder from '../src/components/work/BattleRecorder.vue'
import BattleImageSheet from '../src/components/work/BattleImageSheet.vue'
import { buildBattleImageModel, createBattleDraft } from '../src/utils/battleImages.js'

const setup = () => {
  const draft = reactive(createBattleDraft())
  draft.operators[0].name = '杨修'
  // 桌面动作链 Teleport 到录入面板内的锚点，锚点必须在 document 中。
  const wrapper = mount(BattleRecorder, { attachTo: document.body, props: { operators: draft.operators, rounds: draft.rounds, targets: draft.targets, absentTargets: draft.absentTargets } })
  const button = text => wrapper.findAll('button').find(item => item.text() === text)
  const group = label => wrapper.get(`[role="group"][aria-label="${label}"]`)
  return { draft, wrapper, button, group }
}

it('场景交互插入全队出手顺序，不需要目标；表格不加列，挂在上一位出手密探格内', async () => {
  const { draft, wrapper, group } = setup()
  await wrapper.get('[aria-label="编辑第1回合1号位动作"]').trigger('click')
  await group('记录动作').get('[aria-label="杨修 普攻"]').trigger('click')
  await wrapper.get('[aria-label="场景交互（互）"]').trigger('click')
  expect(draft.rounds[0].actions).toEqual([{ slot: 0, type: 'attack', target: 2 }, { type: 'interaction' }])
  expect(group('动作目标').findAll('button').every(item => item.attributes('disabled') === undefined)).toBe(true)
  await group('记录动作').get('[aria-label="杨修 大招"]').trigger('click')
  expect(draft.rounds[0].actions).toEqual([{ slot: 0, type: 'attack', target: 2 }, { type: 'interaction' }, { slot: 0, type: 'ultimate', target: 2 }])
  expect(wrapper.findAll('thead th')).toHaveLength(6)
  // 只打一个目标时与出图一致，不逐格重复目标名。
  expect(wrapper.get('tr[data-battle-row="0"] .battle-action-cell').findAll('.battle-action-mark').map(mark => mark.text())).toEqual(['1A', '2互', '3↑'])
  expect(wrapper.get('[aria-label="本回合出手顺序"] [aria-label="第2步：场景交互（互），点按修改"]').text()).toContain('场景交互')
})

it('修改场景交互步骤时，点矩阵直接改成密探动作，再点场景交互改回，序号不变', async () => {
  const { draft, wrapper, group } = setup()
  draft.rounds[0].actions.push({ slot: 0, type: 'attack', target: 1 }, { type: 'interaction' })
  await wrapper.get('table button[aria-label="编辑第1回合"]').trigger('click')
  await wrapper.get('[aria-label="本回合出手顺序"] [aria-label="第2步：场景交互（互），点按修改"]').trigger('click')
  expect(wrapper.get('[aria-label="场景交互（互）"]').attributes('aria-pressed')).toBe('true')
  await group('修改第2步动作').get('[aria-label="杨修 普攻"]').trigger('click')
  expect(draft.rounds[0].actions[1]).toEqual({ slot: 0, type: 'attack', target: 2 })
  expect(draft.rounds[0].actions).toEqual([{ slot: 0, type: 'attack', target: 1 }, { slot: 0, type: 'attack', target: 2 }])
  await wrapper.get('[aria-label="场景交互（互）"]').trigger('click')
  expect(draft.rounds[0].actions).toEqual([{ slot: 0, type: 'attack', target: 1 }, { type: 'interaction' }])
})

it('操作图不加场景交互列：互以中性底挂在密探格内，用到时图例补一项', () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '杨修'
  draft.rounds = [{ remark: '', actions: [{ slot: 0, type: 'attack', target: 2 }, { type: 'interaction' }, { slot: 0, type: 'attack', target: 0 }] }, { remark: '', actions: [{ slot: 0, type: 'attack', target: 2 }] }]
  const model = buildBattleImageModel(draft)
  const sheet = rows => mount(BattleImageSheet, { props: { model, kind: 'actions', rows } })
  const used = sheet(model.rows)
  expect(used.findAll('.team-card-head')).toHaveLength(5)
  const chips = used.findAll('.action-cell')[0].findAll('.action-chip')
  expect(chips.map(chip => chip.text())).toEqual(['1A', '2互', '3A'])
  expect(chips[1].classes()).toContain('is-plain')
  expect(chips[1].attributes('style')).toBeUndefined()
  // 主位固定中性底，目标 0 保留目标色；图例将主位排最左，色块与动作一致。
  expect(chips[0].classes()).toContain('is-plain')
  expect(chips[0].attributes('style')).toBeUndefined()
  expect(chips[2].classes()).not.toContain('is-plain')
  expect(chips[2].attributes('style')).toContain('background')
  // 图例里的敌方站位环：用到的目标与主位写名字，主位单独描边。
  const targets = used.findAll('.sheet-target-ring .sheet-target')
  expect(targets.filter(target => !target.classes().includes('is-unused')).map(target => target.text())).toEqual(['左二', 'BOSS'])
  expect(used.get('.sheet-target.is-main').text()).toBe('BOSS')
  expect(used.get('.sheet-action-key').text()).toContain('互场景交互')
  expect(sheet(model.rows.slice(1)).get('.sheet-action-key').text()).not.toContain('场景交互')
})

it('属性图标只出现在配队图，操作图完整款与简化款都不显示', () => {
  const draft = createBattleDraft()
  draft.operators[0].name = '杨修'
  draft.rounds = [{ remark: '', actions: [{ slot: 0, type: 'attack', target: 2 }] }]
  const model = buildBattleImageModel(draft)
  model.operators[0].prof = '火'
  const icons = props => mount(BattleImageSheet, { props: { model, ...props } }).findAll('.team-card-prof').length
  expect(icons({ kind: 'team' })).toBe(1)
  expect(icons({ kind: 'actions', rows: model.rows })).toBe(0)
  expect(icons({ kind: 'actions', rows: model.rows, variant: 'simple' })).toBe(0)
})

it('桌面录入面板跟随当前回合，表格不插入编辑行；多目标时只标注非主目标', async () => {
  const { draft, wrapper, group } = setup()
  draft.rounds.push({ actions: [], remark: '' })
  draft.rounds[0].actions.push({ slot: 0, type: 'attack', target: 2 }, { slot: 0, type: 'attack', target: 2 }, { slot: 0, type: 'ultimate', target: 1 })
  await wrapper.get('table button[aria-label="编辑第1回合"]').trigger('click')
  const panel = wrapper.get('[role="region"][aria-label="录入面板"]')
  const tableRows = () => wrapper.findAll('tbody tr').map(row => row.attributes('data-battle-row'))
  expect(tableRows()).toEqual(['0', '1'])
  expect(wrapper.findAll('tr.battle-row-current').map(row => row.attributes('data-battle-row'))).toEqual(['0'])
  expect(panel.get('#battle-action-detail').attributes('aria-label')).toBe('编辑第1回合')
  expect(wrapper.get('tr[data-battle-row="0"] .battle-action-cell').findAll('.battle-action-mark').map(mark => mark.text())).toEqual(['1A', '2A', '3↑打左一'])
  await group('回合切换').get('[aria-label="下一回合"]').trigger('click')
  expect(tableRows()).toEqual(['0', '1'])
  expect(wrapper.findAll('tr.battle-row-current').map(row => row.attributes('data-battle-row'))).toEqual(['1'])
  expect(panel.get('#battle-action-detail').attributes('aria-label')).toBe('编辑第2回合')
  expect(group('动作目标').findAll('button')).toHaveLength(5)
})

it('敌方改名后，目标图例与录入面板同步更新', async () => {
  const { draft, wrapper, button } = setup()
  await button('敌方设置').trigger('click')
  await wrapper.get('[aria-label="敌方2名称（左一）"]').setValue('小怪')
  expect(draft.targets[1]).toBe('小怪')
  expect(wrapper.get('.battle-tab-targets').text()).toContain('小怪')
  expect(wrapper.find('#battle-action-detail button[aria-label="小怪"]').exists()).toBe(true)
  await button('完成').trigger('click')
  expect(wrapper.find('#battle-target-fields').exists()).toBe(false)
})

it('手机回合栏：翻回合与新增回合不重建按钮、焦点留在栏内；展开与收起通知页面切换底栏', async () => {
  vi.stubGlobal('matchMedia', vi.fn(query => ({ matches: query === '(max-width: 767px)', addEventListener: vi.fn(), removeEventListener: vi.fn() })))
  vi.stubGlobal('scrollTo', vi.fn())
  const { draft, wrapper } = setup()
  expect(wrapper.find('.battle-round-dock').exists()).toBe(false)
  await wrapper.get('[aria-label="编辑第1回合1号位动作"]').trigger('click')
  expect(wrapper.emitted('recording')).toEqual([[true]])
  const dock = wrapper.get('.battle-round-dock')
  const [prev, , next] = dock.findAll('button')
  expect(prev.attributes('disabled')).toBeDefined()
  next.element.focus()
  await next.trigger('click')
  await wrapper.vm.$nextTick()
  expect(draft.rounds).toHaveLength(2)
  expect(dock.get('.battle-round-dock-title b').text()).toBe('第 2 回合')
  expect(wrapper.get('h3').text()).toBe('第 2 回合')
  expect(document.activeElement).toBe(next.element)
  next.element.focus()
  await prev.trigger('click')
  await wrapper.vm.$nextTick()
  expect(wrapper.get('h3').text()).toBe('第 1 回合')
  expect(next.attributes('aria-label')).toBe('下一回合')
  await dock.get('.battle-round-dock-close').trigger('click')
  expect(wrapper.find('.battle-round-dock').exists()).toBe(false)
  expect(wrapper.emitted('recording').at(-1)).toEqual([false])
  wrapper.unmount()
})

it('有备注的回合在行下显示备注带，点按打开该回合编辑；无备注不占行', async () => {
  const { draft, wrapper } = setup()
  draft.rounds.push({ actions: [], remark: '' })
  draft.rounds[1].remark = '控血到一半'
  await wrapper.vm.$nextTick()
  expect(wrapper.findAll('tr.battle-remark-row')).toHaveLength(1)
  await wrapper.get('[aria-label="第2回合备注：控血到一半，点按编辑"]').trigger('click')
  expect(wrapper.get('h3').text()).toBe('第 2 回合')
  expect(wrapper.get('textarea[aria-label="第2回合备注"]').element.value).toBe('控血到一半')
})

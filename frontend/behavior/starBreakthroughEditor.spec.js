import { afterEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import StarBreakthroughEditor from '../src/components/operator/StarBreakthroughEditor.vue'
import PlannerSelect from '../src/components/operator/PlannerSelect.vue'
import { patchCurrentStarState } from '../src/api/starState.js'

vi.mock('../src/api/starState.js', () => ({ patchCurrentStarState: vi.fn() }))
afterEach(() => vi.clearAllMocks())
const state = { account_id: 'a', generation: 1, revision: 3, inventory: [
  { instance_id: 'stone', kind: 'main', name: '测试星石', quality: 'orange', level: 20, breakthrough_stage: null },
], plan_targets: {}, experience: {}, bag: {} }
const props = () => ({ accountId: 'a', state: structuredClone(state), loadout: { main1: 'stone' } })

it('选择节点状态立即以 CAS 保存，成功向宿主发布新档案', async () => {
  patchCurrentStarState.mockResolvedValue({ state: { ...state, revision: 4 } })
  const wrapper = mount(StarBreakthroughEditor, { props: props() })
  const select = wrapper.getComponent(PlannerSelect)
  expect(select.props('modelValue')).toBe('')
  expect(select.props('manualCommit')).toBe(true)
  expect(select.findAll('[role="option"]').map(option => option.text())).toEqual(['已突破', '未突破'])
  expect(wrapper.find('select').exists()).toBe(false)
  expect(patchCurrentStarState).not.toHaveBeenCalled()
  select.vm.$emit('update:modelValue', 2)
  await flushPromises()
  expect(patchCurrentStarState).toHaveBeenCalledWith('a', expect.objectContaining({ expected_generation: 1, expected_revision: 3,
    inventory: [expect.objectContaining({ instance_id: 'stone', breakthrough_stage: 2 })] }))
  expect(wrapper.emitted('saved')[0][0].revision).toBe(4)
  expect(state.inventory[0].breakthrough_stage).toBe(null)
})

it('冲突不覆盖档案，换账号后迟到响应不能发给新账号', async () => {
  patchCurrentStarState.mockRejectedValueOnce({ status: 409 })
  const wrapper = mount(StarBreakthroughEditor, { props: props() })
  wrapper.getComponent(PlannerSelect).vm.$emit('update:modelValue', 1)
  await flushPromises()
  expect(wrapper.text()).toContain('星石档案已变化')
  expect(wrapper.emitted('saved')).toBeUndefined()
  let finish
  patchCurrentStarState.mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
  await wrapper.get('button.btn').trigger('click')
  await wrapper.setProps({ accountId: 'b', state: { ...state, account_id: 'b' } })
  finish({ state: { ...state, revision: 4 } }); await flushPromises()
  expect(wrapper.emitted('saved')).toBeUndefined()
  expect(wrapper.getComponent(PlannerSelect).props('modelValue')).toBe('')
})

it('只为已装配且能在本级突破的星石显示控件，普通或满级槽位不占用空间', async () => {
  const rows = [
    { instance_id: 'gate', quality: 'orange', level: 20, name: '天府' },
    { instance_id: 'green-gate', quality: 'green', level: 30, name: '天机' },
    { instance_id: 'ordinary', quality: 'orange', level: 21, name: '武曲' },
    { instance_id: 'capped', quality: 'white', level: 30, name: '文曲' },
    { instance_id: 'overcap', quality: 'white', level: 40, name: '文昌' },
    { instance_id: 'spare', quality: 'orange', level: 10, name: '紫微' },
  ]
  const loadout = { main1: 'gate', main2: 'ordinary', main3: 'green-gate', support1: 'capped', support2: 'overcap' }
  const wrapper = mount(StarBreakthroughEditor, { props: { ...props(), state: { ...state, inventory: rows }, loadout } })
  const fields = wrapper.findAll('.breakthrough-field')
  expect(fields.map(field => field.get('.breakthrough-stone').text())).toEqual(['天府', '天机'])
  expect(fields.map(field => field.get('.breakthrough-level').text())).toEqual(['20级', '30级'])
  expect(fields.map(field => field.attributes('data-quality'))).toEqual(['orange', 'green'])
  expect(fields[1].get('[role="combobox"]').attributes('aria-label')).toBe('天机 30级，绿色星石突破状态')
  await wrapper.setProps({ loadout: { ...loadout, main1: null, main3: null } })
  expect(wrapper.find('section').exists()).toBe(false)
  expect(patchCurrentStarState).not.toHaveBeenCalled()
})

it('可更正已有突破状态，宿主接收同次保存的回执后成功提示仍可见', async () => {
  const before = { ...state, inventory: [{ ...state.inventory[0], breakthrough_stage: 2 }] }
  const saved = { ...state, revision: 4, inventory: [{ ...state.inventory[0], breakthrough_stage: 1 }] }
  patchCurrentStarState.mockResolvedValue({ state: saved })
  const wrapper = mount(StarBreakthroughEditor, { props: { ...props(), state: before } })
  wrapper.getComponent(PlannerSelect).vm.$emit('update:modelValue', 1)
  await flushPromises()
  expect(patchCurrentStarState.mock.calls[0][1].inventory[0].breakthrough_stage).toBe(1)
  await wrapper.setProps({ state: wrapper.emitted('saved')[0][0] })
  expect(wrapper.get('[role="status"]').text()).toBe('星石突破已保存')
  await wrapper.setProps({ state: { ...saved, revision: 5 } })
  expect(wrapper.find('[role="status"]').exists()).toBe(false)
})

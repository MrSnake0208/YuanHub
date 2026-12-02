import { expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import StarLoadoutEditor from '../src/components/operator/StarLoadoutEditor.vue'

const stone = (id, name, level, stage, quality = 'orange') => ({
  instance_id: id, kind: 'main', name, level, quality, breakthrough_stage: stage,
})

it.each([false, true])('快速和完整装配仅标注已破的本级关口，保留佩戴信息与选择和卸下操作 (inline=%s)', async inline => {
  const wrapper = mount(StarLoadoutEditor, {
    props: {
      inline, targetOperator: { id: 'target' }, operatorDisplayNameMap: { owner: '孙权' },
      draftLoadouts: { owner: { main1: 'after' } },
      inventoryEntries: [
        stone('after', '天府', 20, 2), stone('before', '武曲', 20, 1), stone('unknown', '七杀', 20, null),
        stone('ordinary', '太阳', 21, 2), stone('max', '紫微', 30, 2, 'white'), stone('invalid', '贪狼', 20, 3),
      ],
    },
    global: { stubs: { PlannerSelect: true, StarPresetManager: true } },
  })
  const candidates = wrapper.findAll('button.star-candidate')
  expect(candidates).toHaveLength(6)
  const marked = candidates.filter(card => card.find('.star-candidate-breakthrough').exists())
  expect(marked).toHaveLength(1)
  expect(marked[0].get('.star-candidate-owner').text()).toContain('孙权')
  expect(marked[0].get('.star-breakthrough-text').text()).toBe('已突破')
  expect(marked[0].get('.star-breakthrough-tick').attributes('aria-hidden')).toBe('true')
  expect(wrapper.findAll('.star-slot-group').map(group => group.findAll('.star-slot-pick').length)).toEqual([3, 3])
  const unassigned = wrapper.findAll('.star-loadout-slot.is-unequipped')
  expect(unassigned).toHaveLength(6)
  expect(wrapper.find('.star-loadout-slot.empty').exists()).toBe(false)
  for (const slot of unassigned) {
    expect(slot.text()).toBe('')
    expect(slot.get('.star-slot-add').attributes('aria-hidden')).toBe('true')
    expect(slot.get('.star-slot-pick').attributes('aria-label')).toMatch(/^选择[主辅]星[1-3]，未装配$/)
  }
  const thirdMain = wrapper.get('[aria-label="选择主星3，未装配"]')
  await thirdMain.trigger('click')
  expect(thirdMain.attributes('aria-pressed')).toBe('true')
  expect(thirdMain.element.closest('.star-loadout-slot').textContent.trim()).toBe('')
  await marked[0].trigger('click')
  const equipped = wrapper.emitted('update:draftLoadouts').at(-1)[0]
  expect(equipped.target.main3).toBe('after')
  await wrapper.setProps({ draftLoadouts: equipped })
  const filled = wrapper.get('.star-loadout-slot:not(.is-unequipped)')
  expect(filled.get('.star-slot-label').text()).toBe('主星3')
  expect(filled.get('.star-slot-value').text()).toBe('天府')
  expect(filled.get('.star-slot-level').text()).toBe('Lv20')
  expect(filled.find('.star-slot-add').exists()).toBe(false)
  await wrapper.get('[aria-label="卸下主星3"]').trigger('click')
  expect(wrapper.emitted('update:draftLoadouts').at(-1)[0].target.main3).toBe(null)
})

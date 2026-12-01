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
    global: { stubs: { SoftSelect: true, StarPresetManager: true } },
  })
  const candidates = wrapper.findAll('button.star-candidate')
  expect(candidates).toHaveLength(6)
  const marked = candidates.filter(card => card.find('.star-candidate-breakthrough').exists())
  expect(marked).toHaveLength(1)
  expect(marked[0].get('.star-candidate-owner').text()).toContain('孙权')
  expect(marked[0].get('.star-breakthrough-text').text()).toBe('已突破')
  expect(marked[0].get('.star-breakthrough-tick').attributes('aria-hidden')).toBe('true')
  expect(wrapper.findAll('.star-slot-group').map(group => group.findAll('.star-slot-pick').length)).toEqual([3, 3])
  await wrapper.get('[aria-label="选择主星3，未装配"]').trigger('click')
  await marked[0].trigger('click')
  const equipped = wrapper.emitted('update:draftLoadouts').at(-1)[0]
  expect(equipped.target.main3).toBe('after')
  await wrapper.setProps({ draftLoadouts: equipped })
  await wrapper.get('[aria-label="卸下主星3"]').trigger('click')
  expect(wrapper.emitted('update:draftLoadouts').at(-1)[0].target.main3).toBe(null)
})

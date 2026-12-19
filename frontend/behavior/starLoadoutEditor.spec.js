import { expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import StarLoadoutEditor from '../src/components/operator/StarLoadoutEditor.vue'
import PlannerSelect from '../src/components/operator/PlannerSelect.vue'

const stone = (id, name, level, stage, quality = 'orange') => ({
  instance_id: id, kind: 'main', name, level, quality, breakthrough_stage: stage,
})

it.each([false, true])('快速和完整装配仅标注已破的本级关口，保留佩戴信息与选择和卸下操作 (inline=%s)', async inline => {
  const wrapper = mount(StarLoadoutEditor, {
    props: {
      inline, targetOperator: { id: 'target', subProf: 'longdun' }, operatorDisplayNameMap: { owner: '孙权' },
      draftLoadouts: { owner: { main1: 'after' } },
      inventoryEntries: [
        stone('after', '天府', 20, 2), stone('before', '武曲', 20, 1), stone('unknown', '七杀', 20, null),
        stone('ordinary', '太阳', 21, 2), stone('max', '紫微', 30, 2, 'white'), stone('invalid', '贪狼', 20, 3),
      ],
    },
    global: { stubs: { teleport: true, PlannerSelect: true, StarPresetManager: true } },
  })
  if (inline) {
    const groups = wrapper.findAll('.editor-star-group')
    expect(groups.map(group => group.findAll('.slot-hit').length)).toEqual([3, 3])
    expect(wrapper.findAll('.st-slot.is-empty .slot-add')).toHaveLength(6)
    await wrapper.get('[aria-label="选择主星3：空"]').trigger('click')
    expect(wrapper.get('.sheet-slot.active').attributes('aria-label')).toBe('主星3：空')
  }
  const candidates = wrapper.findAll(inline ? 'button.cand' : 'button.star-candidate')
  expect(candidates).toHaveLength(6)
  const marked = candidates.filter(card => card.find(inline ? '.cand-meta em' : '.star-candidate-breakthrough').exists())
  expect(marked).toHaveLength(1)
  if (inline) {
    expect(marked[0].get('.cand-meta small').text()).toContain('孙权')
    expect(marked[0].get('.cand-meta em').text()).toBe('已突破')
    await marked[0].trigger('click')
    expect(wrapper.get('[role="alertdialog"]').text()).toContain('孙权')
    expect(wrapper.emitted('update:draftLoadouts')).toBeUndefined()
    await wrapper.get('.picker-confirm-submit').trigger('click')
  } else {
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
  }
  const equipped = wrapper.emitted('update:draftLoadouts').at(-1)[0]
  expect(equipped.target.main3).toBe('after')
  await wrapper.setProps({ draftLoadouts: equipped })
  expect(equipped.owner.main1).toBeNull()
  if (inline) {
    await wrapper.get('.picker-head button').trigger('click')
    const filled = wrapper.get('[aria-label="选择主星3：天府"]')
    expect(filled.get('b').text()).toBe('天府')
    expect(filled.get('small').text()).toBe('Lv20')
    expect(filled.find('.slot-add').exists()).toBe(false)
  } else {
    const filled = wrapper.get('.star-loadout-slot:not(.is-unequipped)')
    expect(filled.get('.star-slot-label').text()).toBe('主星3')
    expect(filled.get('.star-slot-value').text()).toBe('天府')
    expect(filled.get('.star-slot-level').text()).toBe('Lv20')
    expect(filled.find('.star-slot-add').exists()).toBe(false)
  }
  await wrapper.get('[aria-label="卸下主星3"]').trigger('click')
  expect(wrapper.emitted('update:draftLoadouts').at(-1)[0].target.main3).toBe(null)
})

it.each([false, true])('resets the usage filter only when the slot group changes (inline=%s)', async inline => {
  const wrapper = mount(StarLoadoutEditor, {
    props: { inline, targetOperator: { id: 'target' }, inventoryEntries: [
      stone('main', '天府', 20, 2),
      { ...stone('support', '文曲', 20, 2), kind: 'support' },
    ] },
    global: { stubs: { teleport: true, StarPresetManager: true } },
  })
  if (inline) {
    await wrapper.get('.slot-hit').trigger('click')
    const chooseUsage = tag => wrapper.findAll('.usage button').find(button => button.text() === tag).trigger('click')
    const selected = () => wrapper.get('.usage [aria-pressed="true"]').text()
    await chooseUsage('攻击')
    await wrapper.get('[aria-label="主星2：空"]').trigger('click')
    expect(selected()).toBe('攻击')
    await wrapper.get('[aria-label="辅星1：空"]').trigger('click')
    expect(selected()).toBe('全部')
    expect(wrapper.get('.cand').text()).toContain('文曲')
    await chooseUsage('治疗')
    await wrapper.get('[aria-label="主星1：空"]').trigger('click')
    expect(selected()).toBe('全部')
    expect(wrapper.get('.cand').text()).toContain('天府')
    return
  }
  const usage = wrapper.get('.star-filter-purpose').getComponent(PlannerSelect)
  usage.vm.$emit('update:modelValue', '攻击')
  await wrapper.get('[aria-label="选择主星2，未装配"]').trigger('click')
  expect(usage.props('modelValue')).toBe('攻击')

  await wrapper.get('[data-star-kind="support"] .star-group-heading').trigger('click')
  expect(usage.props('modelValue')).toBe('')
  expect(usage.get('[role="combobox"]').text()).toBe('全部')
  expect(wrapper.get('.star-candidate').text()).toContain('文曲')

  usage.vm.$emit('update:modelValue', '治疗')
  await wrapper.get('[aria-label="选择主星1，未装配"]').trigger('click')
  expect(usage.get('[role="combobox"]').text()).toBe('全部')
  expect(wrapper.get('.star-candidate').text()).toContain('天府')
})

it.each([false, true])('closes the filter menu when its button leaves the visible area (inline=%s)', async inline => {
  let reportVisibility, visibilityObserver
  const observe = vi.fn(), disconnect = vi.fn()
  vi.stubGlobal('IntersectionObserver', class {
    constructor(callback) {
      reportVisibility = callback
      visibilityObserver = this
    }
    observe = observe
    disconnect = disconnect
  })
  const wrapper = mount(StarLoadoutEditor, {
    attachTo: document.body,
    props: { inline, targetOperator: { id: 'target' } },
    global: { stubs: { teleport: true, StarPresetManager: true } },
  })
  if (inline) {
    await wrapper.get('.slot-hit').trigger('click')
    const body = wrapper.get('.sheet-body')
    const button = wrapper.get('.picker-quality .soft-select-trigger')
    vi.spyOn(body.element, 'getBoundingClientRect').mockReturnValue({ top: 100, bottom: 400 })
    const position = vi.spyOn(button.element, 'getBoundingClientRect').mockReturnValue({ top: 90, bottom: 110, left: 0, width: 100 })
    await button.trigger('click')
    await body.trigger('scroll')
    expect(button.attributes('aria-expanded')).toBe('true')
    position.mockReturnValue({ top: 80, bottom: 100 })
    await body.trigger('scroll')
    expect(button.attributes('aria-expanded')).toBe('false')
    expect(document.activeElement).toBe(wrapper.get('.sheet-slot.active').element)
    return
  }
  const usage = wrapper.get('.star-filter-purpose').getComponent(PlannerSelect)
  const button = usage.get('[role="combobox"]')
  const menu = usage.get('[role="listbox"]')
  const hidePopover = vi.fn(() => { void menu.trigger('toggle', { newState: 'closed' }) })
  Object.defineProperty(menu.element, 'hidePopover', { value: hidePopover })
  vi.spyOn(menu.element, 'matches').mockImplementation(selector => selector === ':popover-open')

  await menu.trigger('toggle', { newState: 'open' })
  expect(observe).toHaveBeenCalledWith(button.element)
  reportVisibility([{ intersectionRatio: 0.5 }], visibilityObserver)
  expect(button.attributes('aria-expanded')).toBe('true')
  expect(hidePopover).not.toHaveBeenCalled()

  reportVisibility([{ intersectionRatio: 0 }], visibilityObserver)
  await wrapper.vm.$nextTick()
  expect(hidePopover).toHaveBeenCalledOnce()
  expect(button.attributes('aria-expanded')).toBe('false')
  expect(disconnect).toHaveBeenCalledOnce()
})

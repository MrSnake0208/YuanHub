import { expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import OperatorEditorNav from '../src/pages/operator/OperatorEditorNav.vue'

const sections = [
  { id: 'level', label: '等级' }, { id: 'huaji', label: '化极' }, { id: 'odd', label: '奇闻' },
  { id: 'stars', label: '星石' }, { id: 'discs', label: '命盘' },
]

it('导航按传入顺序关联各模块，只请求跳转、不写云端', async () => {
  const wrapper = mount(OperatorEditorNav, { props: { sections } })
  const buttons = wrapper.get('nav[aria-label="跳到模块"]').findAll('button')
  expect(buttons.map(button => button.text())).toEqual(sections.map(section => section.label))
  for (const [index, button] of buttons.entries()) {
    expect(button.attributes('aria-controls')).toBe('operator-editor-' + sections[index].id)
    await button.trigger('click')
  }
  expect(wrapper.emitted('jump')).toEqual(sections.map(section => [section.id]))
  expect(fetch).not.toHaveBeenCalled()
})

it('模块按钮可独立聚焦，移动焦点不跳转，激活时只跳到当前模块', async () => {
  const wrapper = mount(OperatorEditorNav, { props: { sections }, attachTo: document.body })
  for (const button of wrapper.findAll('button')) {
    expect(button.element.tabIndex).toBe(0)
    expect(button.attributes('type')).toBe('button')
    button.element.focus()
    expect(document.activeElement).toBe(button.element)
  }
  expect(wrapper.emitted('jump')).toBeUndefined()
  document.activeElement.click()
  expect(wrapper.emitted('jump')).toEqual([['discs']])
  expect(fetch).not.toHaveBeenCalled()
})

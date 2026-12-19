import { afterEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import AppDialog from '../src/components/AppDialog.vue'
import PoolEditor from '../src/pages/recruitment/PoolEditor.vue'
import { dialog } from '../src/utils/dialog.js'
import { deferred, recruitmentCatalog, recruitmentEvent, recruitmentFixture } from '../test-support/recruitment.js'

const render = (props, teleport = true) => mount(PoolEditor, { attachTo: document.body, props: {
  open: true, pool: recruitmentFixture().pools[0], recordsRevision: 3,
  records: [{ ...recruitmentEvent('old', 17), agent_snapshot: { agent_id: 'a', name: '甲' } }],
  canRecord: true, catalog: recruitmentCatalog().pools, agents: [{ id: 'a', name: '甲' }], ...props,
}, global: { stubs: { Teleport: teleport } } })
const button = (wrapper, text) => wrapper.findAll('button').find(item => item.text() === text)
async function attemptClose(wrapper, via) {
  if (via === 'escape') document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
  else if (via === 'mask') {
    const mask = wrapper.get('.modal-mask')
    for (const type of ['pointerdown', 'pointerup', 'click']) mask.element.dispatchEvent(new MouseEvent(type, { bubbles: true, detail: 1 }))
  } else await wrapper.get('.close-button').trigger('click')
  await flushPromises()
}
afterEach(() => dialog._cancel())

it.each(['button', 'escape'])('%s关闭保底无效时确认，取消保留输入，确认只关闭而不写入', async via => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(false)
  const wrapper = render()
  await wrapper.get('.remaining-field input').setValue('41')
  await attemptClose(wrapper, via)
  expect(confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger', confirmText: '放弃并关闭', cancelText: '继续编辑' }))
  expect(wrapper.emitted('close')).toBeUndefined()
  expect(wrapper.get('.remaining-field input').element.value).toBe('41')
  confirm.mockResolvedValue(true)
  await attemptClose(wrapper, via)
  expect(wrapper.emitted('close')).toHaveLength(1)
  expect(wrapper.emitted('save')).toBeUndefined()
})

it('点击遮罩时，未修改可直接关闭，保底无效则先确认', async () => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValueOnce(false)
  const wrapper = render()
  await attemptClose(wrapper, 'mask')
  expect(confirm).not.toHaveBeenCalled()
  expect(wrapper.emitted('close')).toHaveLength(1)
  await wrapper.get('.remaining-field input').setValue('41')
  await attemptClose(wrapper, 'mask')
  expect(confirm).toHaveBeenCalledWith(expect.objectContaining({ cancelText: '继续编辑' }))
  expect(wrapper.emitted('close')).toHaveLength(1)
  expect(wrapper.get('.remaining-field input').element.value).toBe('41')
})

it('真实确认弹窗默认聚焦继续编辑，Esc只取消确认并保留卡池草稿', async () => {
  const wrapper = render()
  const confirmation = mount(AppDialog, { attachTo: document.body, global: { stubs: { Teleport: true } } })
  await wrapper.get('.remaining-field input').setValue('41')
  await attemptClose(wrapper, 'button')
  expect(confirmation.get('.dialog-foot').text()).toContain('放弃并关闭')
  expect(document.activeElement).toBe(confirmation.get('.dlg-btn.ghost').element)
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
  await flushPromises()
  expect(confirmation.find('.dialog').exists()).toBe(false)
  expect(wrapper.emitted('close')).toBeUndefined()
  expect(wrapper.get('.remaining-field input').element.value).toBe('41')
  await attemptClose(wrapper, 'button')
  await confirmation.get('.dlg-btn.primary').trigger('click')
  await flushPromises()
  expect(wrapper.emitted('close')).toHaveLength(1)
})

it.each(['initial', 'mode', 'view-record', 'empty-search', 'reverted'])('%s没有实际修改时直接关闭', async action => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(false)
  const wrapper = render()
  if (action === 'mode') await button(wrapper, '已垫').trigger('click')
  if (action === 'view-record') await wrapper.get('.gacha-record .record-detail').trigger('click')
  if (action === 'empty-search') await wrapper.get('.add-record').trigger('click')
  if (action === 'reverted') {
    await wrapper.get('.remaining-field input').setValue('33')
    await wrapper.get('.remaining-field input').setValue('40')
  }
  expect(wrapper.vm.hasDraft()).toBe(false)
  await attemptClose(wrapper, 'button')
  expect(confirm).not.toHaveBeenCalled()
  expect(wrapper.emitted('close')).toHaveLength(1)
})

it.each(['new-record', 'edited-record', 'deleted-record', 'invalid-record'])('%s草稿或未完成输入受到关闭保护', async action => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(false)
  const choose = vi.spyOn(dialog, 'choose').mockResolvedValue({ value: 'continue' })
  const wrapper = render()
  if (action === 'new-record') {
    await wrapper.get('.add-record').trigger('click')
    await wrapper.get('.agent-choice[data-agent-id="a"]').trigger('click')
  } else {
    await wrapper.get('.gacha-record .record-detail').trigger('click')
    if (action === 'deleted-record') {
      confirm.mockResolvedValueOnce(true)
      await button(wrapper, '删除记录').trigger('click')
      await flushPromises()
      const { data } = wrapper.emitted('save')[0][0]
      expect(data.deleted_event_ids).toEqual(['old'])
      await wrapper.setProps({ saveReceipt: { ...data, revision: 4 } })
    }
    else await wrapper.get('.pull-count-field input').setValue(action === 'invalid-record' ? '1.5' : '20')
  }
  expect(wrapper.vm.hasDraft()).toBe(true)
  await attemptClose(wrapper, 'button')
  if (action === 'new-record' || action === 'edited-record') {
    expect(choose).toHaveBeenCalledOnce()
    expect(choose.mock.calls[0][0].choices.map(choice => choice.value)).toEqual(['record', 'discard', 'continue'])
  } else expect(confirm).toHaveBeenCalledWith(expect.objectContaining({ confirmText: '放弃并关闭' }))
  expect(wrapper.vm.hasDraft()).toBe(true)
  expect(wrapper.emitted('close')).toBeUndefined()
  expect(wrapper.emitted('save')?.length ?? 0).toBe(action === 'deleted-record' ? 1 : 0)
})

it.each(['reopen', 'switch-pool', 'unmount', 'busy'])('确认不重复打开，%s后旧确认不关闭当前卡池', async change => {
  const answer = deferred()
  const confirm = vi.spyOn(dialog, 'confirm').mockReturnValue(answer.promise)
  const wrapper = render()
  await wrapper.get('.remaining-field input').setValue('41')
  await attemptClose(wrapper, 'button')
  await attemptClose(wrapper, 'button')
  await attemptClose(wrapper, 'mask')
  expect(confirm).toHaveBeenCalledTimes(1)
  if (change === 'reopen') {
    await wrapper.setProps({ open: false })
    await wrapper.setProps({ open: true, pool: { ...recruitmentFixture().pools[0], progress: 12 } })
  }
  if (change === 'switch-pool') await wrapper.setProps({ pool: { ...recruitmentFixture().pools[0], pool_id: 'other-pool' } })
  if (change === 'unmount') wrapper.unmount()
  if (change === 'busy') await wrapper.setProps({ busy: true })
  answer.resolve(true)
  await flushPromises()
  expect(wrapper.emitted('close')).toBeUndefined()
  if (change === 'reopen') {
    expect(wrapper.get('.remaining-field input').element.value).toBe('28')
    await attemptClose(wrapper, 'button')
    expect(wrapper.emitted('close')).toHaveLength(1)
  }
})

it('关闭时先保存合法保底，读回核对完成且没有新修改时自动关闭', async () => {
  const confirm = vi.spyOn(dialog, 'confirm').mockResolvedValue(false)
  const wrapper = render({ records: [], onSave: () => wrapper.setProps({ busy: true }) })
  await wrapper.get('.remaining-field input').setValue('33')
  await attemptClose(wrapper, 'button')
  expect(wrapper.emitted('close')).toBeUndefined()
  expect(wrapper.get('.close-button').element.disabled).toBe(true)
  const { data, requestId } = wrapper.emitted('save')[0][0]
  expect(data.remaining_pulls).toBe(33)
  await wrapper.setProps({ busy: false, pool: { ...recruitmentFixture().pools[0], progress: 7 }, recordsRevision: 4, saveReceipt: { ...data, revision: 4, requestId } })
  expect(wrapper.get('.progress-card').classes()).toContain('is-saved')
  expect(wrapper.vm.hasDraft()).toBe(false)
  expect(confirm).not.toHaveBeenCalled()
  expect(wrapper.emitted('close')).toHaveLength(1)
})

it('焦点恢复：关闭只由模态焦点栈返回原卡池，禁止隐式页面滚动', async () => {
  const opener = document.createElement('button')
  document.body.append(opener)
  opener.focus()
  const focus = vi.spyOn(opener, 'focus')
  const wrapper = render({ open: false })
  await wrapper.setProps({ open: true })
  await flushPromises()
  await wrapper.setProps({ open: false })
  await flushPromises()
  expect(document.activeElement).toBe(opener)
  expect(focus).toHaveBeenCalledTimes(1)
  expect(focus).toHaveBeenCalledWith({ preventScroll: true })
})

it('焦点恢复：嵌套确认Esc仅关闭顶层，返回卡池按钮时不滚动', async ({ onTestFinished }) => {
  // jsdom 缺少 inert 属性时，Vue 会把 false 写成仍会阻止焦点恢复的 inert="false"。
  if (!('inert' in HTMLElement.prototype)) {
    Object.defineProperty(HTMLElement.prototype, 'inert', {
      configurable: true,
      get() { return this.hasAttribute('inert') },
      set(value) { this.toggleAttribute('inert', value) },
    })
    onTestFinished(() => { delete HTMLElement.prototype.inert })
  }
  const mounted = render({}, false)
  const wrapper = new DOMWrapper(document.body)
  const confirmation = mount(AppDialog, { attachTo: document.body, global: { stubs: { Teleport: true } } })
  await wrapper.get('.remaining-field input').setValue('41')
  await flushPromises()
  const opener = wrapper.get('.close-button').element
  opener.focus()
  const focus = vi.spyOn(opener, 'focus')
  await attemptClose(wrapper, 'button')
  document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
  await flushPromises()
  expect(document.activeElement).toBe(opener)
  expect(focus).toHaveBeenLastCalledWith({ preventScroll: true })
  expect(mounted.emitted('close')).toBeUndefined()
  expect(confirmation.find('.dialog').exists()).toBe(false)
})

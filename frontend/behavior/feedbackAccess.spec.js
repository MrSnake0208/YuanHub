import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, mount, flushPromises } from '@vue/test-utils'
import FeedbackAccess from '../src/pages/feedback/admin.vue'
import { searchFeedbackAccessUsers } from '../src/api/user.js'
import { createFeedbackCategory, getFeedbackAccess, listFeedbackAccessGrants, renameFeedbackCategory, reorderFeedbackCategories, setFeedbackCategoryHidden, updateFeedbackAccessGrant } from '../src/api/feedback.js'
import { dialog } from '../src/utils/dialog.js'

const router = vi.hoisted(() => ({ replace: vi.fn(), push: vi.fn() }))
vi.mock('vue-router', () => ({ useRouter: () => router }))
vi.mock('../src/store/auth.js', () => ({ auth: {
  userInfo: { id: 'root' }, adminAccess: { permissions: ['admin:feedback_access:manage'], manageAreas: [] }
} }))
vi.mock('../src/store/feedbackUnread.js', () => ({ feedbackUnreadState: { count: 0 } }))
vi.mock('../src/api/feedback.js', () => ({
  listFeedbackAccessGrants: vi.fn(), getFeedbackAccess: vi.fn(), updateFeedbackAccessGrant: vi.fn(), deleteFeedbackAccessGrant: vi.fn(),
  createFeedbackCategory: vi.fn(), renameFeedbackCategory: vi.fn(), reorderFeedbackCategories: vi.fn(), setFeedbackCategoryHidden: vi.fn()
}))
vi.mock('../src/api/user.js', () => ({ searchFeedbackAccessUsers: vi.fn() }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
const render = () => mount(FeedbackAccess, {
  attachTo: document.body, global: { stubs: { IslandSidebar: true, RouterLink: true } }
})
const user = id => ({ id, userName: `测试用户 ${id}`, email: `${id}@example.com`, activated: true })
const newGrant = '[aria-label="新增授权"]'
const editManager = '[aria-label="编辑 测试管理员 的反馈授权"]'
const body = () => new DOMWrapper(document.body)
const editor = () => body().get('[role="dialog"]')
const saveButton = () => editor().get('button[form="adm-feedback-grant-form"]')
function group(name) {
  const fieldset = editor().findAll('fieldset').find(item => item.get('legend').text() === name)
  expect(fieldset, name).toBeDefined()
  return fieldset
}
async function switchView(wrapper, name) {
  const tab = wrapper.get('[aria-label="反馈授权视图"]').findAll('button').find(button => button.text() === name)
  await tab.trigger('click')
  expect(tab.attributes('aria-pressed')).toBe('true')
}
async function chooseMember() {
  searchFeedbackAccessUsers.mockResolvedValueOnce([user('member')])
  await search('member')
  await editor().get('.adm-feedback-candidate').trigger('click')
}

function deferred() {
  let resolve
  return { promise: new Promise(done => { resolve = done }), resolve: value => resolve(value) }
}
async function search(query) {
  await editor().get('input[name="feedback-access-user"]').setValue(query)
  await vi.advanceTimersByTimeAsync(250); await flushPromises()
}
beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  router.replace.mockReset()
  getFeedbackAccess.mockReset().mockResolvedValue({ available_categories: [{ key: 'OPERATOR', label: '密探养成' }] })
  listFeedbackAccessGrants.mockReset().mockResolvedValue([])
  searchFeedbackAccessUsers.mockReset().mockResolvedValue([])
  updateFeedbackAccessGrant.mockReset().mockResolvedValue({})
  createFeedbackCategory.mockReset().mockResolvedValue({ key: 'CUSTOM_TEST', label: '新板块' })
  renameFeedbackCategory.mockReset().mockResolvedValue({ key: 'OPERATOR', label: '密探' })
  setFeedbackCategoryHidden.mockReset().mockResolvedValue({})
  reorderFeedbackCategories.mockReset()
  dialog.confirm.mockReset()
})

it('负责人编辑只显示本分类的处理和通知，不提供整条删除和负责人设置', async () => {
  getFeedbackAccess.mockResolvedValue({
    super_admin: false, owner_areas: ['YUANASSIST'],
    category_catalog: [{ key: 'YUANASSIST', label: 'YuanAssist' }, { key: 'STAR', label: '星石' }]
  })
  listFeedbackAccessGrants.mockResolvedValue([{
    user_id: 'member', user_name: '成员', operator_areas: ['YUANASSIST'], feedback_roles: ['OPERATOR'],
    notification_areas: [], revision: 'version-1', editable: true
  }])
  dialog.confirm.mockResolvedValue(true)
  const wrapper = render(); await flushPromises()
  expect(wrapper.find('[title="删除反馈授权"]').exists()).toBe(false)
  await wrapper.get('[aria-label="编辑 成员 的反馈授权"]').trigger('click')
  const groups = editor().findAll('fieldset')
  expect(groups.map(group => group.get('legend').text())).toEqual(['可处理反馈的板块', '接收新反馈通知'])
  expect(groups.flatMap(group => group.findAll('input').map(input => input.element.value))).toEqual(['YUANASSIST', 'YUANASSIST'])
  await groups[1].get('input').setValue(true)
  await saveButton().trigger('click'); await flushPromises()
  expect(updateFeedbackAccessGrant).toHaveBeenCalledWith('member', expect.objectContaining({
    scopeAreas: ['YUANASSIST'], expectedRevision: 'version-1', notificationAreas: ['YUANASSIST'], operatorAreas: ['YUANASSIST']
  }))
  wrapper.unmount()
})

const orderedCategories = () => [
  { key: 'OPERATOR', label: '密探养成', hidden: false },
  { key: 'CUSTOM_HIDDEN', label: '隐藏板块', hidden: true },
  { key: 'CALENDAR', label: '活动日历', hidden: false }
]
const categoryNames = wrapper => wrapper.findAll('.adm-feedback-categories tbody tr td:first-child strong').map(item => item.text())

it('上移下移保存完整目录顺序含隐藏项，首尾禁用，重载保序', async () => {
  let catalog = orderedCategories()
  getFeedbackAccess.mockImplementation(async () => ({ category_catalog: catalog }))
  reorderFeedbackCategories.mockImplementation(async keys => {
    catalog = keys.map(key => catalog.find(area => area.key === key))
    return catalog
  })
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  expect(wrapper.get('[aria-label="上移 密探养成"]').attributes('disabled')).toBeDefined()
  expect(wrapper.get('[aria-label="下移 活动日历"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="下移 密探养成"]').trigger('click'); await flushPromises()
  expect(wrapper.get('.adm-feedback-categories tbody tr:first-child td:first-child .adm-badge').text()).toBe('已隐藏')
  expect(reorderFeedbackCategories).toHaveBeenLastCalledWith(
    ['CUSTOM_HIDDEN', 'OPERATOR', 'CALENDAR'], ['OPERATOR', 'CUSTOM_HIDDEN', 'CALENDAR']
  )
  expect(categoryNames(wrapper)).toEqual(['隐藏板块', '密探养成', '活动日历'])
  await wrapper.get('[aria-label="上移 活动日历"]').trigger('click'); await flushPromises()
  expect(reorderFeedbackCategories).toHaveBeenLastCalledWith(
    ['CUSTOM_HIDDEN', 'CALENDAR', 'OPERATOR'], ['CUSTOM_HIDDEN', 'OPERATOR', 'CALENDAR']
  )
  wrapper.unmount()
  const reloaded = render(); await flushPromises()
  await switchView(reloaded, '反馈板块')
  expect(categoryNames(reloaded)).toEqual(['隐藏板块', '活动日历', '密探养成'])
  expect(reloaded.get('.adm-feedback-categories tbody tr:first-child .adm-badge').text()).toBe('已隐藏')
  await switchView(reloaded, '用户授权')
  await reloaded.get(newGrant).trigger('click')
  await chooseMember()
  expect(group('可处理反馈的板块').findAll('label').map(label => label.text())).toEqual(['活动日历', '密探养成'])
  reloaded.unmount()
})

it('排序保存中禁用重复操作，失败保留原顺序并可重试', async () => {
  getFeedbackAccess.mockResolvedValue({ category_catalog: orderedCategories() })
  let reject
  reorderFeedbackCategories.mockReturnValue(new Promise((_, fail) => { reject = fail }))
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  const original = categoryNames(wrapper)
  await wrapper.get('[aria-label="下移 密探养成"]').trigger('click')
  expect(wrapper.get('[role="status"]').text()).toContain('正在保存板块')
  expect(wrapper.get('.adm-feedback-categories').findAll('button').every(button => button.attributes('disabled') !== undefined)).toBe(true)
  await wrapper.get('[aria-label="上移 活动日历"]').trigger('click')
  expect(reorderFeedbackCategories).toHaveBeenCalledTimes(1)
  expect(categoryNames(wrapper)).toEqual(original)
  reject(Object.assign(new Error('反馈板块顺序已更新，请刷新后重试'), { status: 409 })); await flushPromises()
  expect(categoryNames(wrapper)).toEqual(original)
  expect(wrapper.get('[role="alert"]').text()).toContain('请刷新后重试')
  expect(wrapper.get('[aria-label="下移 密探养成"]').attributes('disabled')).toBeUndefined()
  reorderFeedbackCategories.mockResolvedValue([orderedCategories()[1], orderedCategories()[0], orderedCategories()[2]])
  await wrapper.get('[aria-label="下移 密探养成"]').trigger('click'); await flushPromises()
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  expect(categoryNames(wrapper)[0]).toContain('隐藏板块')
  wrapper.unmount()
})

it('排序无权限时走原403页面并保留当前顺序', async () => {
  getFeedbackAccess.mockResolvedValue({ category_catalog: orderedCategories() })
  reorderFeedbackCategories.mockRejectedValue(Object.assign(new Error('权限不足'), { status: 403 }))
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  const original = categoryNames(wrapper)
  await wrapper.get('[aria-label="下移 密探养成"]').trigger('click'); await flushPromises()
  expect(router.replace).toHaveBeenCalledWith({ path: '/forbidden', query: { from: '/feedback/admin' } })
  expect(categoryNames(wrapper)).toEqual(original)
  wrapper.unmount()
})

it('改名期间禁止排序，离开页面后的排序响应不继续请求目录', async () => {
  getFeedbackAccess.mockResolvedValue({ category_catalog: orderedCategories() })
  const pending = deferred()
  reorderFeedbackCategories.mockReturnValue(pending.promise)
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  await wrapper.get('[aria-label="重命名 密探养成"]').trigger('click')
  expect(wrapper.get('[aria-label="上移 活动日历"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="上移 活动日历"]').trigger('click')
  expect(reorderFeedbackCategories).not.toHaveBeenCalled()
  await wrapper.get('[aria-label="取消改名"]').trigger('click')
  await wrapper.get('[aria-label="下移 密探养成"]').trigger('click')
  const reads = getFeedbackAccess.mock.calls.length
  wrapper.unmount()
  pending.resolve(orderedCategories().reverse()); await flushPromises()
  expect(getFeedbackAccess).toHaveBeenCalledTimes(reads)
  expect(reorderFeedbackCategories).toHaveBeenCalledTimes(1)
})

it('超级管理员新增和改名板块后重新读取目录', async () => {
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  await wrapper.get('#new-feedback-category').setValue('新板块')
  getFeedbackAccess.mockResolvedValue({ available_categories: [
    { key: 'OPERATOR', label: '密探养成' }, { key: 'CUSTOM_TEST', label: '新板块' }
  ] })
  await wrapper.get('#feedback-category-create').trigger('submit'); await flushPromises()
  expect(createFeedbackCategory).toHaveBeenCalledWith('新板块')
  expect(wrapper.get('.adm-feedback-categories').text()).toContain('新板块')

  await wrapper.get('[aria-label="重命名 新板块"]').trigger('click')
  await wrapper.get('[aria-label="修改 新板块 名称"]').setValue('新名称')
  getFeedbackAccess.mockResolvedValue({ available_categories: [
    { key: 'OPERATOR', label: '密探养成' }, { key: 'CUSTOM_TEST', label: '新名称' }
  ] })
  await wrapper.get('[aria-label="保存板块名称"]').trigger('click'); await flushPromises()
  expect(renameFeedbackCategory).toHaveBeenCalledWith('CUSTOM_TEST', '新名称')
  expect(wrapper.get('.adm-feedback-categories').text()).toContain('新名称')
  wrapper.unmount()
})

it('权限任务身份明确，新增授权位于用户授权工作区', async () => {
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('main h1').text()).toBe('反馈授权')
  expect(wrapper.get('[aria-label="用户授权列表"]').exists()).toBe(true)
  expect(wrapper.findAll(newGrant)).toHaveLength(1)
  expect(wrapper.get('header').get(newGrant).text()).toBe('新增授权')
  await switchView(wrapper, '反馈板块')
  expect(wrapper.find(newGrant).exists()).toBe(false)
  wrapper.unmount()
})

it('a slower old user search cannot replace the latest candidates', async () => {
  const old = deferred()
  searchFeedbackAccessUsers.mockImplementation(({ q }) => q === 'first' ? old.promise : Promise.resolve([user('second')]))
  const wrapper = render(); await flushPromises()
  await wrapper.get(newGrant).trigger('click')
  await search('first'); await search('second')
  old.resolve([user('first')]); await flushPromises()
  expect(editor().get('.adm-feedback-candidate').text()).toContain('second')
  expect(editor().get('.adm-feedback-candidate').text()).not.toContain('first')
})

it('岗位和旧授权均展示后端提供的同一板块目录', async () => {
  getFeedbackAccess.mockResolvedValue({ available_categories: [
    { key: 'STAR', label: '星石' }, { key: 'MAAYUAN', label: '麻圆' }
  ] })
  const wrapper = render(); await flushPromises()
  await wrapper.get(newGrant).trigger('click')
  await chooseMember()
  const groups = editor().findAll('fieldset')
  expect(groups.map(field => field.get('legend').text())).toEqual([
    '反馈岗位', '可处理反馈的板块', '担任负责人', '接收新反馈通知', '兼容管理授权（旧接口）'
  ])
  for (const field of groups.slice(1)) {
    expect(field.findAll('input').map(input => input.element.value)).toEqual(['STAR', 'MAAYUAN'])
    expect(field.text()).toContain('星石')
    expect(field.text()).toContain('麻圆')
  }
  wrapper.unmount()
})

it('岗位与兼容权限分开预览，折叠后保存不丢旧授权', async () => {
  listFeedbackAccessGrants.mockResolvedValue([{
    userId: 'manager', userName: '测试管理员', feedbackRoles: ['OPERATOR'], operatorAreas: ['OPERATOR'],
    developerAreas: [], receiveAreas: ['OPERATOR'], manageAreas: ['OPERATOR']
  }])
  dialog.confirm.mockResolvedValue(true)
  const wrapper = render(); await flushPromises()
  await wrapper.get(editManager).trigger('click')
  expect(editor().get('details').attributes('open')).toBeUndefined()
  expect(editor().get('form > .adm-feedback-help').text()).toContain('运营：密探养成')
  expect(editor().get('details p').text()).toContain('不会授予运营岗')
  await group('担任负责人').get('input').setValue(true)
  await saveButton().trigger('click'); await flushPromises()
  expect(updateFeedbackAccessGrant).toHaveBeenCalledWith('manager', expect.objectContaining({
    feedbackRoles: ['OPERATOR'], operatorAreas: ['OPERATOR'], notificationAreas: ['OPERATOR'], manageAreas: ['OPERATOR'], ownerAreas: ['OPERATOR']
  }))
  wrapper.unmount()
})

it('权限弹窗的原生折叠入口参与焦点顺序，Esc 归还焦点', async () => {
  const wrapper = render(); await flushPromises()
  const opener = wrapper.get(newGrant).element
  opener.focus()
  await wrapper.get(newGrant).trigger('click'); await flushPromises()
  await chooseMember()
  const panel = editor().element
  expect(panel.contains(document.activeElement)).toBe(true)
  const summary = editor().get('details summary').element
  const close = editor().get('[aria-label="关闭"]').element
  close.focus()
  close.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true }))
  expect(document.activeElement).toBe(summary)
  // 有修改后底部才有可聚焦的保存按钮，summary 不再位于焦点环末尾。
  await group('担任负责人').get('input').setValue(true)
  expect(saveButton().element.disabled).toBe(false)
  summary.focus()
  const tab = new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true })
  summary.dispatchEvent(tab)
  expect(tab.defaultPrevented).toBe(false)
  dialog.confirm.mockResolvedValueOnce(true)
  summary.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
  await flushPromises()
  expect(body().find('[role="dialog"]').exists()).toBe(false)
  expect(document.activeElement).toBe(opener)
  wrapper.unmount()
})

it('closing and reopening the editor invalidates a previous in-flight candidate search', async () => {
  const pending = deferred()
  searchFeedbackAccessUsers.mockReturnValue(pending.promise)
  const wrapper = render(); await flushPromises()
  await wrapper.get(newGrant).trigger('click')
  await search('first')
  await editor().get('[aria-label="关闭"]').trigger('click')
  await wrapper.get(newGrant).trigger('click')
  pending.resolve([user('first')]); await flushPromises()
  expect(editor().find('.adm-feedback-candidate').exists()).toBe(false)
})

it('confirmation freezes the reviewed permission grant and prevents duplicate saves', async () => {
  const pending = deferred()
  dialog.confirm.mockReturnValue(pending.promise)
  listFeedbackAccessGrants.mockResolvedValue([{ userId: 'manager', userName: '测试管理员', receiveAreas: ['OPERATOR'], manageAreas: [] }])
  const wrapper = render(); await flushPromises()
  await wrapper.get(editManager).trigger('click')
  await group('担任负责人').get('input').setValue(true)
  await saveButton().trigger('click'); await flushPromises()
  expect(saveButton().attributes('disabled')).toBeDefined()
  expect(group('反馈岗位').attributes('disabled')).toBeDefined()
  await saveButton().trigger('click')
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  expect(dialog.confirm.mock.calls[0][0].message).toContain('担任负责人：密探养成')
  pending.resolve(true); await flushPromises()
  expect(updateFeedbackAccessGrant).toHaveBeenCalledExactlyOnceWith('manager', expect.objectContaining({ ownerAreas: ['OPERATOR'], notificationAreas: ['OPERATOR'], manageAreas: [] }))
})

it('leaving the page before confirmation resolves cannot save a grant later', async () => {
  const pending = deferred()
  dialog.confirm.mockReturnValue(pending.promise)
  listFeedbackAccessGrants.mockResolvedValue([{ userId: 'manager', userName: '测试管理员', receiveAreas: [], manageAreas: [] }])
  const wrapper = render(); await flushPromises()
  await wrapper.get(editManager).trigger('click')
  await group('担任负责人').get('input').setValue(true)
  await saveButton().trigger('click'); await flushPromises()
  wrapper.unmount()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  pending.resolve(true); await flushPromises()
  expect(updateFeedbackAccessGrant).not.toHaveBeenCalled()
})


it('隐藏全部板块后仍可恢复，授权选择不显示隐藏项且保存保留既有授权', async () => {
  const visible = { key: 'OPERATOR', label: '密探养成', hidden: false }
  const hidden = { ...visible, hidden: true }
  listFeedbackAccessGrants.mockResolvedValue([{
    userId: 'manager', userName: '测试管理员', feedbackRoles: ['OPERATOR'],
    operatorAreas: ['OPERATOR'], receiveAreas: ['OPERATOR'], manageAreas: ['OPERATOR'], ownerAreas: ['OPERATOR']
  }])
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  getFeedbackAccess.mockResolvedValue({ available_categories: [], category_catalog: [hidden] })
  dialog.confirm.mockResolvedValue(true)
  await wrapper.get('[aria-label="隐藏 密探养成"]').trigger('click'); await flushPromises()
  expect(setFeedbackCategoryHidden).toHaveBeenCalledWith('OPERATOR', true)
  expect(wrapper.get('.adm-feedback-categories').text()).toContain('已隐藏')
  expect(wrapper.find('[role="alert"]').exists()).toBe(false)

  await switchView(wrapper, '用户授权')
  await wrapper.get(editManager).trigger('click')
  for (const name of ['可处理反馈的板块', '接收新反馈通知', '兼容管理授权（旧接口）']) {
    expect(group(name).findAll('input')).toHaveLength(0)
  }
  const ownership = group('担任负责人').get('input[value="OPERATOR"]')
  expect(ownership.element.checked).toBe(true)
  await ownership.setValue(false)
  expect(editor().get('form > .adm-feedback-help').text()).toContain('密探养成')
  await saveButton().trigger('click'); await flushPromises()
  expect(updateFeedbackAccessGrant).toHaveBeenCalledWith('manager', expect.objectContaining({
    operatorAreas: ['OPERATOR'], notificationAreas: ['OPERATOR'], manageAreas: ['OPERATOR'], ownerAreas: []
  }))

  getFeedbackAccess.mockResolvedValue({ available_categories: [visible], category_catalog: [visible] })
  await switchView(wrapper, '反馈板块')
  await wrapper.get('[aria-label="恢复显示 密探养成"]').trigger('click'); await flushPromises()
  expect(setFeedbackCategoryHidden).toHaveBeenLastCalledWith('OPERATOR', false)
  expect(wrapper.get('.adm-feedback-categories').text()).not.toContain('已隐藏')
  await switchView(wrapper, '用户授权')
  await wrapper.get(newGrant).trigger('click')
  await chooseMember()
  expect(group('可处理反馈的板块').text()).toContain('密探养成')
  wrapper.unmount()
})

it('隐藏请求处理中禁止重复提交，失败保留原状态并提示', async () => {
  const pending = deferred()
  dialog.confirm.mockResolvedValue(true)
  setFeedbackCategoryHidden.mockReturnValue(pending.promise)
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  await wrapper.get('[aria-label="隐藏 密探养成"]').trigger('click')
  expect(wrapper.get('[aria-label="隐藏 密探养成"]').attributes('disabled')).toBeDefined()
  await wrapper.get('[aria-label="隐藏 密探养成"]').trigger('click')
  expect(setFeedbackCategoryHidden).toHaveBeenCalledTimes(1)
  pending.resolve(Promise.reject(new Error('目录已更新，请刷新'))); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('目录已更新')
  expect(wrapper.find('[aria-label="恢复显示 密探养成"]').exists()).toBe(false)
  wrapper.unmount()
})

it('统一板块目录显示迁移后的板块，保存保留已有授权', async () => {
  getFeedbackAccess.mockResolvedValue({ category_catalog: [
    { key: 'OPERATOR', label: '板块 A' }, { key: 'CUSTOM_A', label: '板块 B' }
  ] })
  listFeedbackAccessGrants.mockResolvedValue([{ userId: 'manager', userName: '测试管理员', feedbackRoles: ['OPERATOR'], operatorAreas: ['OPERATOR', 'CUSTOM_A'], developerAreas: [], receiveAreas: [], manageAreas: [] }])
  dialog.confirm.mockResolvedValue(true)
  const wrapper = render(); await flushPromises()
  await switchView(wrapper, '反馈板块')
  expect(categoryNames(wrapper)).toEqual(['板块 A', '板块 B'])
  await switchView(wrapper, '用户授权')
  await wrapper.get(editManager).trigger('click')
  expect(group('可处理反馈的板块').text()).toContain('板块 A')
  await group('担任负责人').get('input[value="CUSTOM_A"]').setValue(true)
  await saveButton().trigger('click'); await flushPromises()
  expect(updateFeedbackAccessGrant).toHaveBeenCalledWith('manager', expect.objectContaining({ operatorAreas: ['OPERATOR', 'CUSTOM_A'] }))
  wrapper.unmount()
})

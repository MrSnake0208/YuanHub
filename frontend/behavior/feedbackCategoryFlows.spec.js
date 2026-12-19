import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, mount, flushPromises, RouterLinkStub } from '@vue/test-utils'
import { createRouter, createMemoryHistory, RouterView } from 'vue-router'
import ManagedFeedback from '../src/pages/feedback/manage.vue'
import MyFeedback from '../src/pages/feedback/index.vue'
import * as api from '../src/api/feedback.js'
import { markFeedbackNotificationsRead } from '../src/api/notifications.js'
import { NOTIFICATION_RECEIVED_EVENT } from '../src/store/notificationRealtime.js'
import { notificationUnreadState, refreshNotificationUnreadDetails, removeNotificationUnreadItems } from '../src/store/notificationUnread.js'
import { dialog } from '../src/utils/dialog.js'
import { installViewport } from '../test-support/viewport.js'

vi.mock('../src/api/feedback.js', () => ({
  getFeedback: vi.fn(), getManagedFeedback: vi.fn(), getFeedbackAccess: vi.fn(),
  listMyFeedback: vi.fn(), listManagedFeedback: vi.fn(), listWorkflowFeedback: vi.fn(), getFeedbackQueueCounts: vi.fn(),
  getMyFeedbackUnreadProducts: vi.fn(),
  listFeedbackWorkflowEvents: vi.fn(), listFeedbackVersionOptions: vi.fn(),
  createFeedback: vi.fn(), appendMyFeedbackMessage: vi.fn(), appendManagedFeedbackMessage: vi.fn(),
  updateMyFeedbackStatus: vi.fn(), updateManagedFeedbackStatus: vi.fn(), downloadFeedbackAttachment: vi.fn(),
  changeFeedbackWorkArea: vi.fn(),
  mergeFeedback: vi.fn()
}))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn(), prompt: vi.fn(), choose: vi.fn() } }))
vi.mock('../src/api/notifications.js', async importOriginal => ({
  ...await importOriginal(),
  markFeedbackNotificationsRead: vi.fn()
}))
vi.mock('../src/api/helpArticles.js', () => ({ listHelpArticles: vi.fn(async () => []) }))
vi.mock('../src/store/auth.js', () => ({ auth: { userInfo: { id: 'manager' }, adminAccess: { superAdmin: false } } }))
vi.mock('../src/store/feedbackUnread.js', () => ({
  feedbackUnreadState: { ids: [], count: 0 },
  subscribeFeedbackUnread: () => () => {}, refreshFeedbackUnread: vi.fn(), markAllManagedFeedbackRead: vi.fn()
}))
vi.mock('../src/store/notificationUnread.js', () => ({
  notificationUnreadState: { feedbackRefIds: [], unreadNotifications: [] }, subscribeNotificationUnread: () => () => {},
  refreshNotificationUnreadDetails: vi.fn(), removeNotificationUnreadItems: vi.fn()
}))
const categories = [
  { key: 'CUSTOM_0', label: '板块 A' }, { key: 'CUSTOM_1', label: '板块 B' },
  { key: 'MAAYUAN', label: '麻圆' }, { key: 'YUANASSIST', label: 'YuanAssist' }
]
const access = () => ({ available_categories: categories, operator_areas: ['CUSTOM_0', 'CUSTOM_1'] })
const ticket = (id, category = 'CUSTOM_0') => ({
  id, type: 'BUG', category, workArea: category, content: `反馈内容 ${id}`, status: 'OPEN',
  viewerIsReporter: true, viewerCanManage: true, workflowStage: 'PROCESSING', messages: [], quota: { canAppend: true }
})
const deferred = () => { let resolve; const promise = new Promise(done => { resolve = done }); return { promise, resolve } }
async function render(path, { realDialog = false } = {}) {
  const router = createRouter({ history: createMemoryHistory(), routes: [
    { path: '/', name: 'today', component: { template: '<main />' } },
    { path: '/feedback/manage', name: 'feedback-manage', component: ManagedFeedback }, { path: '/feedback', name: 'feedback-center', component: MyFeedback }
  ] })
  await router.push(path)
  await router.isReady()
  const wrapper = mount(RouterView, {
    attachTo: realDialog ? document.body : undefined,
    global: { plugins: [router], stubs: { IslandSidebar: true, teleport: !realDialog, RouterLink: RouterLinkStub } }
  })
  await flushPromises()
  return { wrapper, router }
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  api.getFeedbackAccess.mockResolvedValue(access())
  api.listWorkflowFeedback.mockImplementation(async () => ({ items: [ticket('ticket-a')], total: 1 }))
  api.listMyFeedback.mockReset().mockResolvedValue({ items: [], total: 0 })
  api.getMyFeedbackUnreadProducts.mockResolvedValue([])
  api.getFeedbackQueueCounts.mockResolvedValue({ PENDING: 1 })
  api.getManagedFeedback.mockImplementation(async id => ticket(id))
  api.getFeedback.mockReset().mockImplementation(async id => ticket(id))
  api.createFeedback.mockReset()
  notificationUnreadState.feedbackRefIds = []
  notificationUnreadState.unreadNotifications = []
  refreshNotificationUnreadDetails.mockResolvedValue([])
  markFeedbackNotificationsRead.mockResolvedValue([])
  dialog.confirm.mockResolvedValue(false)
})

it('管理列表只提供本人有权处理的板块', async () => {
  api.getFeedbackAccess.mockResolvedValue({ ...access(), operator_areas: ['CUSTOM_0'] })
  const { wrapper } = await render('/feedback/manage')
  expect(wrapper.get('.fw-rows').text()).toContain('反馈内容 ticket-a')
  expect(wrapper.findAll('select[aria-label="负责板块"] option').some(option => option.element.value === 'CUSTOM_1')).toBe(false)
  wrapper.unmount()
})

it('查询晚到不会覆盖新队列的列表和统计', async () => {
  const { wrapper } = await render('/feedback/manage')
  const oldList = deferred(), oldCounts = deferred()
  api.listWorkflowFeedback.mockImplementationOnce(() => oldList.promise)
  api.getFeedbackQueueCounts.mockImplementationOnce(() => oldCounts.promise)
  await wrapper.get('form[role="search"]').trigger('submit')
  api.listWorkflowFeedback.mockResolvedValueOnce({ items: [ticket('ticket-b', 'CUSTOM_1')], total: 1 })
  await wrapper.findAll('.feedback-work-queues button').find(button => button.text().includes('跟进中')).trigger('click')
  await flushPromises()
  expect(wrapper.get('.fw-rows').text()).toContain('反馈内容 ticket-b')
  oldList.resolve({ items: [ticket('ticket-a')], total: 99 })
  oldCounts.resolve({ PENDING: 99 })
  await flushPromises()
  expect(wrapper.get('.fw-rows').text()).toContain('反馈内容 ticket-b')
  expect(wrapper.get('.fw-rows').text()).not.toContain('反馈内容 ticket-a')
  expect(wrapper.get('.feedback-work-queues').text()).not.toContain('99')
  wrapper.unmount()
})

it('拒绝离开时保留回复草稿，确认后打开另一工单且不发送旧草稿', async () => {
  const { wrapper, router } = await render('/feedback/manage?id=ticket-a')
  await wrapper.get('.fw-composer textarea').setValue('A 的回复草稿')
  await router.push('/feedback/manage?id=ticket-b'); await flushPromises()
  expect(router.currentRoute.value.query.id).toBe('ticket-a')
  expect(wrapper.get('.fw-composer textarea').element.value).toBe('A 的回复草稿')
  dialog.confirm.mockResolvedValue(true)
  await router.push('/feedback/manage?id=ticket-b'); await flushPromises()
  expect(router.currentRoute.value.query.id).toBe('ticket-b')
  expect(wrapper.get('.fw-composer textarea').element.value).toBe('')
  expect(api.appendManagedFeedbackMessage).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('新建反馈入口可选择板块，失败保留内容和板块供重试', async () => {
  const { wrapper } = await render('/feedback?new=1')
  await wrapper.get('.feedback-modal select').setValue('CUSTOM_0')
  await wrapper.get('.feedback-modal textarea').setValue('需要保留的问题描述')
  api.createFeedback.mockRejectedValueOnce(new Error('连接失败')).mockResolvedValueOnce(ticket('ticket-a'))
  await wrapper.get('.feedback-modal form').trigger('submit'); await flushPromises()
  expect(wrapper.get('.feedback-modal textarea').element.value).toBe('需要保留的问题描述')
  expect(wrapper.get('.feedback-modal select').element.value).toBe('CUSTOM_0')
  expect(wrapper.get('.feedback-modal').text()).toContain('连接失败')
  await wrapper.get('.feedback-modal form').trigger('submit'); await flushPromises()
  expect(api.createFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ category: 'CUSTOM_0', content: '需要保留的问题描述' }))
  expect(wrapper.find('.feedback-modal').exists()).toBe(false)
  wrapper.unmount()
})

it('YuanHub 新建可选其他本站板块，且不会默认选中分类', async () => {
  const { wrapper } = await render('/feedback?product=yuanhub&new=1')
  const category = wrapper.get('.feedback-modal select')
  expect(category.element.value).toBe('')
  expect(category.findAll('option').map(option => option.element.value)).toEqual(['', 'CUSTOM_0', 'CUSTOM_1'])
  await category.setValue('CUSTOM_1')
  await wrapper.get('.feedback-modal textarea').setValue('板块 B 的问题')
  api.createFeedback.mockResolvedValueOnce(ticket('ticket-b', 'CUSTOM_1'))
  api.getFeedback.mockResolvedValueOnce(ticket('ticket-b', 'CUSTOM_1'))
  await wrapper.get('.feedback-modal form').trigger('submit'); await flushPromises()
  expect(api.createFeedback).toHaveBeenCalledWith(expect.objectContaining({ category: 'CUSTOM_1' }))
  wrapper.unmount()
})

it('产品直达、搜索、状态和分页使用同一产品，切页签后旧请求不能覆盖新列表', async () => {
  installViewport(390)
  api.listMyFeedback.mockImplementation(async ({ product }) => product === 'maayuan'
    ? { items: [ticket('maa', 'MAAYUAN')], total: 21 }
    : { items: [ticket('hub')], total: 1 })
  const { wrapper, router } = await render('/feedback?product=maayuan')
  expect(wrapper.get('#feedback-tab-maayuan').attributes('aria-selected')).toBe('true')
  expect(wrapper.get('.feedback-product-strip a[href="https://maayuan.com"]').attributes('target')).toBe('_blank')
  expect(wrapper.find('select[aria-label="按相关功能筛选"]').exists()).toBe(false)
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'maayuan', page: 1 }))
  const search = wrapper.get('form[role="search"]')
  expect(search.get('input').attributes('placeholder')).toContain('MaaYuan')
  await search.get('input').setValue('识别')
  await search.trigger('submit'); await flushPromises()
  await wrapper.findAll('[aria-label="工单状态"] button').find(button => button.text() === '处理中').trigger('click'); await flushPromises()
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'maayuan', q: '识别', status: 'OPEN', page: 1 }))
  const oldPage = deferred()
  api.listMyFeedback.mockReturnValueOnce(oldPage.promise)
  await wrapper.get('[aria-label="下一页"]').trigger('click'); await flushPromises()
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'maayuan', q: '识别', status: 'OPEN', page: 2 }))
  await wrapper.get('#feedback-tab-yuanhub').trigger('click'); await flushPromises()
  expect(router.currentRoute.value.query.product).toBe('yuanhub')
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'yuanhub', q: undefined, status: undefined, page: 1 }))
  const filter = wrapper.get('select[aria-label="按相关功能筛选"]')
  await filter.setValue('CUSTOM_1'); await flushPromises()
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'yuanhub', category: 'CUSTOM_1', page: 1 }))
  oldPage.resolve({ items: [ticket('stale-maa', 'MAAYUAN')], total: 21 }); await flushPromises()
  expect(wrapper.find('[data-ticket-id="hub"]').exists()).toBe(true)
  expect(wrapper.find('[data-ticket-id="stale-maa"]').exists()).toBe(false)
  wrapper.unmount()
})

it.each([
  ['yuanassist', 'YuanAssist', 'YUANASSIST'],
  ['maayuan', 'MaaYuan', 'MAAYUAN']
])('%s 从该产品空态新建时不选分类，按该产品提交', async (product, label, category) => {
  const created = { ...ticket('new-ticket', category), product }
  api.createFeedback.mockResolvedValueOnce(created)
  api.getFeedback.mockResolvedValueOnce(created)
  const { wrapper } = await render(`/feedback?product=${product}`, { realDialog: true })
  const empty = wrapper.get('.feedback-product-empty')
  expect(empty.get('h2').text()).toBe(`还没有 ${label} 的反馈`)
  await empty.get('button').trigger('click')
  const ui = new DOMWrapper(document.body)
  const form = ui.get('.feedback-modal')
  expect(form.get('h2').text()).toBe(`反馈 ${label}`)
  expect(form.find('select').exists()).toBe(false)
  await form.get('textarea').setValue('客户端遇到的问题')
  expect(form.get('button[type="submit"]').element.disabled).toBe(false)
  await form.get('form').trigger('submit'); await flushPromises()
  expect(api.createFeedback).toHaveBeenCalledWith(expect.objectContaining({ category, content: '客户端遇到的问题', publicConsent: false }))
  expect(ui.find('.feedback-modal').exists()).toBe(false)
  wrapper.unmount()
})

it('空查询恢复上次页签，显式 product 参数优先', async () => {
  const initial = await render('/feedback')
  expect(initial.wrapper.get('#feedback-tab-yuanhub').attributes('aria-selected')).toBe('true')
  await initial.wrapper.get('#feedback-tab-yuanassist').trigger('click'); await flushPromises()
  expect(initial.router.currentRoute.value.query.product).toBe('yuanassist')
  initial.wrapper.unmount()

  const { wrapper, router } = await render('/feedback')
  expect(router.currentRoute.value.query.product).toBeUndefined()
  expect(wrapper.get('#feedback-tab-yuanassist').attributes('aria-selected')).toBe('true')
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'yuanassist' }))
  await router.push('/feedback?product=maayuan'); await flushPromises()
  expect(wrapper.get('#feedback-tab-maayuan').attributes('aria-selected')).toBe('true')
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'maayuan' }))
  wrapper.unmount()
})

it('未读红点不依赖当前页；通知深链切到工单产品并展示新回复', async () => {
  installViewport(390)
  const notification = { id: 'notice', refType: 'FEEDBACK', refId: 'assist-off-page', kind: 'FEEDBACK_REPLY', createdAt: '2026-12-08T01:01:00Z' }
  const hubStatus = { id: 'hub-status', refType: 'FEEDBACK', refId: 'hub', kind: 'FEEDBACK_STATUS_UPDATED' }
  const detail = {
    ...ticket(notification.refId, 'YUANASSIST'), product: 'yuanassist',
    messages: [{ id: 'reply', isAdmin: true, senderKind: 'ADMIN', content: '新的回复', images: [], files: [], createdAt: '2026-12-08T01:00:00Z' }]
  }
  api.listMyFeedback.mockResolvedValue({ items: [ticket('hub')], total: 1 })
  api.getMyFeedbackUnreadProducts.mockResolvedValue(['yuanassist'])
  notificationUnreadState.feedbackRefIds = [hubStatus.refId, notification.refId]
  notificationUnreadState.unreadNotifications = [hubStatus, notification]
  const { wrapper, router } = await render('/feedback?product=yuanhub')
  expect(wrapper.get('#feedback-tab-yuanassist').find('.feedback-product-dot').exists()).toBe(true)
  expect(wrapper.findAll('.feedback-product-dot')).toHaveLength(1)
  expect(wrapper.get('[data-ticket-id="hub"] .fw-row-unread').exists()).toBe(true)
  expect(wrapper.get('[data-ticket-id="hub"] .fw-row-state').text()).toBe('有新更新')
  expect(api.getMyFeedbackUnreadProducts).toHaveBeenCalledWith('manager')

  api.listMyFeedback.mockResolvedValue({ items: [ticket('assist-visible', 'YUANASSIST')], total: 1 })
  api.getFeedback.mockResolvedValueOnce(detail)
  refreshNotificationUnreadDetails.mockResolvedValue([hubStatus, notification])
  markFeedbackNotificationsRead.mockResolvedValue([notification])
  await router.push(`/feedback?id=${notification.refId}`); await flushPromises()
  expect(wrapper.get('#feedback-tab-yuanassist').attributes('aria-selected')).toBe('true')
  expect(api.listMyFeedback).toHaveBeenLastCalledWith(expect.objectContaining({ product: 'yuanassist', page: 1 }))
  const panel = wrapper.get('.fw-detail[role="dialog"]')
  expect(panel.get('.fw-new-divider').text()).toBe('新消息')
  expect(panel.text()).toContain('新的回复')
  expect(wrapper.find(`[data-ticket-id="${notification.refId}"]`).exists()).toBe(false)
  expect(markFeedbackNotificationsRead).toHaveBeenCalledExactlyOnceWith(notification.refId, [hubStatus, notification])
  expect(removeNotificationUnreadItems).toHaveBeenCalledWith([notification.id])

  api.getMyFeedbackUnreadProducts.mockResolvedValue([])
  const listReads = api.listMyFeedback.mock.calls.length
  window.dispatchEvent(new Event(NOTIFICATION_RECEIVED_EVENT)); await flushPromises()
  expect(wrapper.find('.feedback-product-dot').exists()).toBe(false)
  expect(api.listMyFeedback).toHaveBeenCalledTimes(listReads)
  wrapper.unmount()
})

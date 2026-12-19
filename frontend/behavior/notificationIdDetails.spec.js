import { expect, it, vi } from 'vitest'
import { mount, flushPromises, RouterLinkStub } from '@vue/test-utils'
import NotificationsPage from '../src/pages/notifications/index.vue'
import { listNotifications, normalizeNotification } from '../src/api/notifications.js'
import { auth } from '../src/store/auth.js'

const push = vi.hoisted(() => vi.fn())
vi.mock('vue-router', () => ({ useRouter: () => ({ push }) }))
vi.mock('../src/store/auth.js', () => ({ auth: { accessToken: 'session', userInfo: { id: 'reader' }, adminAccess: null } }))
vi.mock('../src/api/notifications.js', async importOriginal => ({ ...await importOriginal(), listNotifications: vi.fn() }))

it('交接通知直接呈现交接双方、反馈摘要和说明并保留详情入口', async () => {
  const previousAccess = auth.adminAccess
  auth.adminAccess = { superAdmin: false, operatorAreas: ['STAR'] }
  const title = '小王转交了「签到问题」（小王 → 小李）'
  const body = '反馈摘要：连续签到后奖励未到账\n交接说明：请核查奖励发放逻辑'
  listNotifications.mockResolvedValue({ notifications: [normalizeNotification({ id: 'notice-assign', title, body, refType: 'FEEDBACK', refId: 'rpt_1', kind: 'FEEDBACK_ASSIGNED', readAt: '2026-09-30T00:00:00Z' })], total: 1, unreadCount: 0 })
  const wrapper = mount(NotificationsPage, { global: { stubs: { RouterLink: RouterLinkStub, IslandSidebar: true, SiteFooter: true } } })
  try {
    await flushPromises()
    expect(wrapper.get('.ntf-title-link').text()).toBe(title)
    expect(wrapper.get('.ntf-latest').text()).toBe(body.replace('\n', ' '))
    expect(wrapper.get('.ntf-title-link').attributes('href')).toBe('/feedback/manage?id=rpt_1')
  } finally {
    wrapper.unmount()
    auth.adminAccess = previousAccess
  }
})

it('个人通知隐藏关联工单内部编号，展开聚合动态不会触发导航', async () => {
  listNotifications.mockResolvedValue({ notifications: [normalizeNotification({ id: 'notice-1', title: '有新回复', feedbackSummary: '签到问题', eventCount: 2,
    events: [
      { kind: 'FEEDBACK_REPLY', summary: '请查看反馈', createdAt: '2026-09-27T00:00:00Z' },
      { kind: 'FEEDBACK_REPLY', summary: '正在核查', createdAt: '2026-09-26T00:00:00Z' },
    ], refType: 'FEEDBACK', refId: 'ticket-internal-1', kind: 'FEEDBACK_REPLY', readAt: '2026-09-27T00:00:00Z', createdAt: '2026-09-27T00:00:00Z' })], total: 1, unreadCount: 0 })
  const wrapper = mount(NotificationsPage, { global: { stubs: { RouterLink: RouterLinkStub, IslandSidebar: true, SiteFooter: true } } })
  await flushPromises()
  const details = wrapper.get('.ntf-card [aria-expanded]')
  expect(details.attributes('aria-expanded')).toBe('false')
  expect(wrapper.get('.ntf-title-link').text()).toBe('签到问题')
  expect(wrapper.get('.ntf-latest').text()).toContain('请查看反馈')
  expect(wrapper.get('.ntf-card').text()).not.toContain('ticket-internal-1')
  await details.trigger('click')
  expect(details.attributes('aria-expanded')).toBe('true')
  expect(wrapper.get('.ntf-timeline').text()).toContain('正在核查')
  expect(wrapper.get('.ntf-card').text()).not.toContain('ticket-internal-1')
  expect(push).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('运营可以从历史程序通知打开后台工单详情', async () => {
  push.mockClear()
  const previousAccess = auth.adminAccess
  auth.adminAccess = { superAdmin: false, operatorAreas: ['STAR'] }
  listNotifications.mockResolvedValue({ notifications: [normalizeNotification({ id: 'notice-dev', title: '反馈转程序处理', body: '请处理', refType: 'FEEDBACK', refId: 'rpt_1', kind: 'FEEDBACK_DEV_HANDOFF', readAt: '2026-09-28T00:00:00Z', createdAt: '2026-09-28T00:00:00Z' })], total: 1, unreadCount: 0 })
  const wrapper = mount(NotificationsPage, { global: { stubs: { RouterLink: RouterLinkStub, IslandSidebar: true, SiteFooter: true } } })
  try {
    await flushPromises()
    const link = wrapper.get('.ntf-title-link')
    expect(wrapper.get('.ntf-id-btn code').text()).toBe('rpt_1')
    expect(link.element.tagName).toBe('A')
    expect(link.attributes('href')).toBe('/feedback/manage?id=rpt_1')
    link.element.addEventListener('click', event => {
      expect(event.defaultPrevented).toBe(false)
      event.preventDefault()
    }, { once: true })
    await link.trigger('click', { metaKey: true })
    expect(push).not.toHaveBeenCalled()
    await link.trigger('click')
    expect(push).toHaveBeenCalledExactlyOnceWith('/feedback/manage?id=rpt_1')
  } finally {
    wrapper.unmount()
    auth.adminAccess = previousAccess
  }
})

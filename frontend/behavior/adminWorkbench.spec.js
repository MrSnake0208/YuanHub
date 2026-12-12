import { beforeEach, expect, it, vi } from 'vitest'
import { mount, RouterLinkStub } from '@vue/test-utils'
import Workbench from '../src/pages/admin/index.vue'
import { auth } from '../src/store/auth.js'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ adminAccess: null, adminAccessLoaded: false, adminAccessLoading: false, adminAccessError: '' }) }
})

const render = () => mount(Workbench, { global: { stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: RouterLinkStub } } })
beforeEach(() => Object.assign(auth, { accessToken: 'fixture', userInfo: { id: 'workbench-user' }, adminAccess: null, adminAccessLoaded: false, adminAccessLoading: false, adminAccessError: '' }))

it('管理工作台作为独立页面聚合授权工具，不再将个人中心作为父级', () => {
  Object.assign(auth, { adminAccessLoaded: true, adminAccess: { permissions: ['recruitment_catalog:write', 'admin:audit:read'], operatorAreas: ['UI'] } })
  const wrapper = render()
  expect(wrapper.find('header .adm-crumb').exists()).toBe(false)
  expect(wrapper.findAll('section[aria-labelledby] h2')).toHaveLength(3)
  expect(wrapper.findAllComponents(RouterLinkStub).map(link => link.props('to'))).toEqual(['/feedback/manage', '/maayuan-diagnostics', '/recruitment/admin', '/admin/audit'])
  wrapper.unmount()
})

it('管理员从反馈工作区进入反馈处理和权限配置', () => {
  Object.assign(auth, { adminAccessLoaded: true, adminAccess: { permissions: ['admin:feedback_access:manage'], operatorAreas: ['OPERATOR'] } })
  const wrapper = render()
  expect(wrapper.findAllComponents(RouterLinkStub).map(link => link.props('to'))).toEqual(['/feedback/manage', '/maayuan-diagnostics', '/feedback/admin'])
  wrapper.unmount()
})

it.each([
  ['尚未读取', {}, 'status'],
  ['刷新中', { adminAccessLoaded: true, adminAccessLoading: true }, 'status'],
  ['读取失败', { adminAccessLoaded: true, adminAccessError: '合成读取失败' }, 'alert'],
  ['没有权限', { adminAccessLoaded: true, adminAccess: { permissions: [] } }, 'alert'],
])('%s 时保留工作台状态，不展示工具', (_, state, role) => {
  Object.assign(auth, { adminAccess: { permissions: ['admin:audit:read'] } }, state)
  const wrapper = render()
  expect(wrapper.get(`[role="${role}"]`).text()).not.toBe('')
  expect(wrapper.findAllComponents(RouterLinkStub).map(link => link.props('to'))).toEqual(role === 'alert' ? ['/user/profile'] : [])
  if (state.adminAccessError) expect(wrapper.get('[role="alert"]').text()).toContain(state.adminAccessError)
  wrapper.unmount()
})


it('固定按钮独立于工具链接，可固定和取消且反馈状态即时更新', async () => {
  Object.assign(auth, { adminAccessLoaded: true, adminAccess: { operatorAreas: ['UI'] } })
  const wrapper = render()
  const button = wrapper.get('button[aria-pressed="false"]')
  expect(button.element.closest('a')).toBeNull()
  await button.trigger('click')
  expect(button.attributes('aria-pressed')).toBe('true')
  expect(JSON.parse(localStorage.getItem('yh_admin_nav_pins:workbench-user'))).toEqual(['feedback-manage'])
  await button.trigger('click')
  expect(button.attributes('aria-pressed')).toBe('false')
  expect(wrapper.findAllComponents(RouterLinkStub).map(link => link.props('to'))).toEqual(['/feedback/manage', '/maayuan-diagnostics'])
  wrapper.unmount()
})

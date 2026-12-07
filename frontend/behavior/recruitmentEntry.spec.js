import { beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises, RouterLinkStub } from '@vue/test-utils'
import RecruitmentPage from '../src/pages/recruitment/index.vue'
import { auth } from '../src/store/auth.js'
import { getRecruitmentAccess } from '../src/api/recruitmentAccess.js'

const personalMount = vi.hoisted(() => vi.fn())
vi.mock('../src/pages/recruitment/RecruitmentWorkspace.vue', () => ({ default: { setup() { personalMount(); return () => '真实档案工作区' } } }))
vi.mock('../src/config/features.js', async original => ({ ...(await original()), isFeatureEnabled: () => true }))
vi.mock('../src/store/auth.js', async () => ({ auth: (await import('vue')).reactive({ accessToken: '', userInfo: null }) }))
vi.mock('../src/api/recruitmentAccess.js', () => ({ getRecruitmentAccess: vi.fn() }))
const render = () => mount(RecruitmentPage, { attachTo: document.body, global: { stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: RouterLinkStub } } })
beforeEach(() => { vi.clearAllMocks(); auth.accessToken = ''; auth.userInfo = null; getRecruitmentAccess.mockResolvedValue({ canAccess: false }) })

it('招募档案保持单元素根节点，避免全站 out-in 路由过渡进入空白状态', () => {
  const wrapper = render()
  expect(wrapper.vm.$el.nodeType).toBe(Node.ELEMENT_NODE)
  expect(wrapper.find('#main-content').exists()).toBe(true)
  wrapper.unmount()
})

it('匿名访问保留登录入口，不初始化个人工作区', async () => {
  const wrapper = render(); await flushPromises()
  expect(wrapper.text()).toContain('登录后可以记录自己的抽卡')
  expect(wrapper.findComponent(RouterLinkStub).props('to')).toContain('/login?redirect=/recruitment')
  expect(personalMount).not.toHaveBeenCalled()
  expect(getRecruitmentAccess).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('登录用户直接进入工作区，不再查询独立招募授权；内测资格由路由守卫校验', async () => {
  auth.accessToken = 'synthetic'; auth.userInfo = { id: 'owner-a' }
  getRecruitmentAccess.mockResolvedValue({ canAccess: false })
  const wrapper = render(); await flushPromises()
  expect(personalMount).toHaveBeenCalledTimes(1)
  expect(wrapper.text()).toContain('真实档案工作区')
  expect(getRecruitmentAccess).not.toHaveBeenCalled()
  wrapper.unmount()
})
it('退出登录立即卸载真实工作区，不保留旧账号资料', async () => {
  auth.accessToken = 'synthetic'; auth.userInfo = { id: 'owner-a' }
  const wrapper = render(); await flushPromises()
  auth.accessToken = ''; auth.userInfo = null; await flushPromises()
  expect(wrapper.text()).not.toContain('真实档案工作区')
  expect(wrapper.findComponent(RouterLinkStub).props('to')).toContain('/login?redirect=/recruitment')
  expect(getRecruitmentAccess).not.toHaveBeenCalled()
  wrapper.unmount()
})

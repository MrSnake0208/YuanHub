import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, mount, flushPromises, RouterLinkStub } from '@vue/test-utils'
import { installViewport } from '../test-support/viewport.js'
import Audit from '../src/pages/admin/audit.vue'
import Roles from '../src/pages/admin/roles.vue'
import { listAdminAuditLogs, listAdminRoleUsers, replaceAdminRoles } from '../src/api/admin.js'
import { dialog } from '../src/utils/dialog.js'

const router = vi.hoisted(() => ({ replace: vi.fn() }))
vi.mock('vue-router', () => ({ useRouter: () => router }))
vi.mock('../src/api/admin.js', () => ({ listAdminAuditLogs: vi.fn(), listAdminRoleUsers: vi.fn(), replaceAdminRoles: vi.fn() }))
vi.mock('../src/api/user.js', () => ({ searchFeedbackAccessUsers: vi.fn(async () => []) }))
vi.mock('../src/store/auth.js', () => ({ auth: { userInfo: { id: 'current-admin' }, refreshAdminAccess: vi.fn() } }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
const render = (Component, options = {}) => mount(Component, { ...options, global: { stubs: { IslandSidebar: true, RouterLink: RouterLinkStub } } })
const binding = { userId: 'other-admin', userName: '实际角色用户', roles: ['SUPER_ADMIN'], activated: true }
beforeEach(() => {
  vi.clearAllMocks()
  installViewport(1440)
  vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  listAdminAuditLogs.mockResolvedValue({ data: [], page: 1, total: 143, hasNext: true })
  listAdminRoleUsers.mockResolvedValue([binding, { ...binding, userId: 'inactive', activated: false, roles: ['PLATFORM_ADMIN'] }])
})

it('负责人变更在审计详情显示动作、操作者、成员与前后分类', async () => {
  const base = { roles: [], manageAreas: [] }
  listAdminAuditLogs.mockResolvedValue({ data: [{
    id: 'member-change', action: 'FEEDBACK_MEMBER_ACCESS_UPDATED', actorUserId: 'lead', targetUserId: 'member',
    before: { ...base, receiveAreas: ['YUANASSIST'], operatorAreas: [] },
    after: { ...base, receiveAreas: [], operatorAreas: ['YUANASSIST'] }
  }], page: 1, total: 1 })
  const wrapper = render(Audit); await flushPromises()
  expect(wrapper.get('h2').text()).toBe('负责人更新成员授权')
  expect(wrapper.get('dl').text()).toContain('lead')
  expect(wrapper.get('dl').text()).toContain('member')
  expect(wrapper.findAll('.adm-audit-snapshot li').map(part => part.text())).toEqual(['接收：YUANASSIST', '处理分类：YUANASSIST'])
  wrapper.unmount()
})

it('板块排序审计显示动作和前后顺序', async () => {
  const snapshot = order => ({ roles: [], receiveAreas: [], manageAreas: [], feedbackCategoryOrder: order })
  listAdminAuditLogs.mockResolvedValue({ data: [{
    id: 'order-log', action: 'FEEDBACK_CATEGORY_REORDERED', actorUserId: 'root', targetResource: 'feedback_categories',
    before: snapshot(['日历', '其他']), after: snapshot(['其他', '日历'])
  }], page: 1, total: 1, hasNext: false })
  const wrapper = render(Audit); await flushPromises()
  expect(wrapper.get('.adm-audit-open').text()).toBe('调整反馈板块顺序')
  expect(wrapper.findAll('.adm-audit-snapshot li').map(line => line.text())).toEqual(['板块顺序：日历 → 其他', '板块顺序：其他 → 日历'])
  wrapper.unmount()
})

it('审计身份独立，真实页数和总量跟随列表，原翻页请求不变', async () => {
  const wrapper = render(Audit); await flushPromises()
  expect(wrapper.get('h1').text()).toBe('审计记录')
  expect(wrapper.get('.adm-crumb').text()).toBe('管理工作台')
  expect(wrapper.getComponent(RouterLinkStub).props('to')).toBe('/manage')
  expect(wrapper.get('[aria-label="刷新审计记录"]').exists()).toBe(true)
  expect(wrapper.get('.adm-context').text()).toBe('共 143 条')
  expect(wrapper.get('[aria-label="审计记录分页"] [aria-live]').text()).toBe('第 1 / 8 页')
  listAdminAuditLogs.mockResolvedValue({ data: [], page: 2, total: 143, hasNext: true })
  wrapper.get('[aria-label="审计记录列表"] [aria-busy]').element.scrollTo = vi.fn()
  await wrapper.get('[aria-label="审计记录分页"] button:last-child').trigger('click'); await flushPromises()
  expect(listAdminAuditLogs).toHaveBeenLastCalledWith({ page: 2, size: 20 })
  expect(wrapper.get('[aria-label="审计记录分页"] [aria-live]').text()).toContain('第 2 / 8 页')
  wrapper.unmount()
})

it.each([Audit, Roles])('管理读取失败和403保持原恢复/权限路径', async Component => {
  const api = Component === Audit ? listAdminAuditLogs : listAdminRoleUsers
  const path = Component === Audit ? '/admin/audit' : '/admin/roles'
  let reject
  api.mockReturnValue(new Promise((_, fail) => { reject = fail }))
  const wrapper = render(Component)
  expect(wrapper.get('h1').text()).toBe(Component === Audit ? '审计记录' : '角色管理')
  expect(wrapper.get('[role="status"]').text()).toContain('正在加载')
  expect(wrapper.find('.adm-context').exists()).toBe(false)
  reject(new Error('合成读取失败')); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('合成读取失败')
  api.mockRejectedValue(Object.assign(new Error('权限不足'), { status: 403 }))
  await wrapper.get('[role="alert"] button').trigger('click'); await flushPromises()
  expect(router.replace).toHaveBeenCalledWith({ path: '/forbidden', query: { from: path } })
  wrapper.unmount()
})

it('角色统计作为列表摘要，筛选保留总绑定与匹配数量各自含义', async () => {
  const wrapper = render(Roles); await flushPromises()
  expect(wrapper.get('h1').text()).toBe('角色管理')
  expect(wrapper.get('.adm-crumb').text()).toBe('管理工作台')
  expect(wrapper.getComponent(RouterLinkStub).props('to')).toBe('/manage')
  expect(wrapper.get('.adm-context').text().replace(/\s/g, '')).toBe('绑定2人·超级管理员1·未激活1')
  expect(wrapper.get('[aria-label="新增角色绑定"]').exists()).toBe(true)
  await wrapper.get('input[type="search"]').setValue('不存在')
  expect(wrapper.get('.adm-count').text()).toBe('0 人')
  expect(wrapper.get('.adm-context').text()).toContain('绑定 2 人')
  expect(wrapper.get('.adm-empty').text()).toContain('没有匹配')
  wrapper.unmount()
})

it('清空超级管理员仍明确提示完整替换并走原危险确认，取消不写入', async () => {
  dialog.confirm.mockResolvedValue(false)
  const wrapper = render(Roles); await flushPromises()
  await wrapper.get('[aria-label="编辑 实际角色用户 的角色"]').trigger('click')
  const panel = new DOMWrapper(document.querySelector('[role="dialog"]'))
  await panel.get('input[value="SUPER_ADMIN"]').setValue(false)
  expect(panel.get('[role="status"]').text()).toContain('替换该用户的全部角色')
  const save = panel.get('button[type="submit"]')
  expect(save.text()).toBe('移除全部角色')
  await save.trigger('click'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledWith(expect.objectContaining({ type: 'danger', message: expect.stringContaining('回收超级管理员角色') }))
  expect(replaceAdminRoles).not.toHaveBeenCalled()
  wrapper.unmount()
})


it('账房公共变更审计显示动作、资源和前后值', async () => {
  listAdminAuditLogs.mockResolvedValue({ data: [{ id: 'ledger-log', action: 'LEDGER_CATALOG_UPDATED', actorUserId: 'synthetic-editor', targetResource: 'ledger:ru:1000000',
    before: { roles: [], receiveAreas: [], manageAreas: [], ledger: { value: '旧价格=6' } },
    after: { roles: [], receiveAreas: [], manageAreas: [], ledger: { value: '新价格=7' } } }], page: 1, total: 1, hasNext: false })
  const wrapper = render(Audit); await flushPromises()
  expect(wrapper.text()).toContain('账房公共数据变更')
  expect(wrapper.text()).toContain('ledger:ru:1000000')
  expect(wrapper.text()).toContain('旧价格=6')
  expect(wrapper.text()).toContain('新价格=7')
})


it.each([390, 1440])('角色编辑在%s起步跨断点保留勾选、筛选和唯一弹窗', async width => {
  const viewport = installViewport(width)
  const wrapper = render(Roles, { attachTo: document.body }); await flushPromises()
  try {
    await wrapper.get('input[type="search"]').setValue('实际角色用户')
    await wrapper.get('[aria-label="编辑 实际角色用户 的角色"]').trigger('click'); await flushPromises()
    const modal = document.querySelector('[role="dialog"]')
    const checkbox = modal.querySelector('input[value="PLATFORM_ADMIN"]')
    checkbox.checked = true; checkbox.dispatchEvent(new Event('change', { bubbles: true })); await flushPromises()
    checkbox.focus()
    const reads = listAdminRoleUsers.mock.calls.length
    for (const nextWidth of [720, 721, 767, 768, 1080, 1081, width]) {
      viewport.resize(nextWidth); await flushPromises()
      expect(document.querySelector('[role="dialog"]')).toBe(modal)
      expect(checkbox.checked).toBe(true)
      expect(modal.querySelector('input[value="SUPER_ADMIN"]').checked).toBe(true)
      expect(document.activeElement).toBe(checkbox)
      expect(wrapper.get('input[type="search"]').element.value).toBe('实际角色用户')
      expect(document.querySelectorAll('[role="dialog"]')).toHaveLength(1)
    }
    expect(listAdminRoleUsers).toHaveBeenCalledTimes(reads)
    expect(replaceAdminRoles).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
  }
})

it.each([390, 1440])('审计在%s起步跨断点保留页码与列表区域焦点', async width => {
  const viewport = installViewport(width)
  const wrapper = render(Audit, { attachTo: document.body }); await flushPromises()
  try {
    listAdminAuditLogs.mockResolvedValue({ data: [{
      id: 'page-two-log', actorUserId: 'root', action: 'ROLE_GRANTED', targetUserId: 'member'
    }], page: 2, total: 143, hasNext: true })
    const list = wrapper.get('[aria-label="审计记录列表"]')
    list.get('[aria-busy]').element.scrollTo = vi.fn()
    await list.get('footer button:last-child').trigger('click'); await flushPromises()
    const rowButton = list.get('tbody button').element
    rowButton.focus()
    const reads = listAdminAuditLogs.mock.calls.length
    for (const nextWidth of [767, 768, 1080, 1081, width]) {
      viewport.resize(nextWidth); await flushPromises()
      expect(list.get('tbody button').element).toBe(rowButton)
      expect(document.activeElement).toBe(rowButton)
      expect(wrapper.get('[aria-label="审计记录分页"] [aria-live]').text()).toContain('第 2 / 8 页')
    }
    expect(listAdminAuditLogs).toHaveBeenCalledTimes(reads)
  } finally {
    wrapper.unmount()
  }
})

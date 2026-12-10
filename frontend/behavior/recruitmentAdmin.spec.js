import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import RecruitmentAdmin from '../src/pages/recruitment/admin.vue'
import * as api from '../src/api/recruitment.js'
import { getOperatorCatalog } from '../src/api/operator.js'
import { auth } from '../src/store/auth.js'
import { deferred } from '../test-support/recruitment.js'
import { installViewport } from '../test-support/viewport.js'

const router = vi.hoisted(() => ({ replace: vi.fn() }))
const dialogConfirm = vi.hoisted(() => vi.fn())
vi.mock('vue-router', () => ({ useRouter: () => router, onBeforeRouteLeave: vi.fn(), onBeforeRouteUpdate: vi.fn() }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: dialogConfirm } }))
vi.mock('../src/store/auth.js', async () => ({ auth: (await import('vue')).reactive({ accessToken: 'synthetic', userInfo: { id: 'admin-a' }, adminAccess: { permissions: ['recruitment_catalog:write'] } }) }))
vi.mock('../src/api/operator.js', () => ({ getOperatorCatalog: vi.fn() }))
vi.mock('../src/api/recruitment.js', () => ({ listAdminRecruitmentCatalog: vi.fn(), createAdminRecruitmentPool: vi.fn(), importAdminRecruitmentCatalog: vi.fn(), updateAdminRecruitmentPool: vi.fn() }))

const button = (wrapper, text) => wrapper.findAll('button').find(item => item.text().includes(text))
const input = (wrapper, label) => wrapper.findAll('label').find(item => item.text().startsWith(label)).get('input')
// 搜索框只有 aria-label，可见文字是占位符。
const search = wrapper => wrapper.get('[aria-label="搜索卡池"]')
const poolRow = '[aria-label="卡池目录列表"] button'
const selectPool = wrapper => wrapper.get(poolRow).trigger('click')
const poolNames = wrapper => wrapper.findAll(poolRow).map(row => row.get('.adm-catalog-title strong').text())
function render(width = 1440) {
  installViewport(width)
  return mount(RecruitmentAdmin, { attachTo: document.body, global: { stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: RouterLinkStub } } })
}
function pool() { return { pool_id: 'pool-public', game: '代号鸢', name: '新卡池', pool_type: '限时', enabled: true, revision: 2, up_agents: [{ id: 'pool-public:up:stable', name: 'UP 占位1', operator_id: null, active: true }] } }

beforeEach(() => {
  vi.clearAllMocks()
  dialogConfirm.mockResolvedValue(true)
  auth.accessToken = 'synthetic'
  auth.userInfo = { id: 'admin-a' }
  auth.adminAccess = { permissions: ['recruitment_catalog:write'] }
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [pool()] })
  getOperatorCatalog.mockResolvedValue({ operators: [{ id: 'formal-a', name: '正式绝密', rarity: 5, games: ['代号鸢'], avatar: '/formal.png' }, { id: 'ru-a', name: '如鸢绝密', rarity: 5, games: ['如鸢'] }, { id: 'r4-a', name: '机密', rarity: 4, games: ['代号鸢'] }] })
  api.createAdminRecruitmentPool.mockImplementation(async body => ({ ...body, revision: 1 }))
  api.importAdminRecruitmentCatalog.mockResolvedValue({ created_count: 2, skipped_count: 1, created_pool_ids: ['legacy-a', 'legacy-b'], skipped_pool_ids: ['pool-public'] })
  api.updateAdminRecruitmentPool.mockImplementation(async (_, body) => ({ ...body, revision: body.expected_revision + 1 }))
})

it('管理列表常驻池优先并保留其他卡池顺序，搜索仍准确且不写入目录', async () => {
  const pools = [pool(), { ...pool(), pool_id: 'ru-permanent', game: '如鸢', name: '绣衣天下', pool_type: 'permanent' },
    { ...pool(), pool_id: 'old', name: '旧池' }, { ...pool(), pool_id: 'yuan-permanent', name: '绣衣天下', pool_type: '常驻' }]
  const original = structuredClone(pools)
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools })
  const wrapper = render()
  await flushPromises()
  expect(poolNames(wrapper)).toEqual(['绣衣天下', '绣衣天下', '新卡池', '旧池'])
  await search(wrapper).setValue('旧池')
  expect(poolNames(wrapper)).toEqual(['旧池'])
  expect(pools).toEqual(original)
  expect(api.updateAdminRecruitmentPool).not.toHaveBeenCalled()
  expect(api.createAdminRecruitmentPool).not.toHaveBeenCalled()
})

it('管理员可显式开启个人心愿，重新编辑保留开关且写入受版本保护', async () => {
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [{ ...pool(), allow_custom_up: true }] })
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)
  const toggle = wrapper.findAll('label').find(label => label.text().includes('允许自选心愿 UP')).get('input[type="checkbox"]')
  expect(toggle.element.checked).toBe(true)
  await toggle.setValue(false)
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(api.updateAdminRecruitmentPool).toHaveBeenCalledWith('pool-public', expect.objectContaining({ allow_custom_up: false, expected_revision: 2 }))
})

it('普通用户直接挂载管理页也不读取或写入管理员接口', async () => {
  auth.adminAccess = { permissions: [] }
  const wrapper = render()
  await flushPromises()
  expect(wrapper.text()).toContain('需要招募卡池管理权限')
  expect(api.listAdminRecruitmentCatalog).not.toHaveBeenCalled()
  expect(api.createAdminRecruitmentPool).not.toHaveBeenCalled()
  expect(api.updateAdminRecruitmentPool).not.toHaveBeenCalled()
})

it('批量导入旧目录JSON仍只新增不存在卡池并显示结果', async () => {
  const wrapper = render()
  await flushPromises()
  const document = { catalog_revision: 'legacy', pools: [{ pool_id: 'legacy-a', game: '代号鸢', name: '旧池', up_agent_ids: [], up_agent_names: [] }] }
  await button(wrapper, '批量导入 JSON').trigger('click')
  await flushPromises()
  // 导入对话框挂在 body 上，文件输入不在页面子树里。
  const picker = new DOMWrapper(globalThis.document.body.querySelector('input[type="file"]'))
  Object.defineProperty(picker.element, 'files', { configurable: true, value: [{ text: vi.fn().mockResolvedValue(JSON.stringify(document)) }] })
  await picker.trigger('change')
  await flushPromises()
  expect(api.importAdminRecruitmentCatalog).toHaveBeenCalledWith(document)
  expect(wrapper.text()).toContain('导入完成：新增 2 个，跳过已存在 1 个')
  expect(api.listAdminRecruitmentCatalog).toHaveBeenCalledTimes(2)
})

it('新建卡池直接添加UP名额，不再经过N数量应用步骤', async () => {
  const wrapper = render()
  await flushPromises()
  await button(wrapper, '新建卡池').trigger('click')
  await input(wrapper, '卡池名称').setValue('管理员新池')
  await button(wrapper, '添加 UP 名额').trigger('click')
  await button(wrapper, '添加 UP 名额').trigger('click')

  expect(wrapper.findAll('.up-slot-card')).toHaveLength(2)
  expect(wrapper.text()).not.toContain('UP 数量 N')
  await wrapper.findAll('.up-slot-card')[0].get('select').setValue('formal-a')
  await wrapper.findAll('.up-slot-card')[1].get('input').setValue('未实装占位')
  await wrapper.get('form').trigger('submit')
  await flushPromises()

  const body = api.createAdminRecruitmentPool.mock.calls[0][0]
  expect(body).toMatchObject({
    game: '代号鸢',
    name: '管理员新池',
    expected_revision: 0,
    enabled: true,
    up_agents: [
      { name: '正式绝密', active: true, operator_id: 'formal-a' },
      { name: '未实装占位', active: true, operator_id: null },
    ],
  })
  expect(body.pool_id).toMatch(/^pool_/)
  expect(body.up_agents.every(slot => slot.id.startsWith(body.pool_id + ':up:'))).toBe(true)
  expect(new Set(body.up_agents.map(slot => slot.id)).size).toBe(2)
  expect(wrapper.text()).toContain('卡池已保存')
})

it('占位对应图鉴密探时保留稳定槽身份与revision，并显示同游戏4星和5星', async () => {
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)

  const select = wrapper.get('.up-slot-card select')
  expect(select.element.disabled).toBe(false)
  expect(select.text()).toContain('正式绝密')
  expect(select.text()).not.toContain('如鸢绝密')
  expect(select.text()).toContain('机密')
  await select.setValue('formal-a')
  expect(wrapper.get('.slot-avatar img').attributes('src')).toContain('/formal.png')
  await wrapper.get('form').trigger('submit')
  await flushPromises()

  expect(api.updateAdminRecruitmentPool.mock.calls[0]).toEqual(['pool-public', expect.objectContaining({
    expected_revision: 2,
    up_agents: [{ id: 'pool-public:up:stable', name: '正式绝密', operator_id: 'formal-a', active: true }],
  })])
})

it('图鉴失败时保留已有绑定并禁止误改映射', async () => {
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [{ ...pool(), up_agents: [{ ...pool().up_agents[0], name: '正式绝密', operator_id: 'formal-a' }] }] })
  getOperatorCatalog.mockRejectedValueOnce(new Error('图鉴加载失败'))
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)

  const select = wrapper.get('.up-slot-card select')
  expect(select.element.disabled).toBe(true)
  expect(select.element.value).toBe('formal-a')
  expect(wrapper.text()).toContain('图鉴加载失败')
  expect(wrapper.text()).toContain('已有绑定会保留')
  expect(wrapper.text()).toContain('当前图鉴不可用，暂时保留已有名称与绑定')
})

it('退役旧槽与新增UP是两个明确动作，旧身份保留且新槽生成新身份', async () => {
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)
  await button(wrapper, '退役').trigger('click')
  await flushPromises()

  expect(dialogConfirm).toHaveBeenCalledWith(expect.objectContaining({ title: '退役这个 UP 名额？', confirmText: '确认退役' }))
  expect(wrapper.text()).toContain('历史名额（1）')

  await button(wrapper, '添加 UP 名额').trigger('click')
  await wrapper.get('.up-slot-card input').setValue('新 UP')
  await wrapper.get('form').trigger('submit')
  await flushPromises()

  const slots = api.updateAdminRecruitmentPool.mock.calls[0][1].up_agents
  expect(slots).toHaveLength(2)
  expect(slots[0]).toMatchObject({ id: 'pool-public:up:stable', active: false })
  expect(slots[1].id).not.toBe('pool-public:up:stable')
  expect(slots[1]).toMatchObject({ name: '新 UP', active: true })
})

it('有未保存修改时返回目录会确认，取消确认则保留编辑器', async () => {
  const wrapper = render(390)
  await flushPromises()
  await selectPool(wrapper)
  await input(wrapper, '卡池名称').setValue('草稿名字')

  dialogConfirm.mockResolvedValueOnce(false)
  await button(wrapper, '返回列表').trigger('click')
  await flushPromises()
  expect(wrapper.find('form').exists()).toBe(true)
  expect(input(wrapper, '卡池名称').element.value).toBe('草稿名字')

  dialogConfirm.mockResolvedValueOnce(true)
  await button(wrapper, '返回列表').trigger('click')
  await flushPromises()
  expect(wrapper.find('form').exists()).toBe(false)
})

it('409保留草稿聚焦错误；网络重试不会改变稳定槽ID', async () => {
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)
  await input(wrapper, '卡池名称').setValue('草稿名字')
  api.updateAdminRecruitmentPool.mockRejectedValueOnce(new Error('network'))

  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(input(wrapper, '卡池名称').element.value).toBe('草稿名字')
  expect(document.activeElement).toBe(wrapper.get('[role=alert]').element)

  const first = api.updateAdminRecruitmentPool.mock.calls[0][1].up_agents
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(api.updateAdminRecruitmentPool.mock.calls[1][1].up_agents).toEqual(first)

  // 目录已被他人更新时编辑器进入核对态：草稿仍保留，但不再就地覆盖服务器版本。
  api.updateAdminRecruitmentPool.mockRejectedValueOnce(Object.assign(new Error('conflict'), { status: 409 }))
  await input(wrapper, '卡池名称').setValue('草稿名字 2')
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(input(wrapper, '卡池名称').element.value).toBe('草稿名字 2')
  expect(wrapper.get('[role=alert]').text()).toContain('目录已被其他管理员更新')
  expect(document.activeElement).toBe(wrapper.get('[role=alert]').element)
  expect(wrapper.find('[aria-label="最新版本核对"]').exists()).toBe(false)
})

it('权限或登录身份变化清草稿，旧管理员读写迟到不能混入新身份', async () => {
  const late = deferred()
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)
  api.updateAdminRecruitmentPool.mockReturnValue(late.promise)
  await input(wrapper, '卡池名称').setValue('待提交修改')
  await wrapper.get('form').trigger('submit')

  auth.adminAccess = { permissions: [] }
  await flushPromises()
  late.resolve({ ...pool(), name: '旧身份保存结果', revision: 3 })
  await flushPromises()
  expect(wrapper.find('form').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('旧身份保存结果')
  expect(wrapper.text()).not.toContain('卡池已保存')

  const read = deferred()
  api.listAdminRecruitmentCatalog.mockReturnValue(read.promise)
  auth.adminAccess = { permissions: ['recruitment_catalog:write'] }
  await flushPromises()
  auth.userInfo = { id: 'admin-b' }
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [] })
  auth.accessToken = ''
  await flushPromises()
  read.resolve({ pools: [pool()] })
  await flushPromises()
  expect(wrapper.text()).not.toContain('新卡池')
})

it('重复正式UP阻止写入；停用卡池需要明确确认后才提交', async () => {
  const wrapper = render()
  await flushPromises()
  await selectPool(wrapper)
  await wrapper.get('.up-slot-card select').setValue('formal-a')
  await button(wrapper, '添加 UP 名额').trigger('click')
  await wrapper.findAll('.up-slot-card')[1].get('select').setValue('formal-a')

  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(api.updateAdminRecruitmentPool).not.toHaveBeenCalled()
  expect(wrapper.text()).toContain('同一个启用中的密探不能重复')

  await wrapper.findAll('.up-slot-card')[1].get('select').setValue('')
  await wrapper.findAll('.status-option input')[1].setValue()
  await wrapper.get('form').trigger('submit')
  await flushPromises()

  expect(dialogConfirm).toHaveBeenCalledWith(expect.objectContaining({ title: '停用这个卡池？', confirmText: '确认停用' }))
  expect(api.updateAdminRecruitmentPool.mock.calls[0][1].enabled).toBe(false)
})


it('三状态筛选和ID搜索保留隐藏池，隐藏确认取消无写入，恢复不沿用默认启用', async () => {
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [pool(), { ...pool(), pool_id: 'disabled', name: '停用池', enabled: false }, { ...pool(), pool_id: 'hidden', name: '隐藏池', hidden: true, enabled: false }] })
  const wrapper = render(); await flushPromises()
  const statusFilter = label => wrapper.get('[aria-label="按状态筛选"]').findAll('button').find(item => item.text() === label)
  await statusFilter('已隐藏').trigger('click')
  expect(wrapper.findAll(poolRow)).toHaveLength(1)
  expect(wrapper.text()).toContain('隐藏池')
  await wrapper.get('input[type="search"]').setValue('hidden')
  expect(wrapper.findAll(poolRow)).toHaveLength(1)
  await selectPool(wrapper)
  expect(wrapper.get('.status-option input[value="hidden"]').element.checked).toBe(true)
  expect(wrapper.get('.fields select').element.disabled).toBe(true)
  expect(wrapper.text()).toContain('录错请先隐藏原卡池，再新建正确卡池')
  await wrapper.get('.status-option input[value="disabled"]').setValue()
  await wrapper.get('form').trigger('submit'); await flushPromises()
  expect(api.updateAdminRecruitmentPool.mock.calls[0][1]).toMatchObject({ hidden: false, enabled: false })
  await statusFilter('正常').trigger('click')
  await wrapper.get('input[type="search"]').setValue('')
  await selectPool(wrapper)
  await wrapper.get('.status-option input[value="hidden"]').setValue()
  dialogConfirm.mockResolvedValueOnce(false)
  await wrapper.get('form').trigger('submit'); await flushPromises()
  expect(api.updateAdminRecruitmentPool).toHaveBeenCalledTimes(1)
  expect(dialogConfirm).toHaveBeenLastCalledWith(expect.objectContaining({ title: '隐藏这个卡池？', message: expect.stringContaining('不会删除') }))
  await wrapper.get('form').trigger('submit'); await flushPromises()
  expect(api.updateAdminRecruitmentPool.mock.calls[1][1]).toMatchObject({ hidden: true, enabled: true })
})

it('隐藏后修改名称日期保留隐藏，422保留草稿，409核对最新版本不自动覆盖', async () => {
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [{ ...pool(), hidden: true }] })
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await input(wrapper, '卡池名称').setValue('隐藏池修正')
  await input(wrapper, '开始日期').setValue('2026-10-01')
  api.updateAdminRecruitmentPool.mockRejectedValueOnce(Object.assign(new Error('开始日期不能晚于结束日期'), { status: 422 }))
  await wrapper.get('form').trigger('submit'); await flushPromises()
  expect(wrapper.text()).toContain('开始日期不能晚于结束日期')
  expect(input(wrapper, '卡池名称').element.value).toBe('隐藏池修正')
  expect(dialogConfirm).not.toHaveBeenCalled()
  api.updateAdminRecruitmentPool.mockRejectedValueOnce(Object.assign(new Error('conflict'), { status: 409 }))
  await wrapper.get('form').trigger('submit'); await flushPromises()
  api.listAdminRecruitmentCatalog.mockResolvedValue({ pools: [{ ...pool(), name: '另一管理员的名字', hidden: true, revision: 9 }] })
  await button(wrapper, '读取最新').trigger('click'); await flushPromises()
  expect(wrapper.get('[aria-label="最新版本核对"]').text()).toContain('另一管理员的名字')
  expect(input(wrapper, '卡池名称').element.value).toBe('隐藏池修正')
  // 冲突态下只做核对，不自动用草稿覆盖他人修改。
  const calls = api.updateAdminRecruitmentPool.mock.calls.length
  await wrapper.get('form').trigger('submit'); await flushPromises()
  expect(api.updateAdminRecruitmentPool.mock.calls).toHaveLength(calls)
})

it('隐藏确认期间切换管理员不会将旧草稿提交给新身份', async () => {
  const wrapper = render(); await flushPromises(); await selectPool(wrapper)
  await wrapper.get('.status-option input[value="hidden"]').setValue()
  const confirmation = deferred(); dialogConfirm.mockReturnValueOnce(confirmation.promise)
  await wrapper.get('form').trigger('submit')
  auth.userInfo = { id: 'admin-b' }; await flushPromises()
  confirmation.resolve(true); await flushPromises()
  expect(api.updateAdminRecruitmentPool).not.toHaveBeenCalled()
})

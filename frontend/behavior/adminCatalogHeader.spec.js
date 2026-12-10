import { Blob as NodeBlob } from 'node:buffer'
import { installViewport } from '../test-support/viewport.js'
import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import OperatorAdmin from '../src/pages/operator/admin.vue'
import LevelAdmin from '../src/pages/level/admin.vue'
import { listAdminOperatorCatalog } from '../src/api/operator.js'
import { listAdminLevelCatalog, updateAdminLevel, previewAdminLevelImport, commitAdminLevelImport, exportAdminLevelCatalog } from '../src/api/level.js'

const router = vi.hoisted(() => ({ replace: vi.fn() }))
vi.mock('vue-router', () => ({ RouterLink: { name: 'RouterLink', props: ['to'], template: '<a><slot /></a>' }, useRouter: () => router, onBeforeRouteLeave: vi.fn(), onBeforeRouteUpdate: vi.fn() }))
vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: true } }))
vi.mock('../src/api/operator.js', () => ({
  listAdminOperatorCatalog: vi.fn(), createAdminOperatorCatalog: vi.fn(), updateAdminOperatorCatalog: vi.fn(),
  deleteAdminOperatorCatalog: vi.fn(), uploadAdminOperatorAvatar: vi.fn(), deleteAdminOperatorAvatar: vi.fn()
}))
vi.mock('../src/api/level.js', async importOriginal => ({
  ...await importOriginal(), listAdminLevelCatalog: vi.fn(), updateAdminLevel: vi.fn(),
  previewAdminLevelImport: vi.fn(), commitAdminLevelImport: vi.fn(), exportAdminLevelCatalog: vi.fn()
}))
const render = (Component, options = {}) => mount(Component, { ...options, global: {
  stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: true }, directives: { reveal: {} }
} })

it('关卡目录下载保持可导入文档、缩进、末尾换行及 UTF-8 MIME，并延迟释放', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  vi.stubGlobal('Blob', NodeBlob)
  vi.stubGlobal('URL', class extends URL { static createObjectURL = vi.fn(() => 'blob:levels'); static revokeObjectURL = vi.fn() })
  const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
  exportAdminLevelCatalog.mockResolvedValue({ levels: [{ id: 'level-a', name: '测试关卡', game: '如鸢', catOne: '主线' }] })
  const wrapper = render(LevelAdmin); await flushPromises()
  await wrapper.findAll('button').find(button => button.text().includes('导出')).trigger('click'); await flushPromises()
  expect(exportAdminLevelCatalog).toHaveBeenCalledTimes(1)
  expect(click.mock.instances[0].download).toBe('level-catalog.json')
  const blob = URL.createObjectURL.mock.calls[0][0], text = await blob.text()
  expect(blob.type).toBe('application/json;charset=utf-8')
  expect(text.endsWith('\n')).toBe(true)
  expect(text).toContain('\n  "levels": [')
  expect(JSON.parse(text).levels).toEqual([expect.objectContaining({ id: 'level-a', name: '测试关卡', game: '如鸢' })])
  expect(URL.revokeObjectURL).not.toHaveBeenCalled()
  vi.advanceTimersByTime(60000)
  expect(URL.revokeObjectURL).toHaveBeenCalledExactlyOnceWith('blob:levels')
})
beforeEach(() => {
  installViewport(1440)
  vi.clearAllMocks()
  listAdminOperatorCatalog.mockResolvedValue([{ id: 'char_001_demo', name: '测试密探', games: ['如鸢'], special_oddity_name: '增伤值', catalog_version: 'v3' }])
  listAdminLevelCatalog.mockResolvedValue({ catalogVersion: '目录-v3', levels: [
    { id: 'level-a', name: '测试关卡', game: '如鸢', catOne: '地宫', revision: 3 },
    { id: 'level-b', name: '另一个关卡', game: '代号鸢', catOne: '主线', revision: 2 }
  ] })
})

it('密探身份独立，摘要和新增跟随目录，搜索不改变总量与对象版本', async () => {
  const wrapper = render(OperatorAdmin); await flushPromises()
  expect(wrapper.get('h1').text()).toBe('公共密探图鉴')
  expect(wrapper.get('.page-header-back').attributes('to')).toBe('/manage')
  expect(wrapper.find('main > header button').exists()).toBe(false)
  expect(wrapper.get('.catalog-summary').text()).toContain('共 1 位')
  expect(wrapper.get('.cell-ver').text()).toContain('v3')
  await wrapper.get('input[type="search"]').setValue('没有这个密探')
  expect(wrapper.get('.result-count').text()).toBe('0 位密探')
  expect(wrapper.get('.catalog-summary').text()).toContain('共 1 位')
  await wrapper.get('.admin-bar button').trigger('click')
  expect(wrapper.get('[role="dialog"]').text()).toContain('新增密探')
})

it('关卡版本归列表，原游戏筛选保留实际目录数量', async () => {
  const wrapper = render(LevelAdmin); await flushPromises()
  expect(wrapper.get('h1').text()).toBe('关卡管理')
  expect(wrapper.find('main > header button').exists()).toBe(false)
  expect(wrapper.get('.list-summary').text()).toContain('显示 2 / 2 条')
  expect(wrapper.get('.catalog-version').text()).toContain('目录-v3')
  await wrapper.get('select[aria-label="按游戏筛选"]').setValue('如鸢')
  expect(wrapper.get('.list-summary').text()).toContain('显示 1 / 2 条')
  expect(wrapper.findAll('.level-mobile-card')).toHaveLength(1)
  expect(wrapper.get('.level-mobile-card').text()).toContain('修订 3')
})

it.each([OperatorAdmin, LevelAdmin])('读取中与错误保留页头、恢复和原403边界', async Component => {
  const api = Component === OperatorAdmin ? listAdminOperatorCatalog : listAdminLevelCatalog
  let reject
  api.mockReturnValue(new Promise((_, fail) => { reject = fail }))
  const wrapper = render(Component)
  expect(wrapper.get('[role="status"]').text()).toContain('正在加载')
  expect(wrapper.find('.catalog-summary,.list-summary').exists()).toBe(false)
  reject(new Error('合成读取失败')); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('合成读取失败')
  api.mockRejectedValue(Object.assign(new Error('权限不足'), { status: 403 }))
  await wrapper.get('.state-retry').trigger('click'); await flushPromises()
  expect(router.replace).toHaveBeenCalledWith({ path: '/forbidden', query: { from: Component === OperatorAdmin ? '/operator/admin' : '/level/admin' } })
})

it('关卡导入错误就地显示，revision冲突仍保留编辑与重载入口', async () => {
  const wrapper = render(LevelAdmin); await flushPromises()
  await wrapper.get('.import-panel textarea').setValue('非法 JSON')
  await wrapper.get('.import-actions button').trigger('click'); await flushPromises()
  expect(wrapper.get('.inline-error').text()).toContain('不是有效 JSON')
  expect(previewAdminLevelImport).not.toHaveBeenCalled()
  expect(commitAdminLevelImport).not.toHaveBeenCalled()
  await wrapper.get('.level-table .table-action').trigger('click')
  updateAdminLevel.mockRejectedValue(Object.assign(new Error('revision'), { status: 409 }))
  document.querySelector('.editor-actions .primary').click(); await flushPromises()
  expect(document.querySelector('.editor-error').textContent).toContain('请重新加载最新数据')
  expect(document.querySelector('.editor-error button').textContent).toBe('重新加载')
  expect(document.querySelector('.revision-note').textContent).toContain('3')
})


it.each([390, 1440])('关卡在%s起步跨断点保留导入预览、编辑字段与revision', async width => {
  const originalWidth = window.innerWidth
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  const wrapper = render(LevelAdmin, { attachTo: document.body }); await flushPromises()
  try {
    const documentText = JSON.stringify({ levels: [{ game: '如鸢', name: '合成关卡' }] })
    await wrapper.get('.import-panel textarea').setValue(documentText)
    previewAdminLevelImport.mockResolvedValue({ added: 1, updated: 0, invalid: 0, conflicts: 0 })
    await wrapper.get('.import-actions button').trigger('click'); await flushPromises()
    const preview = wrapper.get('.import-preview').element
    await wrapper.get('.level-table .table-action').trigger('click'); await flushPromises()
    const panel = document.querySelector('.editor-panel')
    const name = panel.querySelector('.editor-fields label.wide input')
    name.value = '未保存关卡名称'; name.dispatchEvent(new Event('input', { bubbles: true })); await flushPromises()
    name.focus()
    const reads = listAdminLevelCatalog.mock.calls.length
    for (const nextWidth of [699, 700, 767, 768, 1080, 1081, 1279, 1280, width]) {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: nextWidth })
      window.dispatchEvent(new Event('resize')); await flushPromises()
      expect(document.querySelector('.editor-panel')).toBe(panel)
      expect(name.value).toBe('未保存关卡名称')
      expect(document.activeElement).toBe(name)
      expect(panel.querySelector('.revision-note').textContent).toContain('3')
      expect(wrapper.get('.import-panel textarea').element.value).toBe(documentText)
      expect(wrapper.get('.import-preview').element).toBe(preview)
      expect(document.querySelectorAll('.editor-panel')).toHaveLength(1)
    }
    expect(listAdminLevelCatalog).toHaveBeenCalledTimes(reads)
    expect(previewAdminLevelImport).toHaveBeenCalledTimes(1)
    expect(commitAdminLevelImport).not.toHaveBeenCalled()
    expect(updateAdminLevel).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: originalWidth })
  }
})

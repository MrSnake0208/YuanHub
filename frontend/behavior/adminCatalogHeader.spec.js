import { Blob as NodeBlob } from 'node:buffer'
import { installViewport } from '../test-support/viewport.js'
import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import OperatorAdmin from '../src/pages/operator/admin.vue'
import LevelAdmin from '../src/pages/level/admin.vue'
import { listAdminOperatorCatalog } from '../src/api/operator.js'
import { listAdminLevelCatalog, updateAdminLevel, previewAdminLevelImport, commitAdminLevelImport, exportAdminLevelCatalog } from '../src/api/level.js'

const router = vi.hoisted(() => ({ replace: vi.fn() }))
vi.mock('vue-router', () => ({ RouterLink: { name: 'RouterLink', props: ['to'], template: '<a><slot /></a>' }, useRouter: () => router, useRoute: () => ({ query: {} }), onBeforeRouteLeave: vi.fn(), onBeforeRouteUpdate: vi.fn() }))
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

async function levelAction(wrapper, name) {
  await wrapper.get('button[aria-controls="adm-level-menu"]').trigger('click')
  await wrapper.get('#adm-level-menu').findAll('button').find(button => button.text().startsWith(name)).trigger('click')
  await flushPromises()
}
const importDialog = () => new DOMWrapper(document.body).get('[role="dialog"][aria-labelledby="adm-level-dialog-title"]')
async function previewImport(wrapper, text) {
  await levelAction(wrapper, '批量导入')
  await importDialog().get('textarea[aria-label="关卡导入 JSON"]').setValue(text)
  await importDialog().get('.adm-level-import-preview button').trigger('click')
  await flushPromises()
}

it('关卡目录下载保持可导入文档、缩进、末尾换行及 UTF-8 MIME，并延迟释放', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  vi.stubGlobal('Blob', NodeBlob)
  vi.stubGlobal('URL', class extends URL { static createObjectURL = vi.fn(() => 'blob:levels'); static revokeObjectURL = vi.fn() })
  const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
  exportAdminLevelCatalog.mockResolvedValue({ levels: [{ id: 'level-a', name: '测试关卡', game: '如鸢', catOne: '主线' }] })
  const wrapper = render(LevelAdmin); await flushPromises()
  await levelAction(wrapper, '导出 JSON')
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
  vi.stubGlobal('scrollTo', vi.fn())
  vi.clearAllMocks()
  listAdminOperatorCatalog.mockResolvedValue([{ id: 'char_001_demo', name: '测试密探', games: ['如鸢'], special_oddity_name: '增伤值', catalog_version: 'v3' }])
  listAdminLevelCatalog.mockResolvedValue({ catalogVersion: '目录-v3', levels: [
    { id: 'level-a', name: '测试关卡', game: '如鸢', catOne: '地宫', stageId: 'stage-a', levelId: 'level-a', revision: 3 },
    { id: 'level-b', name: '另一个关卡', game: '代号鸢', catOne: '主线', revision: 2 }
  ] })
})

it('密探身份独立，摘要和新增跟随目录，搜索不改变总量与对象版本', async () => {
  const wrapper = render(OperatorAdmin); await flushPromises()
  expect(wrapper.get('header .adm-crumb').attributes('to')).toBe('/manage')
  expect(wrapper.get('header .adm-context').text()).toContain('共 1 位')
  expect(wrapper.get('.adm-pane-sub').attributes('title')).toContain('v3')
  await wrapper.get('input[type="search"]').setValue('没有这个密探')
  expect(wrapper.get('.adm-count').text()).toBe('显示 0 / 共 1')
  expect(wrapper.get('header .adm-context').text()).toContain('共 1 位')
  await wrapper.get('header button[aria-label="新增密探"]').trigger('click'); await flushPromises()
  expect(wrapper.get('#catalog-editor-title').text()).toBe('新增密探')
})

it('关卡版本归页头，原游戏筛选保留实际目录数量', async () => {
  const wrapper = render(LevelAdmin); await flushPromises()
  expect(wrapper.get('.adm-count').text()).toContain('显示 2 / 共 2')
  expect(wrapper.get('header .adm-context time').attributes('title')).toContain('目录-v3')
  await wrapper.get('select[aria-label="按游戏筛选"]').setValue('如鸢')
  expect(wrapper.get('.adm-count').text()).toContain('显示 1 / 共 2')
  expect(wrapper.findAll('button[data-level-id]')).toHaveLength(1)
  await wrapper.get('button[data-level-id="level-a"]').trigger('click'); await flushPromises()
  expect(wrapper.get('.adm-save-state').text()).toContain('r3')
})

it.each([OperatorAdmin, LevelAdmin])('读取中与错误保留页头、恢复和原403边界', async Component => {
  const api = Component === OperatorAdmin ? listAdminOperatorCatalog : listAdminLevelCatalog
  let reject
  api.mockReturnValue(new Promise((_, fail) => { reject = fail }))
  const wrapper = render(Component)
  expect(wrapper.get('[role="status"]').text()).toContain('正在加载')
  expect(wrapper.get('header .adm-crumb').attributes('to')).toBe('/manage')
  expect(wrapper.find('header .adm-context').exists()).toBe(false)
  reject(new Error('合成读取失败')); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('合成读取失败')
  api.mockRejectedValue(Object.assign(new Error('权限不足'), { status: 403 }))
  await wrapper.get('[role="alert"] button').trigger('click'); await flushPromises()
  expect(router.replace).toHaveBeenCalledWith({ path: '/forbidden', query: { from: Component === OperatorAdmin ? '/operator/admin' : '/level/admin' } })
})

it('关卡导入错误就地显示，revision冲突仍保留编辑与重载入口', async () => {
  const wrapper = render(LevelAdmin); await flushPromises()
  await previewImport(wrapper, '非法 JSON')
  expect(importDialog().get('[role="alert"]').text()).toContain('不是有效 JSON')
  expect(previewAdminLevelImport).not.toHaveBeenCalled()
  expect(commitAdminLevelImport).not.toHaveBeenCalled()
  await importDialog().get('button[aria-label="关闭"]').trigger('click')
  await wrapper.get('button[data-level-id="level-a"]').trigger('click'); await flushPromises()
  const name = wrapper.get('#adm-level-form input[name="name"]')
  await name.setValue('未保存的关卡')
  updateAdminLevel.mockRejectedValueOnce(Object.assign(new Error('revision'), { status: 409 }))
  await wrapper.get('#adm-level-form').trigger('submit'); await flushPromises()
  expect(updateAdminLevel).toHaveBeenCalledWith('level-a', expect.objectContaining({ revision: 3, name: '未保存的关卡' }))
  const alert = wrapper.get('[aria-label="关卡编辑"] [role="alert"]')
  expect(alert.text()).toContain('你的改动基于 r3')
  expect(alert.get('button').text()).toBe('读取最新')
  expect(wrapper.get('button[form="adm-level-form"]').element.disabled).toBe(true)
  expect(name.element.value).toBe('未保存的关卡')
  listAdminLevelCatalog.mockResolvedValue({ levels: [{ id: 'level-a', name: '服务器关卡', game: '如鸢', catOne: '地宫', stageId: 'stage-a', levelId: 'level-a', revision: 4 }] })
  await alert.get('button').trigger('click'); await flushPromises()
  expect(wrapper.get('.adm-save-state').text()).toContain('r4')
  expect(wrapper.get('#adm-level-form input[name="name"]').element.value).toBe('未保存的关卡')
})

it.each([390, 1440])('关卡在%s起步跨断点保留导入预览、编辑字段与revision', async width => {
  const viewport = installViewport(width)
  const wrapper = render(LevelAdmin, { attachTo: document.body }); await flushPromises()
  try {
    const documentText = JSON.stringify({ levels: [{ game: '如鸢', name: '合成关卡' }] })
    previewAdminLevelImport.mockResolvedValue({ added: 1, updated: 0, invalid: 0, conflicts: 0 })
    const reads = listAdminLevelCatalog.mock.calls.length
    const widths = [699, 700, 767, 768, 1080, 1081, 1279, 1280, width]
    await previewImport(wrapper, documentText)
    const preview = importDialog().get('.adm-level-stats').element
    expect(preview.textContent).toContain('新增1')
    for (const nextWidth of widths) {
      viewport.resize(nextWidth); await flushPromises()
      expect(importDialog().get('textarea[aria-label="关卡导入 JSON"]').element.value).toBe(documentText)
      expect(importDialog().get('.adm-level-stats').element).toBe(preview)
    }
    await importDialog().get('button[aria-label="关闭"]').trigger('click')
    await wrapper.get('button[data-level-id="level-a"]').trigger('click'); await flushPromises()
    const panel = wrapper.get('[aria-label="关卡编辑"]')
    const name = panel.get('input[name="name"]')
    await name.setValue('未保存关卡名称')
    name.element.focus()
    for (const nextWidth of widths) {
      viewport.resize(nextWidth); await flushPromises()
      expect(wrapper.get('[aria-label="关卡编辑"]').element).toBe(panel.element)
      expect(name.element.value).toBe('未保存关卡名称')
      expect(document.activeElement).toBe(name.element)
      expect(panel.get('.adm-save-state').text()).toContain('r3')
      expect(wrapper.findAll('#adm-level-form')).toHaveLength(1)
    }
    await levelAction(wrapper, '批量导入')
    expect(importDialog().get('textarea[aria-label="关卡导入 JSON"]').element.value).toBe(documentText)
    expect(importDialog().get('.adm-level-stats').text()).toContain('新增1')
    expect(listAdminLevelCatalog).toHaveBeenCalledTimes(reads)
    expect(previewAdminLevelImport).toHaveBeenCalledTimes(1)
    expect(commitAdminLevelImport).not.toHaveBeenCalled()
    expect(updateAdminLevel).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
  }
})

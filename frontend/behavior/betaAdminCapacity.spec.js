import { beforeEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import BetaAdmin from '../src/pages/admin/beta.vue'
import { getBetaAdmin, updateBetaAdmin } from '../src/api/beta.js'
import { dialog } from '../src/utils/dialog.js'
import { beta } from '../src/store/beta.js'

vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))
vi.mock('../src/api/beta.js', () => ({
  getBetaAdmin: vi.fn(), updateBetaAdmin: vi.fn(), resetLocalBeta: vi.fn()
}))
vi.mock('../src/store/beta.js', () => ({ beta: { refresh: vi.fn() } }))

function adminPayload(overrides = {}) {
  return {
    configured: true,
    configVersion: 3,
    capacityHardLimit: 100000,
    waitingCount: 0,
    releasedCount: 0,
    releasedAt: null,
    publicOpenedAt: null,
    snapshotId: 'frozen-v1',
    snapshotStatus: 'READY',
    snapshotLockedAt: '2026-09-24T11:00:00Z',
    snapshotCount: 10,
    snapshotSourceNote: 'isolated fixture',
    lastMaintenanceAt: null,
    lastMaintenanceError: null,
    reservedGrantedCount: 0,
    publicGrantedCount: 0,
    campaign: {
      campaignId: 'yuanhub-beta-202609',
      accessMode: 'BETA',
      admissionsPaused: false,
      pauseReason: null,
      startsAt: '2026-09-24T12:00:00Z',
      reservedUntil: '2026-09-27T12:00:00Z',
      serverNow: '2026-09-24T13:00:00Z',
      announcementTimezone: 'Asia/Shanghai',
      snapshotAt: '2026-09-21T12:00:00Z',
      rulesVersion: 'v1',
      initialCapacity: 100,
      capacity: 100,
      reservedInitial: 25,
      reservedRemaining: 25,
      grantedCount: 0,
      publicRemaining: 75,
      publicState: 'OPEN_REGISTRATION',
      localTestMode: false,
    },
    ...overrides,
  }
}

const render = (options = {}) => mount(BetaAdmin, {
  ...options,
  global: { stubs: { IslandSidebar: true, SiteFooter: true, RouterLink: true, teleport: true } },
})
const target = wrapper => wrapper.get('#beta-capacity-target')
const submit = wrapper => wrapper.get('.adm-beta-capacity-form button[type="submit"]')
const setReason = async (wrapper, value = '同步流程稳定，开放下一批候补') => {
  await wrapper.get('#beta-admin-reason').setValue(value)
}

beforeEach(() => {
  getBetaAdmin.mockReset().mockResolvedValue(adminPayload())
  updateBetaAdmin.mockReset().mockResolvedValue(adminPayload({ configVersion: 4, campaign: { ...adminPayload().campaign, capacity: 1000 } }))
  beta.refresh.mockReset().mockResolvedValue(null)
  dialog.confirm.mockReset().mockResolvedValue(true)
})

it('replaces the fixed 150/200 buttons with a real numeric absolute-target input', async () => {
  const wrapper = render(); await flushPromises()
  expect(wrapper.text()).not.toMatch(/扩至\s*150/)
  expect(wrapper.text()).not.toMatch(/扩至\s*200/)
  const input = target(wrapper)
  expect(input.attributes('type')).toBe('number')
  expect(input.attributes('inputmode')).toBe('numeric')
  expect(input.attributes('min')).toBe('101')
  expect(input.attributes('max')).toBe('100000')
  expect(input.element.labels[0].textContent).toContain('目标总容量')
  expect(wrapper.text()).toContain('当前容量')
})

it('keeps submit disabled and shows an inline reason while the target is missing, equal or above the safety limit', async () => {
  const wrapper = render(); await flushPromises()
  expect(submit(wrapper).attributes('disabled')).toBeDefined()

  await target(wrapper).setValue('100')
  expect(submit(wrapper).attributes('disabled')).toBeDefined()
  expect(wrapper.get('#beta-capacity-error').text()).toBe('目标容量必须大于当前容量')
  expect(dialog.confirm).not.toHaveBeenCalled()

  await target(wrapper).setValue('100001')
  expect(submit(wrapper).attributes('disabled')).toBeDefined()
  expect(wrapper.get('#beta-capacity-error').text()).toBe('目标容量超过系统安全上限')

  await target(wrapper).setValue('1.5')
  expect(submit(wrapper).attributes('disabled')).toBeDefined()
  expect(wrapper.get('#beta-capacity-error').text()).toBe('目标容量必须是正整数')
})

it('previews the exact number of new public slots before submit', async () => {
  const wrapper = render(); await flushPromises()
  await target(wrapper).setValue('1000')
  expect(wrapper.get('#beta-capacity-hint').text()).toContain('本次将新增')
  expect(wrapper.get('#beta-capacity-hint').text()).toContain('900')
  expect(submit(wrapper).attributes('disabled')).toBeUndefined()
})

it('confirms the absolute target, share reservation and FIFO in one dialog, then resets the field', async () => {
  const wrapper = render(); await flushPromises()
  await setReason(wrapper)
  await target(wrapper).setValue('1000')
  await wrapper.get('.adm-beta-capacity-form').trigger('submit'); await flushPromises()

  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  const { message } = dialog.confirm.mock.calls[0][0]
  expect(message).toContain('当前容量 100 → 目标容量 1000')
  expect(message).toContain('本次新增 900 个公开名额')
  expect(message).toContain('Share 预留不变')
  expect(message).toContain('已有候补按顺序递补')
  expect(updateBetaAdmin).toHaveBeenCalledExactlyOnceWith('capacity', {
    capacity: 1000, reason: '同步流程稳定，开放下一批候补', expected_config_version: 3,
  })
  expect(target(wrapper).element.value).toBe('')
  expect(beta.refresh).toHaveBeenCalledTimes(1)
})

it('declining the confirmation or omitting the reason never calls the backend', async () => {
  const wrapper = render(); await flushPromises()
  await setReason(wrapper)
  await target(wrapper).setValue('1000')
  dialog.confirm.mockResolvedValue(false)
  await wrapper.get('.adm-beta-capacity-form').trigger('submit'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  expect(updateBetaAdmin).not.toHaveBeenCalled()
  expect(target(wrapper).element.value).toBe('1000')

  dialog.confirm.mockResolvedValue(true)
  await wrapper.get('#beta-admin-reason').setValue('')
  await wrapper.get('.adm-beta-capacity-form').trigger('submit'); await flushPromises()
  expect(dialog.confirm).toHaveBeenCalledTimes(1)
  expect(updateBetaAdmin).not.toHaveBeenCalled()
  expect(wrapper.get('[role="alert"]').text()).toContain('变更原因')
})


it('管理身份和容量、候补数据归属真实运营操作区', async () => {
  getBetaAdmin.mockResolvedValue(adminPayload({ waitingCount: 12, campaign: { ...adminPayload().campaign, localTestMode: true } }))
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('main h1').text()).toBe('内测管理')
  expect(wrapper.get('header .adm-crumb').attributes('to')).toBe('/manage')
  expect(wrapper.get('header .adm-context').text()).toContain('配置版本 3')
  expect(wrapper.get('[aria-label="名额概览"]').text()).toContain('有效预留25')
  expect(wrapper.get('[aria-labelledby="beta-admissions-title"]').text()).toContain('候补 12 人')
  expect(wrapper.get('[role="note"]').text()).toContain('本地内测模式')
  expect(wrapper.get('[aria-labelledby="adm-beta-test-title"] button').text()).toBe('重置本地内测')
  const headings = wrapper.findAll('.adm-pane h2').map(h => h.text())
  expect(headings.slice(0, 2)).toEqual(['运营操作', '本地模拟快照'])
  expect(updateBetaAdmin).not.toHaveBeenCalled()
  wrapper.unmount()
})

it('读取中和权限失败仍有明确页头与恢复入口，不渲染虚构运营数据', async () => {
  let reject
  getBetaAdmin.mockReturnValue(new Promise((_, fail) => { reject = fail }))
  const wrapper = render(); await flushPromises()
  expect(wrapper.get('main h1').text()).toBe('内测管理')
  expect(wrapper.find('.adm-beta-capacity-form').exists()).toBe(false)
  const refresh = wrapper.get('button[aria-label="刷新内测管理状态"]')
  expect(refresh.element.disabled).toBe(true)
  expect(wrapper.get('[role="status"]').text()).toContain('正在读取')
  reject(Object.assign(new Error('没有内测管理权限'), { status: 403 })); await flushPromises()
  expect(wrapper.get('[role="alert"]').text()).toContain('没有内测管理权限')
  expect(refresh.element.disabled).toBe(false)
  expect(wrapper.find('.adm-beta-capacity-form').exists()).toBe(false)
  wrapper.unmount()
})


it.each([390, 1440])('内测容量在%s起步跨断点保持目标、原因和焦点', async width => {
  const originalWidth = window.innerWidth
  Object.defineProperty(window, 'innerWidth', { configurable: true, value: width })
  const wrapper = render({ attachTo: document.body }); await flushPromises()
  try {
    await target(wrapper).setValue('1234')
    await setReason(wrapper, '跨布局未提交扩容说明')
    const input = target(wrapper).element
    input.focus()
    const reads = getBetaAdmin.mock.calls.length
    for (const nextWidth of [560, 561, 767, 768, 1080, 1081, width]) {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: nextWidth })
      window.dispatchEvent(new Event('resize')); await flushPromises()
      expect(target(wrapper).element).toBe(input)
      expect(input.value).toBe('1234')
      expect(wrapper.get('#beta-admin-reason').element.value).toBe('跨布局未提交扩容说明')
      expect(document.activeElement).toBe(input)
      expect(submit(wrapper).element.disabled).toBe(false)
      expect(wrapper.findAll('.adm-beta-capacity-form')).toHaveLength(1)
    }
    expect(getBetaAdmin).toHaveBeenCalledTimes(reads)
    expect(updateBetaAdmin).not.toHaveBeenCalled()
    expect(beta.refresh).not.toHaveBeenCalled()
  } finally {
    wrapper.unmount()
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: originalWidth })
  }
})

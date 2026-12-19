import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { renderDesktopCart as render, addFirst as add, total, switchGame, openPricing, rateInput } from '../test-support/cartWorkspace.js'
import CustomPackageModal from '../src/components/cart/CustomPackageModal.vue'
import PlanListDialog from '../src/components/cart/PlanListDialog.vue'
import PlanSaveDialog from '../src/components/cart/PlanSaveDialog.vue'
import { activeAccount } from '../src/store/activeAccount.js'
import { resetCartDraft, selectCartDraftAccount, useCartDraft } from '../src/store/cartDraft.js'
import { auth } from '../src/store/auth.js'
import { listAccounts } from '../src/api/accounts.js'
import * as catalog from '../src/api/ledgerCatalog.js'
import * as ledger from '../src/api/ledger.js'
import { dialog } from '../src/utils/dialog.js'
import { ledgerFixture } from '../test-support/ledgerCatalog.js'

vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: false, userInfo: null }) }
})
vi.mock('../src/api/ledgerCatalog.js', () => ({ getLedgerCatalog: vi.fn() }))
vi.mock('../src/api/accounts.js', async importOriginal => ({ ...await importOriginal(), listAccounts: vi.fn() }))
vi.mock('../src/api/ledger.js', () => ({ listLedgerPurchases: vi.fn(async () => []), createPlan: vi.fn(), updatePlan: vi.fn(), getPlan: vi.fn(), listPlans: vi.fn(), deletePlan: vi.fn() }))
vi.mock('../src/utils/dialog.js', () => ({ dialog: { confirm: vi.fn() } }))

const localPlan = () => ({
  _localId: 'local-one', name: '本机旧方案', version: 'daihao', exchange_rate: 7,
  initial_points: 13, custom_packages: [],
  cart_items: [{ content_id: 99, quantity: 2, package_snapshot: {
    name: '历史礼包', category: '存档', points: 3, draws: 2, limit: 9, price_usd: 3,
  } }],
})
function deferred() {
  let resolve
  const promise = new Promise(ok => { resolve = ok })
  return { resolve, promise }
}
beforeEach(() => {
  resetCartDraft()
  vi.resetAllMocks()
  auth.isLoggedIn = false
  auth.userInfo = null
  listAccounts.mockResolvedValue([])
  catalog.getLedgerCatalog.mockResolvedValue(ledgerFixture())
  ledger.listPlans.mockResolvedValue([])
  dialog.confirm.mockResolvedValue(true)
})

it('account drafts retain their own contents and pricing settings without rolling back FX', () => {
  const draft = useCartDraft('owner')
  draft.cartDaihao = { 1: 2 }
  draft.customPackagesDaihao = [{ id: 900, name: '主账号礼包' }]
  draft.initialPointsDaihao = 12
  draft.builtinSnapshots.daihao = [{ id: 1, name: '旧价格' }]
  draft.plansByVersion.daihao = { id: 'main-plan', name: '主账号预算', isLocal: false }
  draft.pricingByVersion.daihao = { currency: 'JPY', rates: { USD: 8, JPY: 0.05 }, discount_percent: 95, custom_only: true }
  draft.exchangeRate = 8
  draft.rateDraft = '8.'
  draft.rateError = '未完成输入'
  draft.rateOwned = true
  selectCartDraftAccount('main')
  expect(draft.cartDaihao).toEqual({ 1: 2 })
  selectCartDraftAccount('other')
  expect(draft.cartDaihao).toEqual({})
  expect(draft.pricingByVersion.daihao).toMatchObject({ currency: 'CNY', discount_percent: 100, rates: { USD: 8, JPY: 0.05 } })
  draft.cartDaihao = { 2: 1 }
  draft.pricingByVersion.daihao.currency = 'USD'
  draft.pricingByVersion.daihao.rates.USD = 9
  selectCartDraftAccount('main')
  expect(draft.cartDaihao).toEqual({ 1: 2 })
  expect(draft.customPackagesDaihao).toEqual([{ id: 900, name: '主账号礼包' }])
  expect(draft.initialPointsDaihao).toBe(12)
  expect(draft.builtinSnapshots.daihao).toEqual([{ id: 1, name: '旧价格' }])
  expect(draft.plansByVersion.daihao.id).toBe('main-plan')
  expect(draft.pricingByVersion.daihao).toMatchObject({ currency: 'JPY', discount_percent: 95, custom_only: true, rates: { USD: 9, JPY: 0.05 } })
  expect([draft.exchangeRate, draft.rateDraft, draft.rateError, draft.rateOwned]).toEqual([8, '8.', '未完成输入', true])
  selectCartDraftAccount('other')
  expect(draft.cartDaihao).toEqual({ 2: 1 })
  resetCartDraft('another-owner')
  selectCartDraftAccount('main')
  expect(draft.cartDaihao).toEqual({})
  expect(draft.plansByVersion.daihao.id).toBeNull()
})

it('leaving and returning retains both unsaved game carts, customs, points, FX and selected snapshots', async () => {
  const w = render()
  await flushPromises()
  await add(w)
  await openPricing(w)
  await rateInput(w, 'USD').setValue('7')
  await w.get('.wb-initial-input').setValue('13')
  w.getComponent(CustomPackageModal).vm.$emit('submit', { name: '测试自定义', price: 3, points: 5, draws: 1, limit: 9 })
  await flushPromises()
  await w.get('[aria-label="增加 测试自定义 数量"]').trigger('click')
  expect(total(w)).toBe('¥35.00')
  await switchGame(w, '如鸢')
  await add(w)
  await w.get('.wb-initial-input').setValue('4')
  await flushPromises()
  w.unmount()
  // 重新进页时目录已清空，已选快照仍须完整计价。
  catalog.getLedgerCatalog.mockResolvedValue({ ...ledgerFixture(), packages: [] })
  const back = render()
  await flushPromises()
  expect(back.get('.ver-btn[aria-pressed="true"]').text()).toContain('如鸢')
  expect(total(back)).toBe('¥6.00')
  expect(back.get('.wb-initial-input').element.value).toBe('4')
  await switchGame(back, '代号鸢')
  expect(total(back)).toBe('¥35.00')
  expect(back.get('.wb-initial-input').element.value).toBe('13')
  await openPricing(back)
  expect(rateInput(back, 'USD').element.value).toBe('7')
  expect(back.get('.wb').text()).toContain('测试自定义')
  expect(localStorage.getItem('yh_ledger_plans')).toBeNull()
  expect(ledger.createPlan).not.toHaveBeenCalled()
  expect(ledger.updatePlan).not.toHaveBeenCalled()
})

it('returning retains invalid FX input and the last valid total until corrected', async () => {
  const w = render()
  await flushPromises()
  await add(w)
  await openPricing(w)
  await rateInput(w, 'USD').setValue('7')
  await rateInput(w, 'USD').setValue('')
  w.unmount()
  const back = render()
  await flushPromises()
  expect(total(back)).toBe('¥14.00')
  await openPricing(back)
  expect(rateInput(back, 'USD').element.value).toBe('')
  expect(back.get('#cart-usd-error').text()).toContain('请输入')
  await back.get('.wb-actions .is-primary').trigger('click')
  expect(back.findComponent(PlanSaveDialog).exists()).toBe(false)
})

it('a changed public default rate cannot reprice an already selected budget after returning', async () => {
  const w = render()
  await flushPromises()
  await add(w)
  w.unmount()
  const changed = ledgerFixture()
  changed.settings.exchange_rate = 9
  catalog.getLedgerCatalog.mockResolvedValue(changed)
  const back = render()
  await flushPromises()
  expect(total(back)).toBe('¥16.00')
  await openPricing(back)
  expect(rateInput(back, 'USD').element.value).toBe('8')
})

it('visible save and explicit local load preserve the active overwrite identity after returning', async () => {
  localStorage.setItem('yh_ledger_plans', JSON.stringify([localPlan()]))
  const w = render()
  await flushPromises()
  expect(w.get('.wb-actions .is-primary').text()).toBe('保存方案')
  expect(w.get('.wb-actions .is-primary').element.closest('details')).toBeNull()
  expect(w.find('.wb-dirty-strip').exists()).toBe(false)
  await w.get('.plan-status').trigger('click')
  await w.get('.plan-load').trigger('click')
  await flushPromises()
  expect(total(w)).toBe('¥42.00')
  expect(w.get('.plan-status-tag.is-saved').text()).toBe('已保存')
  await w.get('.wb-initial-input').setValue('14')
  expect(w.get('.wb-dirty-strip').text()).toContain('切换账号前请先保存')
  expect(w.findComponent(PlanListDialog).exists()).toBe(false)
  w.unmount()
  const back = render()
  await flushPromises()
  await back.get('.wb-actions .is-primary').trigger('click')
  expect(back.getComponent(PlanSaveDialog).props()).toMatchObject({ existing: true, name: '本机旧方案' })
  back.getComponent(PlanSaveDialog).vm.$emit('save', { name: '覆盖后', overwrite: true })
  await flushPromises()
  const records = JSON.parse(localStorage.getItem('yh_ledger_plans'))
  expect(records).toHaveLength(1)
  expect(records[0]).toMatchObject({ _localId: 'local-one', name: '覆盖后' })
})

it('explicit cloud load uses the existing detail API and retains cloud overwrite identity on returning', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'a' }
  const plan = { ...localPlan(), id: 'cloud-one', name: '云端旧方案' }
  ledger.listPlans.mockResolvedValue([plan])
  ledger.getPlan.mockResolvedValue(plan)
  ledger.updatePlan.mockResolvedValue({ ...plan, name: '云端覆盖' })
  const w = render()
  await flushPromises()
  await w.get('.plan-status').trigger('click')
  await flushPromises()
  await w.get('.plan-load').trigger('click')
  await flushPromises()
  expect(ledger.getPlan).toHaveBeenCalledWith('cloud-one')
  expect(total(w)).toBe('¥42.00')
  w.unmount()
  const back = render()
  await flushPromises()
  await back.get('.wb-actions .is-primary').trigger('click')
  back.getComponent(PlanSaveDialog).vm.$emit('save', { name: '云端覆盖', overwrite: true })
  await flushPromises()
  expect(ledger.updatePlan).toHaveBeenCalledWith('cloud-one', expect.objectContaining({ name: '云端覆盖' }))
  expect(ledger.createPlan).not.toHaveBeenCalled()
})

it('identity changes on-page clear both game drafts and prevent A→B→A resurrection', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'a' }
  listAccounts.mockResolvedValue([{ id: 'main', game: '代号鸢' }, { id: 'other', game: '如鸢' }])
  activeAccount.set('main')
  const w = render()
  await flushPromises()
  await add(w)
  expect(total(w)).toBe('¥16.00')
  activeAccount.set('other')
  await flushPromises()
  await add(w)
  expect(total(w)).toBe('¥6.00')
  for (const id of ['b', 'a']) {
    auth.userInfo = { id }
    await flushPromises()
    expect(total(w)).toBe('¥0.00')
    activeAccount.set(id === 'b' ? 'main' : 'other')
    await flushPromises()
    expect(total(w)).toBe('¥0.00')
  }
  expect(w.get('.cart-operation-message').text()).toContain('账号已变化')
})

it('identity changed while away cannot inherit the previous account draft or overwrite identity', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'a' }
  const w = render()
  await flushPromises()
  await add(w)
  w.unmount()
  auth.userInfo = { id: 'b' }
  const back = render()
  await flushPromises()
  expect(total(back)).toBe('¥0.00')
  await back.get('.wb-actions .is-primary').trigger('click')
  expect(back.getComponent(PlanSaveDialog).props('existing')).toBe(false)
})

it('a clear confirmation from the old page cannot clear the returned page draft', async () => {
  const pending = deferred()
  dialog.confirm.mockReturnValue(pending.promise)
  const w = render()
  await flushPromises()
  await add(w)
  await w.get('.wb-actions .is-icon-text').trigger('click')
  w.unmount()
  const back = render()
  await flushPromises()
  await add(back)
  pending.resolve(true)
  await flushPromises()
  expect(total(back)).toBe('¥32.00')
})

it('a custom delete confirmation from the old page cannot delete the returned page draft', async () => {
  const pending = deferred()
  dialog.confirm.mockReturnValue(pending.promise)
  const w = render()
  await flushPromises()
  w.getComponent(CustomPackageModal).vm.$emit('submit', { name: '测试自定义', price: 3, points: 5, draws: 1, limit: 9 })
  await flushPromises()
  await w.get('[aria-label="测试自定义 更多操作"]').trigger('click')
  await w.get('.crow-menu .is-danger').trigger('click')
  expect(dialog.confirm).toHaveBeenCalledOnce()
  w.unmount()
  const back = render()
  await flushPromises()
  pending.resolve(true)
  await flushPromises()
  await back.get('[aria-label="测试自定义 更多操作"]').trigger('click')
  expect(back.get('.crow-menu .is-danger').text()).toContain('删除自定义礼包')
})

it('a clear confirmation initiated on A cannot clear B after an identity change', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'a' }
  const pending = deferred()
  dialog.confirm.mockReturnValue(pending.promise)
  const w = render()
  await flushPromises()
  await add(w)
  await w.get('.wb-actions .is-icon-text').trigger('click')
  auth.userInfo = { id: 'b' }
  await flushPromises()
  await add(w)
  pending.resolve(true)
  await flushPromises()
  expect(total(w)).toBe('¥16.00')
})

it('a detail response received after leaving cannot replace new edits on the returned page', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'a' }
  const pending = deferred(), plan = { ...localPlan(), id: 'cloud-one' }
  ledger.listPlans.mockResolvedValue([plan])
  ledger.getPlan.mockReturnValue(pending.promise)
  const w = render()
  await flushPromises()
  await add(w)
  await w.get('.plan-status').trigger('click')
  await flushPromises()
  await w.get('.plan-load').trigger('click')
  w.unmount()
  const back = render()
  await flushPromises()
  await add(back)
  pending.resolve(plan)
  await flushPromises()
  expect(total(back)).toBe('¥32.00')
})

it('an explicit clear stays cleared on returning and leaves the other game unchanged', async () => {
  const w = render()
  await flushPromises()
  await add(w)
  await switchGame(w, '如鸢')
  await add(w)
  await w.get('.wb-actions .is-icon-text').trigger('click')
  await flushPromises()
  w.unmount()
  const back = render()
  await flushPromises()
  expect(total(back)).toBe('¥0.00')
  await switchGame(back, '代号鸢')
  expect(total(back)).toBe('¥16.00')
})

import { beforeEach, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { renderDesktopCart as render, addFirst, total, switchGame, openPricing, rateInput } from '../test-support/cartWorkspace.js'
import { resetCartDraft } from '../src/store/cartDraft.js'
import PlanListDialog from '../src/components/cart/PlanListDialog.vue'
import * as api from '../src/api/ledgerCatalog.js'
import { ledgerFixture } from '../test-support/ledgerCatalog.js'
import { LEDGER_CACHE_KEY } from '../src/utils/ledgerCatalog.js'
import { packagesDaihao } from '../src/data/packages.js'
vi.mock('../src/store/auth.js', () => ({ auth: { isLoggedIn: false } }))
vi.mock('../src/api/ledgerCatalog.js', () => ({ getLedgerCatalog: vi.fn() }))
const deferred = () => { let resolve; const promise = new Promise(ok => { resolve = ok }); return { promise, resolve } }
beforeEach(() => {
  resetCartDraft()
  vi.resetAllMocks()
  vi.useFakeTimers()
  vi.setSystemTime(new Date('2026-10-11T00:00:00Z'))
  api.getLedgerCatalog.mockResolvedValue(ledgerFixture())
})

it('published catalog supports both games same numeric ID decimal draws and dynamic arbitrary campaigns', async () => {
  const w = render(); await flushPromises()
  expect(w.findAll('.crow')).toHaveLength(1)
  await addFirst(w)
  expect(total(w)).toBe('¥16.00')
  expect(w.get('.wb-metric-v').text()).toBe('0.6抽')
  await w.get('#cart-tab-milestones').trigger('click')
  expect(w.get('.wb-tiers-pane').text()).toContain('动态活动0')
  expect(w.get('.wb-tiers-pane').text()).toContain('动态活动1')
  expect(w.get('.wb-tiers-pane').text()).not.toContain('动态活动2')
  await switchGame(w, '如鸢')
  await addFirst(w)
  expect(total(w)).toBe('¥6.00')
  await w.get('#cart-tab-milestones').trigger('click')
  expect(w.get('.wb-tiers-pane').text()).toContain('动态活动2')
  await switchGame(w, '代号鸢')
  expect(total(w)).toBe('¥16.00')
})

it('late config preserves user rate and selected price points and draws from before replacement', async () => {
  const d = deferred(); api.getLedgerCatalog.mockReturnValue(d.promise)
  const w = render()
  const first = packagesDaihao[0]
  await addFirst(w)
  await openPricing(w)
  await rateInput(w, 'USD').setValue('7')
  d.resolve(ledgerFixture()); await flushPromises()
  expect(total(w)).toBe(`¥${(first.priceUsd * 7).toFixed(2)}`)
  expect(w.get('.wb').text()).toContain(first.name)
  expect(w.get('.wb-metric-v').text()).toBe(`${first.draws}抽`)
  expect(w.get('.wb-pricing-details').text()).toContain(`${first.points.toLocaleString('zh-CN')} 分`)
  expect(w.get('.wb-item-qty [aria-label^="增加"]').element.disabled).toBe(true)
  expect(rateInput(w, 'USD').element.value).toBe('7')
})

it('late config cannot overwrite historical plan rate or removed snapshot and resave still works', async () => {
  const d = deferred(); api.getLedgerCatalog.mockReturnValue(d.promise)
  const w = render()
  await w.get('.plan-status').trigger('click')
  w.getComponent(PlanListDialog).vm.$emit('load-guest', { version: 'daihao', name: '旧', exchange_rate: 9,
    cart_items: [{ content_id: 99, quantity: 2, package_snapshot: { name: '下架旧礼包', points: 4, draws: 0.6, price_usd: 3, limit: 2 } }], custom_packages: [] })
  await flushPromises(); d.resolve(ledgerFixture()); await flushPromises()
  expect(total(w)).toBe('¥54.00')
  expect(w.get('.wb').text()).toContain('下架旧礼包')
  await openPricing(w)
  expect(rateInput(w, 'USD').element.value).toBe('9')
  await w.get('.pricing-pop-close').trigger('click')
  await w.get('.wb-actions .is-primary').trigger('click')
  await w.get('[aria-label="方案名称"]').setValue('旧方案重存')
  await w.get('.modal-mask form').trigger('submit')
  await flushPromises()
  const [saved] = JSON.parse(localStorage.getItem('yh_ledger_plans'))
  expect(saved.exchange_rate).toBe(9)
  expect(saved.cart_items[0]).toMatchObject({
    content_id: 99, quantity: 2, package_snapshot: { name: '下架旧礼包', limit: 2, points: 4, draws: 0.6 },
  })
})

it('network failure uses visibly dated cache and retry with empty published catalog retains selected snapshot', async () => {
  localStorage.setItem(LEDGER_CACHE_KEY, JSON.stringify({ savedAt: '2026-10-10T00:00:00Z', data: ledgerFixture() }))
  api.getLedgerCatalog.mockRejectedValueOnce(new Error('断网'))
  const w = render(); await flushPromises()
  expect(w.get('.cart-catalog-status').text()).toContain('使用上次加载的礼包资料')
  expect(w.get('.cart-catalog-status').text()).toContain('价格可能不是最新')
  await addFirst(w)
  api.getLedgerCatalog.mockResolvedValue({ ...ledgerFixture(), packages: [] })
  await w.get('.cart-catalog-status button').trigger('click'); await flushPromises()
  expect(total(w)).toBe('¥16.00')
  expect(w.get('.catalog-empty').text()).toContain('暂未收录可售礼包；已选礼包和私人方案仍保留。')
  w.unmount()
  const fresh = render(); await flushPromises()
  expect(fresh.findAll('.crow')).toHaveLength(1)
  expect(total(fresh)).toBe('¥16.00')
})

it('bad response keeps bundled catalog and exposes migration fallback rather than claiming freshness', async () => {
  api.getLedgerCatalog.mockResolvedValue(null)
  const w = render(); await flushPromises()
  expect(w.get('.cart-catalog-status').text()).toContain('使用备用礼包资料，价格可能不是最新')
  await w.get('[aria-label="排序方式"]').setValue('price')
  expect(w.findAll('.crow')).toHaveLength(packagesDaihao.length)
})

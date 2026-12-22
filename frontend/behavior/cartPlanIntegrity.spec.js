import { installViewport } from '../test-support/viewport.js'
import { legacyLedgerFixture } from '../test-support/ledgerCatalog.js'
import { beforeEach, expect, it, vi } from 'vitest'
import { DOMWrapper, flushPromises, mount } from '@vue/test-utils'
import CartPage from '../src/pages/tools/cart.vue'
import { resetCartDraft, useCartDraft } from '../src/store/cartDraft.js'
import { dialog } from '../src/utils/dialog.js'
import PlanListDialog from '../src/components/cart/PlanListDialog.vue'
import PlanSaveDialog from '../src/components/cart/PlanSaveDialog.vue'
import { packagesDaihao, packagesRu } from '../src/data/packages.js'
import { auth } from '../src/store/auth.js'
import { listAccounts } from '../src/api/accounts.js'
import { activeAccount } from '../src/store/activeAccount.js'
import * as ledger from '../src/api/ledger.js'
import html2canvas from 'html2canvas'

vi.mock('../src/api/ledgerCatalog.js', () => ({ getLedgerCatalog: vi.fn(async () => legacyLedgerFixture()) }))
vi.mock('../src/api/accounts.js', async importOriginal => ({ ...await importOriginal(), listAccounts: vi.fn() }))
vi.mock('../src/store/auth.js', async () => {
  const { reactive } = await import('vue')
  return { auth: reactive({ isLoggedIn: false, userInfo: null }) }
})
vi.mock('../src/api/ledger.js', () => ({ listLedgerPurchases: vi.fn(), createPlan: vi.fn(), updatePlan: vi.fn(), getPlan: vi.fn(), listPlans: vi.fn(), deletePlan: vi.fn() }))
vi.mock('html2canvas', () => ({ default: vi.fn() }))
vi.mock('../src/utils/shareImageFonts.js', () => ({ withShareFonts: (_, draw) => draw(async () => {}) }))

const render = () => mount(CartPage, { attachTo: document.body, global: {
  stubs: { IslandSidebar: true, SiteFooter: true }, directives: { reveal: () => {} },
} })
function plan(version = 'daihao', { missing = false, localId = `${version}-local` } = {}) {
  const pkg = version === 'daihao' ? packagesDaihao[0] : packagesRu[0]
  return {
    id: `${version}-cloud`, _localId: localId, name: `${version}旧方案`, version,
    exchange_rate: version === 'daihao' ? 7 : null, initial_points: 4,
    cart_items: [{ content_id: missing ? 99001 : pkg.id, quantity: 3, package_snapshot: {
      name: `${version}存档礼包`, category: '存档', points: 5, draws: 2, limit: 10,
      ...(version === 'daihao' ? { price_usd: 2 } : { price_cny: 3 }),
    } }], custom_packages: [],
  }
}
async function loadLocal(wrapper, fixture) {
  await wrapper.get('.plan-status').trigger('click')
  wrapper.getComponent(PlanListDialog).vm.$emit('load-guest', fixture)
  await flushPromises()
}
async function save(wrapper, name, overwrite = false) {
  await wrapper.get('.mobile-bar-save').trigger('click')
  wrapper.getComponent(PlanSaveDialog).vm.$emit('save', { name, overwrite })
  await flushPromises()
}
const total = wrapper => wrapper.get('.mobile-bar-total').text()
async function switchGame(wrapper, index) {
  if (auth.isLoggedIn) activeAccount.set(index ? 'other' : 'main')
  else await wrapper.findAll('.ver-btn')[index].trigger('click')
  await flushPromises()
}
function withGameAccounts() {
  listAccounts.mockResolvedValue([
    { id: 'main', name: '主账号', game: '代号鸢' },
    { id: 'other', name: '如鸢账号', game: '如鸢' },
  ])
}
function deferred() {
  let resolve, reject
  const promise = new Promise((ok, fail) => { resolve = ok; reject = fail })
  return { promise, resolve, reject }
}

beforeEach(() => {
  resetCartDraft()
  vi.resetAllMocks()
  installViewport()
  ledger.listLedgerPurchases.mockResolvedValue([])
  auth.isLoggedIn = false
  auth.userInfo = null
  activeAccount.clear()
  listAccounts.mockResolvedValue([])
  ledger.listPlans.mockResolvedValue([])
})

it.each([false, true])('礼包缺资料时保留草稿并拦截整份方案保存，登录状态 %s', async loggedIn => {
  auth.isLoggedIn = loggedIn
  if (loggedIn) auth.userInfo = { id: 'user-a' }
  const alert = vi.spyOn(dialog, 'alert').mockResolvedValue(true)
  const wrapper = render()
  await flushPromises()
  const draft = useCartDraft(loggedIn ? 'user-a' : '')
  const selection = { [packagesDaihao[0].id]: 1, 999999998: 2, 999999999: 3 }
  draft.cartDaihao = { ...selection }
  await save(wrapper, '保留清单')
  expect(alert).toHaveBeenCalledWith(expect.stringContaining('有 2 个礼包缺少资料，未保存'))
  expect(wrapper.findComponent(PlanSaveDialog).exists()).toBe(true)
  expect(draft.cartDaihao).toEqual(selection)
  expect(ledger.createPlan).not.toHaveBeenCalled()
  expect(ledger.updatePlan).not.toHaveBeenCalled()
  expect(localStorage.getItem('yh_ledger_plans')).toBeNull()
})

it('account saves include accountId while legacy renaming keeps ownership unchanged', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  listAccounts.mockResolvedValue([{ id: 'main', name: '主账号', game: '代号鸢' }])
  const wrapper = render()
  await flushPromises()
  expect(wrapper.find('.ver-switch').exists()).toBe(false)
  await wrapper.get('.crow-stepper button:last-child').trigger('click')
  ledger.createPlan.mockResolvedValue({ ...plan(), id: 'bound', name: '账号预算', account_id: 'main' })
  await save(wrapper, '账号预算')
  expect(ledger.createPlan).toHaveBeenCalledWith(expect.objectContaining({ accountId: 'main', version: 'daihao', expectedUserId: 'user-a' }))

  const legacy = { ...plan(), id: 'legacy', account_id: null }
  ledger.listPlans.mockResolvedValue([legacy])
  ledger.getPlan.mockResolvedValue(legacy)
  ledger.updatePlan.mockResolvedValue({ ...legacy, name: '改名' })
  await wrapper.get('.plan-status').trigger('click')
  await flushPromises()
  expect(ledger.listPlans).toHaveBeenLastCalledWith({ accountId: 'main', version: 'daihao' })
  const list = wrapper.getComponent(PlanListDialog)
  expect(document.body.textContent).toContain('当前账号方案')
  expect(document.body.textContent).toContain('未归属账号的旧方案（保存后归入当前账号）')
  list.vm.$emit('rename', legacy, '改名')
  await flushPromises()
  expect(ledger.updatePlan).toHaveBeenCalledWith('legacy', expect.objectContaining({ name: '改名', expectedUserId: 'user-a' }))
  expect(ledger.updatePlan.mock.lastCall[1]).not.toHaveProperty('accountId')
  wrapper.unmount()
})

it('switching accounts ignores an earlier account plan response', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  withGameAccounts()
  const wrapper = render()
  await flushPromises()
  const pending = deferred()
  ledger.getPlan.mockReturnValueOnce(pending.promise)
  await wrapper.get('.plan-status').trigger('click')
  await flushPromises()
  wrapper.getComponent(PlanListDialog).vm.$emit('load', { id: 'old', version: 'daihao' })
  activeAccount.set('other')
  await flushPromises()
  pending.resolve({ ...plan(), id: 'old', account_id: 'main' })
  await flushPromises()
  expect(wrapper.findComponent(PlanListDialog).exists()).toBe(false)
  expect(wrapper.get('.mobile-bar-total').text()).toBe('¥0.00')
  await wrapper.get('.plan-status').trigger('click')
  await flushPromises()
  expect(ledger.listPlans).toHaveBeenLastCalledWith({ accountId: 'other', version: 'ru' })
  wrapper.unmount()
})

it('existing catalog IDs use saved price, points and draws and preserve the snapshot on resave', async () => {
  const wrapper = render()
  await loadLocal(wrapper, plan())
  expect(total(wrapper)).toBe('¥42.00')
  expect(wrapper.get('.wb-metric-v').text()).toBe('6抽')
  expect(wrapper.get('.wb-metric:nth-child(2) strong').text()).toBe('19')
  expect(wrapper.get('.cart-receipt-desktop').text()).toContain('daihao存档礼包')
  expect(wrapper.get('.crow.is-selected').text()).toContain('daihao存档礼包')
  await save(wrapper, '快照再次保存')
  const saved = JSON.parse(localStorage.getItem('yh_ledger_plans'))[0]
  expect(saved.cart_items[0].package_snapshot).toMatchObject({ price_usd: 2, points: 5, draws: 2 })
  expect(saved.cart_items[0].quantity).toBe(3)
})

it('loading the other game retains removed packages and each game owns its overwrite identity', async () => {
  const daihao = plan('daihao', { missing: true }), ru = plan('ru', { missing: true })
  localStorage.setItem('yh_ledger_plans', JSON.stringify([daihao, ru]))
  const wrapper = render()
  await loadLocal(wrapper, daihao)
  await loadLocal(wrapper, ru)
  expect(total(wrapper)).toBe('¥9.00')
  await switchGame(wrapper, 0)
  expect(total(wrapper)).toBe('¥42.00')
  expect(wrapper.get('.cart-receipt-desktop').text()).toContain('daihao存档礼包')
  await save(wrapper, '代号鸢覆盖', true)
  const records = JSON.parse(localStorage.getItem('yh_ledger_plans'))
  expect(records).toHaveLength(2)
  expect(records.find(p => p._localId === daihao._localId)).toMatchObject({ name: '代号鸢覆盖', version: 'daihao' })
  expect(records.find(p => p._localId === ru._localId)).toMatchObject({ name: ru.name, version: 'ru' })
})

it('switching to a game without an active plan creates a new plan instead of overwriting the other game', async () => {
  const daihao = plan()
  localStorage.setItem('yh_ledger_plans', JSON.stringify([daihao]))
  const wrapper = render()
  await loadLocal(wrapper, daihao)
  await switchGame(wrapper, 1)
  await wrapper.get('.crow-stepper button:last-child').trigger('click')
  await wrapper.get('.mobile-bar-save').trigger('click')
  expect(wrapper.getComponent(PlanSaveDialog).props('existing')).toBe(false)
  wrapper.getComponent(PlanSaveDialog).vm.$emit('save', { name: '如鸢新方案', overwrite: true })
  await flushPromises()
  const records = JSON.parse(localStorage.getItem('yh_ledger_plans'))
  expect(records).toHaveLength(2)
  expect(records.find(p => p._localId === daihao._localId).version).toBe('daihao')
})

it('incomplete and negative FX retain the effective amount and block persistence/export until corrected', async () => {
  const wrapper = render()
  await loadLocal(wrapper, plan())
  await wrapper.get('.pricing-trigger').trigger('click')
  const pricing = new DOMWrapper(document.body).get('.pricing-pop')
  const input = pricing.get('.pricing-rates-grid input')
  await input.setValue('')
  expect(total(wrapper)).toBe('¥42.00')
  expect(input.attributes('aria-invalid')).toBe('true')
  await wrapper.get('.mobile-bar-save').trigger('click')
  expect(wrapper.findComponent(PlanSaveDialog).exists()).toBe(false)
  await wrapper.get('.wb-actions .wb-btn.is-ghost').trigger('click')
  expect(html2canvas).not.toHaveBeenCalled()
  await input.setValue('-1')
  expect(total(wrapper)).toBe('¥42.00')
  await input.setValue('8')
  expect(total(wrapper)).toBe('¥48.00')
  expect(pricing.find('#cart-usd-error').exists()).toBe(false)
  await input.setValue('0')
  expect(total(wrapper)).toBe('¥0.00')
})

it('search and optional ordering do not affect full receipt, quantity or persisted content', async () => {
  const wrapper = render()
  await wrapper.get('.crow-stepper button:last-child').trigger('click')
  const before = total(wrapper)
  expect(wrapper.find('.crow-cost-empty').exists()).toBe(true)
  expect(wrapper.text()).not.toContain('Infinity')
  await wrapper.get('input[type="search"]').setValue('不存在的礼包')
  await wrapper.get('.sort-select-wrap select').setValue('drawCost')
  await wrapper.get('.filter-pill').trigger('click')
  expect(wrapper.findAll('.crow')).toHaveLength(0)
  expect(wrapper.get('.catalog-empty').isVisible()).toBe(true)
  expect(total(wrapper)).toBe(before)
  await save(wrapper, '筛选不丢数量')
  expect(JSON.parse(localStorage.getItem('yh_ledger_plans'))[0].cart_items).toHaveLength(1)
  await wrapper.get('.catalog-empty button').trigger('click')
  expect(wrapper.findAll('.crow').length).toBeGreaterThan(1)
})

it('export captures explicit click-time receipt values even when the game changes during generation', async () => {
  const pending = deferred()
  const wrapper = render()
  await loadLocal(wrapper, plan())
  const download = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
  html2canvas.mockImplementationOnce(element => {
    expect(element.textContent).toContain('daihao存档礼包')
    expect(element.textContent).toContain('¥42.00')
    expect(element.querySelector('input')).toBeNull()
    return pending.promise
  })
  await wrapper.get('.wb-actions .wb-btn.is-ghost').trigger('click')
  await flushPromises()
  await switchGame(wrapper, 1)
  await wrapper.get('.wb-actions .wb-btn.is-ghost').trigger('click')
  expect(html2canvas).toHaveBeenCalledTimes(1)
  expect(document.querySelector('.cart-export-view').textContent).toContain('¥42.00')
  pending.resolve({ toDataURL: () => 'data:image/png;base64,AA' })
  await flushPromises()
  expect(download).toHaveBeenCalledTimes(1)
  expect(download.mock.instances[0].download).toBe('shopping-receipt-daihao.png')
  expect(document.querySelector('.cart-export-view')).toBeNull()
})

it('cloud overwrite targets only the active game', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  withGameAccounts()
  const wrapper = render()
  await flushPromises()
  const fixture = plan()
  ledger.getPlan.mockResolvedValue(fixture)
  await wrapper.get('.plan-status').trigger('click')
  await flushPromises()
  wrapper.getComponent(PlanListDialog).vm.$emit('load', fixture)
  await flushPromises()
  await switchGame(wrapper, 1)
  ledger.createPlan.mockResolvedValue({ ...plan('ru'), name: '如鸢云方案' })
  await save(wrapper, '如鸢云方案', true)
  expect(ledger.createPlan).toHaveBeenCalledWith(expect.objectContaining({ version: 'ru', accountId: 'other', expectedUserId: 'user-a' }))
  expect(ledger.updatePlan).not.toHaveBeenCalled()
  await switchGame(wrapper, 0)
  ledger.updatePlan.mockResolvedValue(fixture)
  await save(wrapper, '代号鸢覆盖', true)
  expect(ledger.updatePlan).toHaveBeenCalledWith(fixture.id, expect.objectContaining({ version: 'daihao', accountId: 'main', expectedUserId: 'user-a', cartItems: [expect.objectContaining({ package_snapshot: expect.objectContaining({ price_usd: 2 }) })] }))
})

it('save restores canonical custom IDs from the response before the next overwrite', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  const fixture = plan()
  fixture.cart_items = [{ content_id: 500001, quantity: 2, package_snapshot: {
    name: '云端自定义', category: '自定义', points: 5, draws: 1, limit: 10, price_usd: 2,
  } }]
  fixture.custom_packages = [{ id: 500001, name: '云端自定义', category: '自定义', points: 5, draws: 1, limit: 10, price_usd: 2 }]
  const wrapper = render()
  await loadLocal(wrapper, fixture)
  const normalized = JSON.parse(JSON.stringify(fixture))
  normalized.id = 'normalized-plan'
  normalized.custom_packages[0].id = 700001
  normalized.cart_items[0].content_id = 700001
  ledger.createPlan.mockResolvedValueOnce(normalized)
  await save(wrapper, '自定义规范化')
  expect(total(wrapper)).toBe('¥28.00')
  ledger.updatePlan.mockResolvedValueOnce(normalized)
  await save(wrapper, '自定义再次覆盖', true)
  expect(ledger.updatePlan).toHaveBeenCalledWith('normalized-plan', expect.objectContaining({
    cartItems: [expect.objectContaining({ content_id: 700001, quantity: 2 })],
    customPackages: [expect.objectContaining({ id: 700001 })],
  }))
})

it('edits made in the saving game are not replaced by an earlier save response', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  const pending = deferred()
  ledger.createPlan.mockReturnValueOnce(pending.promise)
  const wrapper = render()
  await loadLocal(wrapper, plan())
  await save(wrapper, '保存期间仍可编辑')
  await wrapper.get('.wb-initial-input').setValue('20')
  pending.resolve(plan())
  await flushPromises()
  expect(wrapper.get('.wb-initial-input').element.value).toBe('20')
  expect(wrapper.get('.wb-metric:nth-child(2) strong').text()).toBe('35')
  expect(wrapper.get('.cart-operation-message[role="status"]').text()).toContain('当前编辑内容已保留')
})

it('duplicate cloud save is single flight and late responses retain edits or a switched game', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  withGameAccounts()
  const pending = deferred()
  ledger.createPlan.mockReturnValue(pending.promise)
  const wrapper = render()
  await flushPromises()
  await loadLocal(wrapper, plan())
  await save(wrapper, '进行中方案')
  const dialog = wrapper.getComponent(PlanSaveDialog)
  dialog.vm.$emit('save', { name: '重复方案', overwrite: false })
  await switchGame(wrapper, 1)
  await wrapper.get('.crow-stepper button:last-child').trigger('click')
  const ruTotal = total(wrapper)
  pending.resolve(plan())
  await flushPromises()
  expect(ledger.createPlan).toHaveBeenCalledTimes(1)
  expect(activeAccount.id).toBe('other')
  expect(total(wrapper)).toBe(ruTotal)
  expect(wrapper.text()).not.toContain('进行中方案')
})

it('failure allows retry and a cloud response from a previous login cannot replace current state', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  ledger.createPlan.mockRejectedValueOnce(new Error('保存失败样例'))
  const wrapper = render()
  await loadLocal(wrapper, plan())
  await save(wrapper, '失败后重试')
  expect(wrapper.get('.cart-operation-message[role="alert"]').text()).toContain('保存失败样例')
  const pending = deferred()
  ledger.createPlan.mockReturnValueOnce(pending.promise)
  wrapper.getComponent(PlanSaveDialog).vm.$emit('save', { name: '失败后重试', overwrite: false })
  await flushPromises()
  auth.userInfo = { id: 'user-b' }
  await flushPromises()
  auth.userInfo = { id: 'user-a' }
  await flushPromises()
  pending.resolve({ ...plan(), name: '旧账号响应' })
  await flushPromises()
  expect(wrapper.get('.mobile-bar-total').text()).toBe('¥0.00')
  expect(wrapper.findComponent(PlanSaveDialog).exists()).toBe(false)
  expect(wrapper.text()).not.toContain('旧账号响应')
  expect(ledger.createPlan).toHaveBeenCalledTimes(2)
})

it('latest detail request wins; a detail from the previous game does not switch the current game back', async () => {
  auth.isLoggedIn = true
  auth.userInfo = { id: 'user-a' }
  withGameAccounts()
  const first = deferred(), second = deferred()
  ledger.getPlan.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)
  const wrapper = render()
  await flushPromises()
  await wrapper.get('.plan-status').trigger('click')
  await flushPromises()
  const list = wrapper.getComponent(PlanListDialog)
  list.vm.$emit('load', { id: 'first' })
  list.vm.$emit('load', { id: 'second' })
  second.resolve(plan())
  await flushPromises()
  first.resolve(plan('ru'))
  await flushPromises()
  expect(total(wrapper)).toBe('¥42.00')
  await wrapper.get('.plan-status').trigger('click')
  const late = deferred()
  ledger.getPlan.mockReturnValueOnce(late.promise)
  wrapper.getComponent(PlanListDialog).vm.$emit('load', { id: 'late' })
  await switchGame(wrapper, 1)
  late.resolve(plan())
  await flushPromises()
  expect(activeAccount.id).toBe('other')
  expect(total(wrapper)).toBe('¥0.00')
})

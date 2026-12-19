import assert from 'node:assert/strict'
import test from 'node:test'
import {
  buildCartPlanSnapshot, restoreCartPlanSnapshot, payloadFromDto, toLedgerArgs,
} from '../src/components/cart/cartPlanSnapshot.js'
import { mergePackageSnapshots } from '../src/utils/cartBudget.js'
import { defaultPricing } from '../src/utils/ledgerPricing.js'

const packages = {
  daihao: [{ id: 1, name: '超值包', category: '超值', points: 20, draws: 3, limit: 10, priceUsd: 10, sortId: 1 }],
  ru: [{ id: 1, name: '如鸢礼包', category: '其他', points: 6, draws: 1, limit: 5, priceCny: 3 }],
}
const draft = {
  name: '预算', version: 'daihao', exchangeRate: 7, initialPoints: 4,
  pricing: { ...defaultPricing(), rates: { HKD: 0.9 }, discount_percent: 95 },
  cart: { 1: 3, 500001: 2 }, builtins: packages.daihao,
  customPackages: [{
    id: 500001, name: '港币包', points: 5, draws: 1, limit: 10, extra: '额外奖励',
    priceAmount: 100, priceCurrency: 'HKD', discountEligible: false,
  }],
}
const restore = plan => restoreCartPlanSnapshot({ plan, packages, defaultExchangeRate: 6.7 })
function resave(name, source) {
  const builtins = mergePackageSnapshots(packages[source.version], source.builtinSnapshots)
  return buildCartPlanSnapshot({ ...source, name, builtins })
}

test('方案经 JSON 暂存、恢复再保存后正文不变，保留自定义币种、折扣和数量', () => {
  const body = buildCartPlanSnapshot(draft)
  const restored = restore(JSON.parse(JSON.stringify(body)))
  assert.deepEqual(restored.cart, draft.cart)
  assert.deepEqual(restored.pricing.rates, { USD: 7, HKD: 0.9 })
  assert.equal(restored.customPackages[0].discountEligible, false)
  assert.equal(restored.customPackages[0].priceAmount, 100)
  assert.equal(restored.customPackages[0].priceCurrency, 'HKD')
  assert.deepEqual(resave(draft.name, restored), body)
})

test('同 ID 调价和已下架礼包都按旧快照恢复，缺失字段才回退目录', () => {
  const plan = {
    version: 'daihao', exchange_rate: 7, initial_points: 4,
    cart_items: [
      { content_id: 1, quantity: 3, package_snapshot: { name: '旧礼包', points: 0, draws: 2, price_usd: 2 } },
      { content_id: 99001, quantity: 1, package_snapshot: { name: '下架礼包', points: 5, price_usd: 3 } },
    ],
  }
  const restored = restore(plan)
  assert.equal(restored.exchangeRate, 7)
  assert.equal(restored.builtinSnapshots[0].limit, 10)
  assert.equal(restored.builtinSnapshots[1].limit, 999)
  const saved = resave('旧方案', restored)
  assert.deepEqual(saved.cart_items.map(({ content_id, quantity, package_snapshot: pkg }) =>
    [content_id, quantity, pkg.name, pkg.price_usd, pkg.points]), [
    [1, 3, '旧礼包', 2, 0], [99001, 1, '下架礼包', 3, 5],
  ])
  assert.equal(packages.daihao[0].priceUsd, 10)
})

test('云端重新分配的自定义 ID 同时用于购物车和礼包，重命名剥离响应专用标记', () => {
  const response = buildCartPlanSnapshot(draft)
  response.custom_packages[0].id = 700001
  response.cart_items[1].content_id = 700001
  response.cart_items[1].package_snapshot.custom = true
  const restored = restore(response)
  assert.deepEqual(restored.cart, { 1: 3, 700001: 2 })
  assert.deepEqual(restored.builtinSnapshots.map(pkg => pkg.id), [1])
  const args = toLedgerArgs(resave('再次覆盖', restored))
  assert.equal(args.customPackages[0].id, 700001)
  assert.equal(args.cartItems[1].content_id, 700001)
  assert.equal(args.exchangeRate, 7)
  assert.equal(args.initialPoints, 4)
  assert.deepEqual(toLedgerArgs(payloadFromDto(response)), { ...args, name: response.name })
  assert.equal(response.cart_items[1].package_snapshot.custom, true)
})

test('两游戏同一 ID 按各自目录恢复，独立修改数量和汇率不影响原单', () => {
  const item = { content_id: 1, quantity: 1 }
  const pricing = { rates: { USD: 0 } }
  const daihao = restore({ version: 'daihao', cart_items: [item], pricing, exchange_rate: 7 })
  const ru = restore({ version: 'ru', cart_items: [item], pricing, exchange_rate: 7 })
  assert.equal(daihao.exchangeRate, 0)
  assert.equal(ru.exchangeRate, null)
  ru.cart[1] = 2
  ru.pricing.rates.USD = 8
  assert.equal(pricing.rates.USD, 0)
  assert.equal(daihao.pricing.rates.USD, 0)
  assert.equal(item.quantity, 1)
  const first = resave('代号鸢', daihao)
  const second = resave('如鸢', ru)
  assert.equal(first.cart_items[0].quantity, 1)
  assert.equal(first.cart_items[0].package_snapshot.price_usd, 10)
  assert.equal(second.cart_items[0].quantity, 2)
  assert.equal(second.cart_items[0].package_snapshot.price_cny, 3)
  assert.equal(second.exchange_rate, null)
})

test('空方案回退默认汇率和积分，零数量不生成快照', () => {
  const empty = restore({ version: 'daihao' })
  assert.equal(empty.exchangeRate, 6.7)
  assert.equal(empty.initialPoints, 0)
  assert.deepEqual(empty.cart, {})
  assert.deepEqual(empty.builtinSnapshots, [])
  assert.deepEqual(empty.customPackages, [])
  const body = resave('空方案', empty)
  assert.deepEqual(body.cart_items, [])
  assert.deepEqual(body.custom_packages, [])
  assert.deepEqual(resave('空方案', { ...empty, cart: { 1: 0 } }), body)
})

test('缺资料的礼包保留编号和数量，不虚构价格，也不影响其他礼包', () => {
  const body = buildCartPlanSnapshot({ ...draft, cart: { ...draft.cart, 999: 3, 998: 0 } })
  assert.deepEqual(body.cart_items.filter(item => !item.package_snapshot), [
    { content_id: 999, quantity: 3, package_snapshot: undefined },
  ])
  assert.deepEqual(body.cart_items.filter(item => item.package_snapshot), buildCartPlanSnapshot(draft).cart_items)
})

import { defaultPricing, pricingPayload } from '../../utils/ledgerPricing.js'

function snapshotOf(pkg, isDaihao) {
  return {
    name: pkg.name,
    category: pkg.category || '自定义',
    points: pkg.points,
    draws: pkg.draws,
    limit: pkg.limit,
    sort_id: pkg.sortId,
    extra: pkg.extra || undefined,
    price_amount: pkg.priceAmount,
    price_currency: pkg.priceCurrency,
    discount_eligible: pkg.discountEligible !== false,
    ...(isDaihao ? { price_usd: pkg.priceUsd } : { price_cny: pkg.priceCny }),
  }
}

export function buildCartPlanSnapshot({ name, version, cart, customPackages, builtins, pricing, exchangeRate, initialPoints }) {
  const isDaihao = version === 'daihao'
  const builtinIndex = new Map(builtins.map(pkg => [pkg.id, pkg]))
  const cartItems = []
  for (const [id, quantity] of Object.entries(cart)) {
    if (!(quantity > 0)) continue
    const contentId = Number(id)
    const source = customPackages.find(pkg => pkg.id === contentId) ?? builtinIndex.get(contentId)
    // 缺资料时保留原条目供草稿比对，保存前由页面拦截。
    cartItems.push({ content_id: contentId, quantity, package_snapshot: source && snapshotOf(source, isDaihao) })
  }
  return {
    pricing: pricingPayload(pricing, exchangeRate),
    name,
    version,
    exchange_rate: isDaihao ? exchangeRate : null,
    initial_points: initialPoints,
    cart_items: cartItems,
    custom_packages: customPackages.map(pkg => ({ id: pkg.id, ...snapshotOf(pkg, isDaihao) })),
  }
}

export function restoreCartPlanSnapshot({ plan, packages, defaultExchangeRate }) {
  const isDaihao = plan.version === 'daihao'
  const pricing = { ...defaultPricing(), ...plan.pricing, rates: { ...(plan.pricing?.rates || {}) } }
  const customPackages = (plan.custom_packages || []).map(pkg => ({
    id: pkg.id,
    name: pkg.name,
    category: pkg.category || '自定义',
    points: pkg.points,
    draws: pkg.draws,
    limit: pkg.limit,
    sortId: pkg.sort_id,
    extra: pkg.extra,
    priceAmount: pkg.price_amount,
    priceCurrency: pkg.price_currency,
    discountEligible: pkg.discount_eligible !== false,
    ...(isDaihao ? { priceUsd: pkg.price_usd } : { priceCny: pkg.price_cny }),
  }))
  const builtinIndex = new Map(packages[plan.version].map(pkg => [pkg.id, pkg]))
  const customIds = new Set(customPackages.map(pkg => pkg.id))
  const cart = {}
  const builtinSnapshots = []
  const items = plan.cart_items || []
  items.forEach(item => {
    const id = item.content_id
    cart[id] = item.quantity
    if (customIds.has(id)) return
    // 内置礼包优先用存档值，兼容下架和同 ID 调价。
    const snap = item.package_snapshot || {}
    const builtin = builtinIndex.get(id)
    builtinSnapshots.push({
      id,
      name: snap.name ?? builtin?.name ?? '存档礼包',
      category: snap.category || builtin?.category || '存档',
      points: snap.points ?? builtin?.points ?? 0,
      draws: snap.draws ?? builtin?.draws ?? 0,
      limit: snap.limit ?? builtin?.limit ?? 999,
      extra: snap.extra ?? builtin?.extra,
      sortId: snap.sort_id ?? builtin?.sortId,
      priceUsd: snap.price_usd ?? builtin?.priceUsd,
      priceCny: snap.price_cny ?? builtin?.priceCny,
      priceAmount: snap.price_amount,
      priceCurrency: snap.price_currency,
      discountEligible: snap.discount_eligible !== false,
      _fromSnapshot: true,
    })
  })
  return {
    version: plan.version,
    pricing,
    exchangeRate: isDaihao ? pricing.rates.USD ?? plan.exchange_rate ?? defaultExchangeRate : null,
    customPackages,
    builtinSnapshots,
    initialPoints: plan.initial_points || 0,
    cart,
  }
}

// 重命名整体回写原方案，只移除响应快照独有的 custom 标记。
export function payloadFromDto(dto) {
  return {
    name: dto.name,
    pricing: dto.pricing,
    version: dto.version,
    exchange_rate: dto.version === 'daihao' ? dto.exchange_rate : null,
    initial_points: dto.initial_points,
    cart_items: (dto.cart_items || []).map(item => {
      const snapshot = { ...item.package_snapshot }
      delete snapshot.custom
      return { content_id: item.content_id, quantity: item.quantity, package_snapshot: snapshot }
    }),
    custom_packages: dto.custom_packages || [],
  }
}

// 方案正文用 snake_case，账房接口的顶层入参用 camelCase。
export function toLedgerArgs(body) {
  return {
    name: body.name,
    pricing: body.pricing,
    version: body.version,
    exchangeRate: body.exchange_rate,
    initialPoints: body.initial_points,
    cartItems: body.cart_items,
    customPackages: body.custom_packages,
  }
}

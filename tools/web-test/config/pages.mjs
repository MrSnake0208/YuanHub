import '../lib/env.mjs'

// 手机 ≤ 767px，平板 768–1199px，桌面 ≥ 1200px。
export const VIEWPORTS = {
  desktop: { name: 'desktop', label: '桌面 (1440×900)', width: 1440, height: 900 },
  tablet: { name: 'tablet', label: '平板 (1024×768)', width: 1024, height: 768 },
  mobile: { name: 'mobile', label: '手机 (390×844)', width: 390, height: 844 },
}

// requiresAuth 表示此套件要覆盖的场景，今日一览和配队图按登录后体验收录。
export const PAGES = [
  { id: 'cart', path: '/cart', label: '广陵账房', requiresAuth: false },
  { id: 'stronghold', path: '/stronghold', label: '据点速查', requiresAuth: false },
  { id: 'works', path: '/works', label: '作业广场', requiresAuth: false },
  { id: 'changelog', path: '/changelog', label: '更新日志', requiresAuth: false },
  { id: 'demo', path: '/demo', label: '养成规划演示', requiresAuth: false },
  { id: 'login', path: '/login', label: '登录页', requiresAuth: false },
  { id: 'today', path: '/', label: '今日一览', requiresAuth: true },
  { id: 'operator', path: '/operator', label: '密探名册', requiresAuth: true },
  { id: 'inventory', path: '/inventory', label: '库存', requiresAuth: true },
  { id: 'star', path: '/star', label: '我的星石', requiresAuth: true },
  { id: 'calendar', path: '/calendar', label: '活动日历', requiresAuth: true },
  { id: 'bonds', path: '/bonds', label: '羁绊图鉴', requiresAuth: true },
  { id: 'achievement', path: '/achievement', label: '成就档案', requiresAuth: true },
  { id: 'battle-images', path: '/tools/battle-images', label: '配队与操作图', requiresAuth: true },
]

function select(items, key, variable) {
  const choices = (process.env[variable] || '').split(',').map(value => value.trim()).filter(Boolean)
  if (!choices.length) return items
  for (const choice of choices) {
    if (!items.some(item => item[key] === choice)) throw new Error(`${variable} 含未知值：${choice}`)
  }
  return items.filter(item => choices.includes(item[key]))
}

export function selectPages() {
  const scope = process.env.SWEEP_SCOPE?.trim() || 'all'
  if (!['public', 'auth', 'all'].includes(scope)) throw new Error('SWEEP_SCOPE 仅支持 public、auth、all')
  const pages = select(PAGES, 'id', 'PAGES').filter(item => scope === 'all' || item.requiresAuth === (scope === 'auth'))
  if (!pages.length) throw new Error('PAGES 与 SWEEP_SCOPE 的交集为空')
  return pages
}

export function selectViewports() {
  return select(Object.values(VIEWPORTS), 'name', 'VIEWPORTS')
}

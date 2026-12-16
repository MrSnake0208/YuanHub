import { reactive } from 'vue'
import { beta } from '../store/beta.js'
import { betaLandingFor, safeBetaRedirect } from '../utils/betaAccess.js'
import { createRouter, createWebHistory, START_LOCATION } from 'vue-router'
import { routes } from './routes.js'
import { scrollBehavior } from './scrollBehavior.js'
import { siteTitle } from '../config/site.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { isFeatureAccessible } from '@/utils/featureAccess.js'
import { isAssetLoadError } from '@/utils/assetLoadError.js'
import { auth, init as authInit } from '@/store/auth.js'
import { isRouteAccessAllowed, needsAdminAccess } from '@/utils/routeAccess.js'
import { isNavigationCancelled } from '@/utils/navigationCancellation.js'
import { refreshSubscribedNotifications } from '@/store/notificationRealtime.js'
import { refreshSubscribedFeedbackUnread } from '@/store/feedbackUnread.js'
import { markItemCatalogNavigation } from '@/store/itemCatalog.js'
import { captureShareEntry, retainCurrentShare } from '@/composables/useShareEntry.js'
import { cleanSharePath } from '@/utils/shareLink.js'

if (window.takeShareEntry) {
  const clean = captureShareEntry(window.takeShareEntry())
  if (clean && clean !== location.pathname) history.replaceState(null, '', clean)
}

const router = createRouter({
  history: createWebHistory(),
  routes,
  scrollBehavior,
})

// 全站路由加载状态：仅真实路径切换时展示，初次进入及 query/hash 更新不打断用户。
export const routeLoadingState = reactive({ active: false })
const trackedNavigations = new WeakSet()
let pendingNavigations = 0
let loadingStartedAt = 0
let loadingEndTimer = null

function beginRouteLoading(to, from) {
  if (!from.matched.length || to.path === from.path) return
  trackedNavigations.add(to)
  pendingNavigations += 1
  if (loadingEndTimer) clearTimeout(loadingEndTimer)
  if (!routeLoadingState.active) loadingStartedAt = Date.now()
  routeLoadingState.active = true
}

function finishRouteLoading(to, force = false) {
  if (force) {
    pendingNavigations = 0
  } else {
    if (!trackedNavigations.has(to)) return
    trackedNavigations.delete(to)
    pendingNavigations = Math.max(0, pendingNavigations - 1)
    if (pendingNavigations > 0) return
  }

  const elapsed = Date.now() - loadingStartedAt
  const delay = Math.max(140, 280 - elapsed)
  if (loadingEndTimer) clearTimeout(loadingEndTimer)
  loadingEndTimer = setTimeout(() => {
    if (pendingNavigations === 0) routeLoadingState.active = false
  }, delay)
}

// 放在权限守卫前面，让异步登录态恢复和懒加载组件都能获得即时反馈。
router.beforeEach((to, from) => {
  const clean = captureShareEntry(to.fullPath)
  if (clean) {
    if (location.pathname + location.search + location.hash === to.fullPath) {
      history.replaceState(null, '', clean)
    }
    return { path: clean, replace: true, force: true }
  }
  for (const key of ['redirect', 'from']) {
    const value = to.query[key]
    if (value && /share|%[a-f\d]{2}/i.test(String(value))) {
      const safe = safeBetaRedirect(value)
      if (value !== safe) return { path: to.path, query: { ...to.query, [key]: safe }, replace: true }
    }
  }
  beginRouteLoading(to, from)
})

// 首次导航前恢复登录态。
//
// authInit() 只保证「登录态」可用（模块加载期已同步从 localStorage 恢复），
// 管理权限是后台异步加载的，因此首次导航不会再被 /v1/admin/access/me 阻塞。
// 需要管理权限的路由在下面显式等待权限结果，不存在权限绕过。
let authReady = false
export async function authGuard(to, from, next) {
  if (!authReady) {
    await authInit()
    authReady = true
  }
  if (isNavigationCancelled(to)) return next(false)
  const authed = !!(auth.accessToken && auth.userInfo)
  const navigationUserId = authed ? auth.userInfo.id : null
  const requiresAuth = to.meta && to.meta.requiresAuth
  const feature = to.meta && to.meta.feature

  if (feature && !isFeatureEnabled(feature)) {
    if ((feature === FEATURE_KEYS.BATTLE_IMAGES || feature === FEATURE_KEYS.YEAR_REVIEW) && authed &&
        (!auth.adminAccessLoaded || auth.adminAccessLoading || auth.adminAccessError)) {
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (isNavigationCancelled(to) || !auth.accessToken || auth.userInfo?.id !== navigationUserId) return next(false)
    }
    if (!isFeatureAccessible(feature, auth)) return next(to.meta.featureFallback || '/cart')
  }

  beta.setIdentity(authed ? auth.userInfo.id : '')
  if (to.meta?.requiresBeta) {
    const confirmed = authed
      ? beta.personalLoaded && beta.canUseBetaFeatures
      : beta.campaign?.accessMode === 'OPEN' && !beta.publicError
    if (confirmed) void beta.refresh({ silent: true })
    else await beta.refresh()
    if (isNavigationCancelled(to) || (auth.accessToken && auth.userInfo ? auth.userInfo.id : null) !== navigationUserId) return next(false)
    if (authed) {
      if (!beta.canUseBetaFeatures) return next(betaLandingFor(to.fullPath))
    } else if (beta.campaign?.accessMode !== 'OPEN' || beta.publicError) {
      return next(betaLandingFor(to.fullPath))
    }
  }
  if (requiresAuth && !authed) {
    // 未登录访问受保护页 → 去登录，带 redirect 回跳
    return next({ path: '/login', query: { redirect: to.fullPath } })
  }

  // 只有真正需要管理权限的路由才等待 /v1/admin/access/me。
  // 普通页面（/、/today、/cart…）不走这个分支，首屏不会被权限接口拖住。
  if (needsAdminAccess(to.meta)) {
    if (!isRouteAccessAllowed(to.meta, auth.adminAccess, auth.adminAccessError)) {
      // refreshAdminAccess 内部单飞：init() 已发起时这里只会复用同一个请求。
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (isNavigationCancelled(to) || !auth.accessToken || auth.userInfo?.id !== navigationUserId) return next(false)
    }
    if (!isRouteAccessAllowed(to.meta, auth.adminAccess, auth.adminAccessError)) {
      return next({ path: '/forbidden', query: {
        from: to.fullPath,
        reason: auth.adminAccessError ? 'admin-unavailable' : 'admin-required'
      } })
    }
  }

  const authPages = ['/login', '/register', '/forgot']
  if (authed && authPages.includes(to.path)) {
    // 已登录访问登录/注册/找回 → 回首页
    return next(safeBetaRedirect(to.query.redirect))
  }
  next()
}

router.beforeEach(authGuard)

router.afterEach((to, from, failure) => {
  if (!failure) retainCurrentShare(to.path)
  if (to.meta.title) document.title = siteTitle(to.meta.title)
  finishRouteLoading(to)
  if (!failure && to.path !== from.path) {
    void refreshSubscribedNotifications()
    void refreshSubscribedFeedbackUnread()
    markItemCatalogNavigation()
  }
})

// 懒加载页面文件加载失败（常见于部署更新后旧 chunk 已被替换）时，
// 整页跳转到目标路由，让浏览器重新拉取最新的入口 HTML 与资源。
// 30 秒内同一目标只重载一次，避免「重载后仍失败」造成的循环刷新。
const ROUTE_ASSET_RELOAD_KEY = '__yh_route_asset_reload'
try {
  const previous = JSON.parse(sessionStorage.getItem(ROUTE_ASSET_RELOAD_KEY) || 'null')?.href
  if (previous && cleanSharePath(previous) && previous !== cleanSharePath(previous)) sessionStorage.removeItem(ROUTE_ASSET_RELOAD_KEY)
} catch { /* 受限存储无需恢复 */ }
const ROUTE_ASSET_RELOAD_WINDOW = 30000
let routeAssetReloadedHref = ''
let routeAssetReloadedAt = 0

function hasRecentlyReloadedRoute(href) {
  const now = Date.now()
  let stamp = null
  try {
    stamp = JSON.parse(sessionStorage.getItem(ROUTE_ASSET_RELOAD_KEY) || 'null')
  } catch { /* 存储不可用或内容异常时按「未重载过」处理，由模块内变量兜底。 */ }
  if (stamp && stamp.href === href && now - stamp.at < ROUTE_ASSET_RELOAD_WINDOW) return true
  return routeAssetReloadedHref === href && now - routeAssetReloadedAt < ROUTE_ASSET_RELOAD_WINDOW
}

function reloadRouteOnAssetError(to) {
  const href = cleanSharePath(to.fullPath) || router.resolve(to).href
  if (hasRecentlyReloadedRoute(href)) return
  routeAssetReloadedHref = href
  routeAssetReloadedAt = Date.now()
  try {
    sessionStorage.setItem(ROUTE_ASSET_RELOAD_KEY, JSON.stringify({ href, at: routeAssetReloadedAt }))
  } catch { /* 存储不可用时仍以模块内变量保证只跳一次。 */ }
  window.location.assign(href)
}

router.onError((error, to, from) => {
  finishRouteLoading(null, true)
  // 首屏初始导航的资源失败由 index.html 的启动恢复负责：router.isReady() 拒绝后
  // recovery.fail(true) 会整页重载一次。这里若再跳转，两套重载会互相竞争，
  // 且重载地址带 __yh_boot 参数，与首次记录的 href 不同，还会绕过 30 秒防循环。
  if (from === START_LOCATION) return
  if (to && isAssetLoadError(error)) reloadRouteOnAssetError(to)
})

export default router

import { reactive, watch } from 'vue'
import { beta } from '../store/beta.js'
import { betaLandingFor, safeBetaRedirect } from '../utils/betaAccess.js'
import { createRouter, createWebHistory, isNavigationFailure, NavigationFailureType, START_LOCATION } from 'vue-router'
import { routes } from './routes.js'
import { withPrefetch } from './prefetch.js'
import { scrollBehavior } from './scrollBehavior.js'
import { siteTitle } from '../config/site.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { canPreviewFeature } from '@/utils/featureAccess.js'
import { canAccessYearReview } from '@/pages/year-review/window.js'
import { isAssetDownloadError, isAssetLoadError } from '@/utils/assetLoadError.js'
import { auth, init as authInit } from '@/store/auth.js'
import { isRouteAccessAllowed, needsAdminAccess } from '@/utils/routeAccess.js'
import { isNavigationCancelled } from '@/utils/navigationCancellation.js'
import { refreshSubscribedNotifications } from '@/store/notificationRealtime.js'
import { refreshSubscribedFeedbackUnread } from '@/store/feedbackUnread.js'
import { markItemCatalogNavigation } from '@/store/itemCatalog.js'
import { cleanSharePath, parseShareLink, shareRoute } from '@/utils/shareLink.js'

const router = createRouter({
  history: createWebHistory(),
  routes: routes.map(withPrefetch),
  scrollBehavior,
})

watch(() => auth.isClosing, closing => {
  const current = router.currentRoute.value
  if (closing && current.name !== 'login' && current.name !== 'account-closure') {
    void router.replace('/account/closure')
  }
})

// 全站路由加载状态：仅真实路径切换时展示，初次进入及 query/hash 更新不打断用户。
export const routeLoadingState = reactive({ active: false, message: '', retrying: false })
let currentNavigation = null
const retryTargets = new WeakSet()
let failedRoute = null
let loadingStartedAt = 0
let loadingEndTimer = null

export function dismissRouteError() {
  failedRoute = null
  routeLoadingState.message = ''
  routeLoadingState.retrying = false
}

function beginRouteLoading(to, from) {
  // 重试同样经过全部守卫。保留本次导航的身份，避免再次失败时递归重试。
  if ((routeLoadingState.retrying && failedRoute?.href === to.fullPath) || retryTargets.has(to.redirectedFrom)) {
    retryTargets.add(to)
  }
  dismissRouteError()
  currentNavigation = to
  if (loadingEndTimer) clearTimeout(loadingEndTimer)
  if (!from.matched.length || to.path === from.path) {
    routeLoadingState.active = false
    return
  }
  if (!routeLoadingState.active) loadingStartedAt = Date.now()
  routeLoadingState.active = true
}

function finishRouteLoading(to) {
  if (to !== currentNavigation) return
  currentNavigation = null
  if (!routeLoadingState.active) return
  const elapsed = Date.now() - loadingStartedAt
  const delay = Math.max(140, 280 - elapsed)
  if (loadingEndTimer) clearTimeout(loadingEndTimer)
  loadingEndTimer = setTimeout(() => {
    if (!currentNavigation) routeLoadingState.active = false
  }, delay)
}

// 放在权限守卫前面，让异步登录态恢复和懒加载组件都能获得即时反馈。
router.beforeEach((to, from) => {
  beginRouteLoading(to, from)
  if (from === START_LOCATION) window.yuanhubStartup?.setStage?.('正在确认账号状态')
  if (to.params.token && cleanSharePath(to.path)) {
    const target = parseShareLink(to.fullPath)
    if (target) return { ...shareRoute(target), hash: '#code=' + target.token, replace: true }
    return { path: cleanSharePath(to.path), replace: true }
  }
  for (const key of ['redirect', 'from']) {
    const value = to.query[key]
    if (value && /share|%[a-f\d]{2}/i.test(String(value))) {
      const safe = safeBetaRedirect(value)
      if (value !== safe) return { path: to.path, query: { ...to.query, [key]: safe }, replace: true }
    }
  }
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
  if (authed && auth.isClosing && to.name !== 'account-closure') return next('/account/closure')
  const navigationUserId = authed ? auth.userInfo.id : null
  const requiresAuth = to.meta && to.meta.requiresAuth
  const feature = to.meta && to.meta.feature

  const restrictedReview = feature === FEATURE_KEYS.YEAR_REVIEW && authed && !canAccessYearReview(auth, to.query.year)
  if (restrictedReview || (feature && !isFeatureEnabled(feature))) {
    if ((feature === FEATURE_KEYS.BATTLE_IMAGES || feature === FEATURE_KEYS.YEAR_REVIEW) && authed &&
        (!auth.adminAccessLoaded || auth.adminAccessLoading || auth.adminAccessError)) {
      await auth.refreshAdminAccess({ suppressErrors: true })
      if (isNavigationCancelled(to) || !auth.accessToken || auth.userInfo?.id !== navigationUserId) return next(false)
    }
    if (!canPreviewFeature(feature, auth)) return next(to.meta.featureFallback || '/cart')
  }

  beta.setIdentity(authed ? auth.userInfo.id : '')
  if (to.meta?.requiresBeta) {
    if (!authed && to.name === 'today') return next()
    const confirmed = authed
      ? beta.personalLoaded && beta.canUseBetaFeatures
      : beta.campaign?.accessMode === 'OPEN' && !beta.publicError
    const remembered = () => authed && !needsAdminAccess(to.meta) && beta.canDisplayRemembered()
    if (confirmed || remembered()) void beta.refresh({ silent: true })
    else await beta.refresh()
    if (isNavigationCancelled(to) || (auth.accessToken && auth.userInfo ? auth.userInfo.id : null) !== navigationUserId) return next(false)
    if (authed) {
      if (!beta.canUseBetaFeatures && !remembered()) return next(betaLandingFor(to.fullPath))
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
router.beforeEach((_to, from) => {
  if (from === START_LOCATION) window.yuanhubStartup?.setStage?.('正在加载页面内容')
})

router.afterEach((to, from, failure) => {
  // 重复点击当前地址不会经过 beforeEach，但已取代未完成的导航。
  if (isNavigationFailure(failure, NavigationFailureType.duplicated)) beginRouteLoading(to, from)
  if (!failure && to.meta.title) document.title = siteTitle(to.meta.title)
  finishRouteLoading(to)
  if (!failure && to.path !== from.path) {
    void refreshSubscribedNotifications()
    void refreshSubscribedFeedbackUnread()
    markItemCatalogNavigation()
  }
})

// 玩家重试仍遇到明确的下载错误时，同一目标 30 秒内最多整页恢复一次。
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

export async function retryRouteLoad() {
  if (!failedRoute || routeLoadingState.retrying) return
  if (navigator.onLine === false) {
    routeLoadingState.message = '当前处于离线状态，联网后请重试。'
    return
  }
  const attempt = failedRoute
  const { href, downloadFailed } = attempt
  // 离开确认只覆盖当时的草稿。等待下载时若又有输入，留在原页重新确认。
  let edited = false
  const markEdited = () => { edited = true }
  document.addEventListener('input', markEdited, { capture: true, once: true })
  routeLoadingState.retrying = true
  try {
    // 重走离开确认、资格检查和路由加载。取消或被其他导航接替时不再恢复。
    await router.push(href)
  } catch (error) {
    const sameTarget = failedRoute && failedRoute !== attempt && failedRoute.error === error && failedRoute.href === href
    if (sameTarget && !edited && downloadFailed && isAssetDownloadError(error) &&
        navigator.onLine !== false && !hasRecentlyReloadedRoute(href)) {
      reloadRouteOnAssetError(href)
    }
  } finally {
    document.removeEventListener('input', markEdited, true)
    if (failedRoute === attempt) {
      routeLoadingState.retrying = false
      routeLoadingState.message ||= '未能打开页面，请重试。'
    }
  }
}

function reloadRouteOnAssetError(href) {
  if (new URL(href, location.href).origin !== location.origin) return
  routeAssetReloadedHref = href
  routeAssetReloadedAt = Date.now()
  try {
    sessionStorage.setItem(ROUTE_ASSET_RELOAD_KEY, JSON.stringify({ href, at: routeAssetReloadedAt }))
  } catch { /* 存储不可用时仍以模块内变量保证只跳一次。 */ }
  window.location.assign(href)
}

router.onError((error, to, from) => {
  if (!to || currentNavigation !== to) return
  finishRouteLoading(to)
  // 首屏初始导航的资源失败由 index.html 的启动恢复负责：router.isReady() 拒绝后
  // recovery.fail(true) 会整页重载一次。这里若再跳转，两套重载会互相竞争，
  // 且重载地址带 __yh_boot 参数，与首次记录的 href 不同，还会绕过 30 秒防循环。
  if (from === START_LOCATION) return
  const href = cleanSharePath(to.fullPath) || router.resolve(to).href
  const downloadFailed = isAssetDownloadError(error)
  failedRoute = { href, error, downloadFailed }
  if (navigator.onLine === false) routeLoadingState.message = '当前处于离线状态，联网后请重试。'
  else if (!isAssetLoadError(error)) routeLoadingState.message = '切换页面失败，请重试。'
  else if (hasRecentlyReloadedRoute(href)) routeLoadingState.message = '页面资源仍未加载，请稍后重试。'
  else if (downloadFailed && !retryTargets.has(to)) void retryRouteLoad()
  else routeLoadingState.message = '页面资源加载失败，请重试。'
})

export default router

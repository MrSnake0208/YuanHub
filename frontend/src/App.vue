<template>
  <VersionUpdateBanner v-if="isWebBuild" />
  <SiteNoticeBanner v-if="isWebBuild" />
  <BrowserCompatBanner v-if="isWebBuild" />
  <CalendarReminderDialog v-if="!closureView && isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR)" />
  <a class="skip-link" href="#main-content" @click="skipShareHeader">跳到主要内容</a>
  <Transition name="route-loader">
    <div
      v-if="routeLoadingState.active"
      class="route-loading"
      role="progressbar"
      aria-label="正在切换页面"
    >
      <span class="route-loading-bar" aria-hidden="true"></span>
    </div>
  </Transition>
  <div v-if="routeLoadingState.message && !modalFocusState.active" class="route-load-error" role="alert">
    <span>{{ routeLoadingState.message }}</span>
    <button type="button" :disabled="routeLoadingState.retrying" @click="retryRouteLoad">重试</button>
    <button type="button" @click="dismissRouteError">关闭</button>
  </div>
  <div v-else-if="updateWarning && !warningDismissed && !modalFocusState.active" class="route-load-error" role="alert">
    <span>{{ updateWarning }}</span>
    <button v-if="readRetryAvailable || catalogWarning || betaUnavailable" type="button" @click="retryUpdates">重试</button>
    <button type="button" @click="dismissUpdateWarning">关闭</button>
  </div>
  <IslandSidebar v-if="showSidebar" />
  <RouterView v-slot="{ Component }">
    <Transition name="fade" mode="out-in" @leave="(_, done) => nextTick(done)">
      <component :is="Component" v-bind="route.name === 'cart' ? { reportCatalogWarning } : {}" />
    </Transition>
  </RouterView>
  <BackToTop />
  <AccountEventToasts v-if="!closureView && (eventPreview || auth.isLoggedIn)"
    :key="JSON.stringify([auth.userInfo?.id || auth.userInfo?.userId || auth.userInfo?.user_id, activeAccount.id])" :preview-enabled="eventPreview" />
  <ServiceSlowNotice v-if="isWebBuild && isFeatureEnabled(FEATURE_KEYS.SERVICE_SLOW_NOTICE)" />
  <BetaCommunityDialog v-if="BetaCommunityDialog" />
  <div v-else-if="betaCommunity.visible" class="route-load-error" :role="communityFailed ? 'alert' : 'status'" @keydown.esc="betaCommunity.close()">
    <span>内测交流群{{ communityFailed ? '加载失败。' : '加载中…' }}</span>
    <button v-if="communityFailed" type="button" @click="loadCommunity">重试</button>
    <button type="button" @click="betaCommunity.close()">取消</button>
  </div>
  <!-- 全站自定义弹窗（alert / confirm / choice / prompt），Teleport 到 body -->
  <AppDialog />
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, shallowRef, watch } from 'vue'
import { accountChoices, clearChoices, refreshChoices } from '@/store/accountChoices.js'
import { clearAllReadCache, readRetryAvailable, readWarning, retryReads } from '@/api/readCache.js'
import { useRoute, useRouter } from 'vue-router'
import AppDialog from '@/components/AppDialog.vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import BackToTop from '@/components/BackToTop.vue'
import ServiceSlowNotice from '@/components/ServiceSlowNotice.vue'
import VersionUpdateBanner from '@/components/VersionUpdateBanner.vue'
import BrowserCompatBanner from '@/components/BrowserCompatBanner.vue'
import SiteNoticeBanner from '@/components/SiteNoticeBanner.vue'
import CalendarReminderDialog from '@/components/calendar/CalendarReminderDialog.vue'
import AccountEventToasts from '@/components/AccountEventToasts.vue'
import { useLazyComponent } from '@/composables/useLazyComponent.js'
import { subscribeBetaAccessBlocked } from '@/api/request.js'
import { auth } from '@/store/auth.js'
import { beta } from '@/store/beta.js'
import { betaCommunity } from '@/store/betaCommunity.js'
import { startNotificationRealtime } from '@/store/notificationRealtime.js'
import { needsAdminAccess } from '@/utils/routeAccess.js'
import { betaLandingFor } from '@/utils/betaAccess.js'
import { canAccessBattleImages } from '@/utils/featureAccess.js'
import { activeAccount } from '@/store/activeAccount.js'
import { modalFocusState } from '@/composables/useModalFocus.js'
import { dialog } from '@/utils/dialog.js'
import { stopAccountEventStream, subscribeAccountEvents, syncAccountEventStream } from '@/store/accountEvents.js'
import { dismissRouteError, retryRouteLoad, routeLoadingState } from '@/router/index.js'
import { operatorUpdateFromEvent } from '@/utils/operatorEvents.js'
import { readActiveOperatorTab } from '@/utils/operatorTabs.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'

const isWebBuild = import.meta.env.MODE !== 'android'
const eventPreview = import.meta.env.DEV && new URLSearchParams(location.search).get('event_preview') === '1'
const { component: BetaCommunityDialog, load: loadCommunity, failed: communityFailed } =
  useLazyComponent(() => import('@/components/beta/BetaCommunityDialog.vue'))
watch(() => betaCommunity.visible, visible => {
  if (visible) void loadCommunity()
}, { immediate: true })
let stopWatch = null
let stopEventPrompt = null
let stopBetaAccessPrompt = null
let stopBetaSubscription = null
let stopNotificationUnread = null
let stopIdentityWatch = null
let stopAccessWatch = null
let stopCommunityWatch = null
let monitorPromptPending = false
let betaAccessPromptPending = false
let betaAccessPromptCooldownUntil = 0
const MONITOR_DISMISSED_KEY = 'yuanhub:operator-monitor-prompt-dismissed:v1'
const BETA_ACCESS_PROMPT_COOLDOWN_MS = 3_000
const router = useRouter()
const route = useRoute()
const closureView = computed(() => auth.isClosing || route.name === 'account-closure')
const catalogWarning = shallowRef(null)
function reportCatalogWarning(warning) {
  catalogWarning.value = warning
}
const warningDismissed = shallowRef(false)
const betaUnavailable = computed(() => beta.personalTemporaryFailure && beta.canDisplayRemembered() &&
  (route.meta.requiresBeta || route.name === 'cart'))
const updateWarning = computed(() => catalogWarning.value?.message || readWarning.value ||
  (betaUnavailable.value ? '暂未更新，显示的是上次内容' : ''))
watch([() => route.path, () => auth.userInfo?.id, () => !!updateWarning.value], () => { warningDismissed.value = false })

function dismissUpdateWarning() {
  warningDismissed.value = true
  readWarning.value = ''
}

function retryUpdates() {
  if (beta.userId) void beta.refresh({ force: true, silent: true, manual: true })
  void catalogWarning.value?.retry()
  retryReads()
}

const showSidebar = computed(() => route.matched.length && route.meta.sidebar !== false &&
  (route.name !== 'battle-images' || canAccessBattleImages(auth, beta)))

function skipShareHeader(event) {
  if (!['operator-share', 'star-share'].includes(route.name)) return
  const main = document.getElementById('main-content')
  if (!main) return
  event.preventDefault()
  main.tabIndex = -1
  main.focus({ preventScroll: true })
  main.scrollIntoView()
}

const CHOICES_DISMISSED_KEY = 'yuanhub:choices-dismissed:v1'
let choicesDismissed = false
try { choicesDismissed = sessionStorage.getItem(CHOICES_DISMISSED_KEY) === '1' } catch { /* 存储不可用时仅在当前页面记住选择。 */ }

function checkChoices() { if (!document.hidden && !closureView.value) void refreshChoices(auth) }

async function onChoicesRequired(event) {
  checkChoices()
  if (event.detail === 'purpose_review_required' || choicesDismissed) return
  if (dialog._state.visible || modalFocusState.active || betaCommunity.visible) return
  if (['profile', 'operator-share', 'star-share'].includes(route.name)) return
  const confirmed = await dialog.confirm({
    title: '需要先确认用户协议',
    message: '确认后可以继续使用同步、分享和工具连接。',
    confirmText: '去确认',
    cancelText: '稍后'
  })
  if (confirmed) {
    await router.push('/user/profile#account-choices')
  } else {
    choicesDismissed = true
    try { sessionStorage.setItem(CHOICES_DISMISSED_KEY, '1') } catch { /* 保留内存标记。 */ }
  }
}

watch([() => auth.userInfo?.id, () => auth.accessToken, () => auth.endingSession, closureView], () => {
  clearChoices()
  checkChoices()
}, { immediate: true })
watch(() => accountChoices.value?.state?.restricted, blocked => {
  if (blocked) clearAllReadCache()
})
function resetMonitorPromptForFreshNavigation() {
  try {
    const navigation = performance.getEntriesByType('navigation')[0]
    // 新 tab / 新窗口通常是 navigate；同一 tab 刷新是 reload，应继续保留本次选择。
    if (navigation && navigation.type === 'navigate') sessionStorage.removeItem(MONITOR_DISMISSED_KEY)
  } catch (_) { /* performance/sessionStorage may be unavailable */ }
}

function monitorPromptDismissed() {
  try {
    return sessionStorage.getItem(MONITOR_DISMISSED_KEY) === '1'
  } catch (_) {
    return false
  }
}

function dismissMonitorPromptForSession() {
  try { sessionStorage.setItem(MONITOR_DISMISSED_KEY, '1') } catch (_) { /* sessionStorage may be unavailable */ }
}

function isOperatorWorkspaceTab() {
  const activeTab = readActiveOperatorTab()
  return route.path === '/operator' && (activeTab === 'catalog' || activeTab === 'current')
}

async function promptBetaAccess(error, ownerId) {
  const isRequestOwner = () => auth.isLoggedIn && String(auth.userInfo?.id || '') === ownerId
  if (error.status !== 403 || error.code !== 'beta_access_required' || !isRequestOwner()) return
  if (route.name === 'beta' || route.path === '/beta' || route.meta?.requiresBeta) return
  if (betaAccessPromptPending || Date.now() < betaAccessPromptCooldownUntil || dialog._state.visible || betaCommunity.visible) return

  betaAccessPromptPending = true
  const from = route.fullPath
  try {
    const confirmed = await dialog.confirm({
      title: '需要内测资格',
      message: '这个操作需要内测资格。报名不需要审核，名额满了会自动候补。',
      confirmText: '立即前往',
      cancelText: '暂不'
    })
    if (confirmed && isRequestOwner() && route.fullPath === from) {
      await router.push(betaLandingFor(from))
    }
  } finally {
    betaAccessPromptCooldownUntil = Date.now() + BETA_ACCESS_PROMPT_COOLDOWN_MS
    betaAccessPromptPending = false
  }
}

async function promptOperatorMonitor(message) {
  if (!beta.canUseBetaFeatures) return
  const update = operatorUpdateFromEvent(message)
  if (!update || update.preview || isOperatorWorkspaceTab() || monitorPromptPending || monitorPromptDismissed() || dialog._state.visible || betaCommunity.visible) return
  monitorPromptPending = true
  try {
    const result = await dialog.choose({
      title: '收到密探更新',
      message: 'MaaYuan 已为殿下同步一位密探的资料。要现在查看更新吗？',
      choices: [
        { value: 'catalog', label: '去密探图鉴', description: '查看刚刚同步的密探资料', tone: 'primary' },
        { value: 'current', label: '去养成总览', description: '查看这位密探的养成状态', tone: 'secondary' },
        { value: 'stay', label: '暂不跳转', description: '继续留在当前页面', tone: 'quiet' }
      ],
      checkboxLabel: '本标签页内不再询问是否跳转',
      type: 'info'
    })
    if (result && result.checked) dismissMonitorPromptForSession()
    if (!result || (result.value !== 'catalog' && result.value !== 'current')) return
    await router.push({
      path: '/operator',
      query: {
        tab: result.value,
        focus: update.operatorId || undefined,
        effect: update.effect || undefined
      }
    })
  } finally {
    monitorPromptPending = false
  }
}

onMounted(function () {
  window.addEventListener('yuanhub:choices-required', onChoicesRequired)
  document.addEventListener('visibilitychange', checkChoices)
  resetMonitorPromptForFreshNavigation()
  stopBetaAccessPrompt = subscribeBetaAccessBlocked(promptBetaAccess)
  stopNotificationUnread = watch(closureView, (paused, _, onCleanup) => {
    if (!paused) onCleanup(startNotificationRealtime())
  }, { immediate: true, flush: 'sync' })
  stopIdentityWatch = watch(() => auth.isClosing ? '' : auth.userInfo?.id || '', (userId) => {
    beta.setIdentity(userId)
    if (stopBetaSubscription) stopBetaSubscription()
    stopBetaSubscription = userId ? beta.subscribe() : null
  }, { immediate: true })
  stopCommunityWatch = watch(
    () => [
      auth.userInfo?.id || '',
      auth.isAdmin,
      beta.campaign?.campaignId || '',
      beta.campaign?.accessMode || '',
      beta.mine?.enrollmentStatus || '',
      beta.mine?.grantedAt || '',
      beta.mine?.canUseBetaFeatures === true,
      dialog._state.visible
    ],
    () => {
      if (closureView.value || dialog._state.visible) return
      betaCommunity.tryAutoOpen({
        userId: auth.userInfo?.id || '',
        campaign: beta.campaign,
        mine: beta.mine,
        isAdmin: auth.isAdmin
      })
    },
    { immediate: true }
  )
  stopAccessWatch = watch(
    () => [
      beta.canUseBetaFeatures,
      route.fullPath,
      beta.personalLoaded,
      beta.personalLoading,
      beta.personalTemporaryFailure,
      betaCommunity.visible
    ],
    () => {
      if (!auth.isLoggedIn && route.name === 'today') return
      if (!route.meta.requiresBeta || !beta.personalLoaded || beta.personalLoading || beta.canUseBetaFeatures) return
      if (!needsAdminAccess(route.meta) && beta.canDisplayRemembered()) return
      void router.replace(betaLandingFor(route.fullPath))
    },
    { immediate: true }
  )
  stopWatch = watch(
    function () { return [auth.accessToken, activeAccount.id, beta.canUseBetaFeatures, accountChoices.value?.state?.restricted, closureView.value] },
    () => closureView.value || accountChoices.value?.state?.restricted ? stopAccountEventStream() : syncAccountEventStream(),
    { immediate: true }
  )
  stopEventPrompt = subscribeAccountEvents(promptOperatorMonitor)
})

onBeforeUnmount(function () {
  window.removeEventListener('yuanhub:choices-required', onChoicesRequired)
  document.removeEventListener('visibilitychange', checkChoices)
  if (stopWatch) stopWatch()
  if (stopEventPrompt) stopEventPrompt()
  if (stopBetaAccessPrompt) stopBetaAccessPrompt()
  if (stopIdentityWatch) stopIdentityWatch()
  if (stopAccessWatch) stopAccessWatch()
  if (stopCommunityWatch) stopCommunityWatch()
  if (stopBetaSubscription) stopBetaSubscription()
  if (stopNotificationUnread) stopNotificationUnread()
  stopAccountEventStream()
})
</script>

<style scoped>
.route-load-error {
  position: fixed;
  z-index: var(--z-banner);
  top: calc(12px + env(safe-area-inset-top) + var(--site-notice-height, 0px));
  inset-inline: 12px;
  margin: auto;
  display: flex;
  align-items: center;
  gap: 10px;
  width: fit-content;
  max-width: calc(100% - 24px);
  padding: 8px 14px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  color: var(--ink);
  font-size: var(--fs-secondary);
  box-shadow: 0 6px 20px rgba(var(--theme-shadow-rgb, 73, 59, 44), .16);
}
.route-load-error button {
  flex: none;
  min-height: 32px;
  padding: 4px 8px;
  border: 1px solid var(--line);
  border-radius: 8px;
  color: inherit;
  background: var(--cream);
  font: inherit;
  cursor: pointer;
}
</style>

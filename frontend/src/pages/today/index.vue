<template>
  <TodayLayout :columns="columns" :show-overview="calendarEnabled || trainingEnabled || showRedeemCard || showRecentHarvest || showKeyResources" :hide-overview="showTodaySkeleton">
    <template #lobby>
      <TodayLobby :owner-id="auth.isLoggedIn ? String(auth.userInfo?.id || '') : ''" :status="lobbyStatus"
        :reserve-status-row="auth.isLoggedIn" :status-loading="lobbyStatusLoading" :game="calendarGame">
        <template #actions>
          <div class="today-actions">
            <span v-if="preferenceRefreshing || summaryRefreshing" class="refresh-bar" aria-hidden="true"></span>
            <button v-if="auth.isLoggedIn" ref="recordTrigger" type="button" class="today-record" aria-haspopup="dialog" aria-controls="reward-entry-panel"
              :aria-expanded="!!rewardEntryWorkspace?.mode" :disabled="rewardEntryDisabled || recordBusy || opening === 'preferences'" :title="recordUnavailableReason || '记录获得、使用与兑换'"
              :aria-busy="opening === 'record'" @click="openRewardEntry" @keydown.esc="cancelOpening">
              <Loader2 v-if="opening === 'record'" class="btn-spinner" :size="16" aria-hidden="true" /><Plus v-else :size="16" aria-hidden="true" />记一笔</button>
          </div>
        </template>
        <template #utilities>
          <button v-if="auth.isLoggedIn" type="button" class="today-customize" aria-label="自定义首页" title="自定义首页" aria-haspopup="dialog"
            :disabled="opening === 'record'" :aria-busy="opening === 'preferences'" @click="openPreferences" @keydown.esc="cancelOpening">
            <Loader2 v-if="opening === 'preferences'" class="btn-spinner" :size="16" aria-hidden="true" /><SlidersHorizontal v-else :size="16" aria-hidden="true" />
            <span class="customize-desktop-label">自定义首页</span><span class="customize-mobile-label" aria-hidden="true">自定义</span></button>
        </template>
        <DataAccountContextBar
          v-if="auth.isLoggedIn"
          ref="accountContext"
          compact
          :accounts="accounts"
          :account-id="accountId"
          :game="accountGame"
          :is-logged-in="auth.isLoggedIn"
          :loading="accountLoading"
          :switch-disabled="accountLoadFailed || accountSwitchBusy"
          :switch-disabled-reason="accountSwitchBusy ? '正在保存或确认入账，请处理完成后再切换账号。' : ''"
          :before-switch="beforeAccountSwitch"
        />
      </TodayLobby>
    </template>
    <template #recent-update>
      <TodayChangelogNotice v-if="auth.isLoggedIn" :pending="showTodaySkeleton" @settled="changelogSettled = true" />
    </template>
    <template #year-review>
      <div v-if="showYearReview && !reviewCollapsed" class="yr-entry-wrap">
        <RouterLink class="yr-entry" :to="reviewLink" :aria-label="`${reviewYear} 年度回顾，可以看到 12 月 31 日`">
          <span class="yr-entry-year" aria-hidden="true">{{ reviewYear }}</span>
          <span class="yr-entry-text">
            <strong>年度回顾<ChevronRight :size="16" aria-hidden="true" /></strong>
            <small>可以看到 12 月 31 日</small>
          </span>
        </RouterLink>
        <button type="button" class="yr-entry-close" aria-label="收起年度回顾" @click="collapseReview">
          <X :size="18" aria-hidden="true" />
        </button>
      </div>
    </template>
    <template #year-review-bottom>
      <RouterLink v-if="showYearReview && reviewCollapsed" class="yr-entry-bottom" :to="reviewLink">
        {{ reviewYear }} 年度回顾 <ChevronRight :size="16" aria-hidden="true" />
      </RouterLink>
    </template>
    <template #status>
      <p class="sr-only skeleton-status" role="status">{{ todayLoadingStatus }}</p>
      <div v-if="preferenceActive.error || errorMessage || summaryError" class="today-alerts" :class="{ 'is-floating': !initialReadError }">
        <div v-if="preferenceOwner && preferenceActive.error" class="today-alert" role="alert">
          <span>首页设置读取失败：{{ preferenceActive.error }}{{ preferenceActive.snapshot ? '（保留上次设置）' : '' }}</span>
          <button type="button" :disabled="preferenceActive.loading" @click="preferences.load(layoutMode)">重试读取设置</button>
        </div>
        <div v-if="errorMessage || summaryError" class="today-alert" role="alert">
          <span>{{ errorMessage || summaryError }}</span>
          <button type="button" :disabled="accountLoading || summaryLoading" @click="errorMessage ? loadDashboard(!validAccountId) : retrySummary()">重试</button>
        </div>
      </div>
      <p v-if="preferenceActive.snapshot && allModulesHidden" class="today-loading" role="status">当前端的首页模块已全部隐藏，可从「自定义首页」恢复默认并保存。</p>

      <TodaySkeleton v-if="showTodaySkeleton" :columns="skeletonColumns" :daily="!preferenceActive.snapshot || showDailyRewards" />
      <div v-if="opening || failedOpening" class="today-alerts is-floating panel-load-status" @keydown.esc="cancelOpening">
        <div class="today-alert" :role="opening ? 'status' : 'alert'">
          <span>{{ (opening || failedOpening) === 'record' ? '录入面板' : '首页设置' }}{{ opening ? '加载中…' : '加载失败。' }}</span>
          <button v-if="failedOpening" type="button" :disabled="failedOpening === 'record' && (rewardEntryDisabled || recordBusy)"
            @click="failedOpening === 'record' ? openRewardEntry() : openPreferences()">重试</button>
          <button type="button" @click="cancelOpening">取消</button>
        </div>
      </div>
      <TodayPreferencesPanel v-if="customizeMounted" v-model:open="customizeOpen" :preferences="preferences" />
      <template v-if="needsDailyWorkspace && showDailyRewards && !showTodaySkeleton && !RewardEntryWorkspace">
        <div v-if="rewardLoadFailed" class="today-alert" role="alert">今日奖励加载失败。<button type="button" @click="loadRewards">重试</button></div>
        <template v-else>
          <p class="sr-only skeleton-status" role="status">正在加载今日奖励…</p>
          <TodaySkeleton daily />
        </template>
      </template>
      <RewardEntryWorkspace v-if="needsDailyWorkspace && RewardEntryWorkspace"
        v-show="showDailyRewards && !showTodaySkeleton" :key="'daily:' + highlightContext"
        ref="dailyRewards" class="today-daily-rewards" compact-daily home-daily
        :account-id="validAccountId" :account-name="currentAccountName" :game="accountGame"
        :disabled="rewardEntryDisabled || opening === 'record' || rewardBusy || drawResourceBusy || !!rewardEntryWorkspace?.mode"
        @busy="dailyWorkspaceBusy = $event" @imported="onRewardImported" />
      <RewardEntryWorkspace v-if="recordMounted && auth.isLoggedIn && validAccountId" :key="auth.userInfo?.id || ''" ref="rewardEntryWorkspace" compact
        :accounts="accounts" :before-account-switch="beforeAccountSwitch" :account-switch-busy="accountSwitchBusy"
        :account-id="validAccountId" :account-name="currentAccountName" :game="accountGame"
        :disabled="rewardEntryDisabled || dailyBusy" :resource-busy="drawResourceBusy" :before-close="confirmDrawDraft"
        @busy="rewardBusy = $event" @imported="onRewardImported">
        <template #actions />
        <template #resource-entry="{ operation }">
          <DrawResourceEntry ref="drawResourceEntry" embedded :operation="operation" :account-id="validAccountId"
            :user-id="String(auth.userInfo?.id || '')" :game="accountGame" :disabled="rewardEntryDisabled || rewardBusy"
            @busy="drawResourceBusy = $event" @recorded="onRewardImported" />
        </template>
      </RewardEntryWorkspace>
    </template>
    <template #highlights>
      <TodayHighlights v-if="showHighlights && (calendarEnabled || showRedeemCodes)" :key="highlightContext" :items="highlights" :sources="highlightSources"
        :reserve="overviewTimedOut && !highlightsSettled && rememberedHighlights === '1'" @retry="retryHighlights" @empty-focus="focusCustomize" />
    </template>
    <template #checklist>
      <div id="today-training-todos"></div>
      <TodaySubscriptionSummary :read-enabled="moduleShown('checklist') || showHighlights" ref="subscriptionSource" @highlight-state="subscriptionState = $event" v-if="calendarEnabled && validAccountId" :account-id="validAccountId" :game="accountGame" :hide-empty="isFreshAccount" :show-checklist="moduleShown('checklist')" :show-reminders="false" />
    </template>
    <template #key_resources>
      <TodayKeyResources v-if="showKeyResources && !showTodaySkeleton" :key="highlightContext" :inventory="resourceSnapshot"
        :loading="inventoryLoading || resourceLoading" :error="inventoryError || resourceError" @retry="refreshInventory(true)" />
    </template>
    <template #activities>
      <TodayActivitySummary :read-enabled="moduleShown('activities') || showHighlights" v-if="calendarEnabled" ref="publicActivitySource" @highlight-state="publicActivityState = $event" :visible="moduleShown('activities')" :game="calendarGame" />
    </template>
    <template #redeem_codes>
      <TodayRedeemCodes v-if="showRedeemCard" ref="redeemSource" :key="highlightContext" :game="validAccountId ? accountGame : ''"
        :account-id="validAccountId" :user-id="preferenceOwner" @highlight-state="redeemState = $event" />
    </template>
    <template #training>
      <TodayTrainingPlans ref="trainingSource" :key="checklistColumn" :visible="moduleShown('training')" v-if="trainingEnabled && validAccountId" :account-id="validAccountId" :game="accountGame" :hide-empty="isFreshAccount" todos-target="#today-training-todos" :show-todos="moduleShown('checklist')" />
    </template>
    <template #recent_harvest>
      <TodayRecentHarvest v-if="showRecentHarvest" :key="highlightContext" ref="recentHarvest"
        :account-id="validAccountId" :user-id="preferenceOwner" />
    </template>
    <template #private_items>
      <TodayPrivateItems :read-enabled="moduleShown('private_items') || showHighlights" ref="privateSource" @highlight-state="privateState = $event" :visible="moduleShown('private_items')" v-if="calendarEnabled && validAccountId" :account-id="validAccountId" :game="accountGame" hide-empty />
    </template>
    <template #onboarding>
      <TodayGettingStarted
        v-if="showGettingStarted"
        :stage="onboardingStage"
        :step-states="gettingStartedSteps"
        :maa-yuan-connect-to="maaYuanConnectTo"
        :retrying="summaryLoading"
        @dismiss="dismissGettingStarted"
        @retry="retrySummary"
        @create-account="accountContext?.openManager('create', $event)"
      />
      <nav v-if="!auth.isLoggedIn" class="guest-tools" aria-labelledby="guest-tools-title">
        <h2 id="guest-tools-title">免登录工具</h2>
        <RouterLink to="/cart">
          <strong>广陵账房 · 礼包计算器 <ChevronRight :size="16" aria-hidden="true" /></strong>
          <span>免登录即可计算礼包性价比与记录个人规划</span>
        </RouterLink>
        <RouterLink to="/stronghold">
          <strong>据点速查 <ChevronRight :size="16" aria-hidden="true" /></strong>
          <span>查询各据点建筑产出、满仓时间与升级性价比</span>
        </RouterLink>
      </nav>
    </template>
  </TodayLayout>
</template>

<script setup>
import { useStartupReady } from '../../utils/startupFeedback.js'
import TodaySkeleton from '@/components/skeleton/TodaySkeleton.vue'
import { useAccountListUpdates } from '../../store/accountList.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { ChevronRight, Loader2, Plus, SlidersHorizontal, X } from '@lucide/vue'
import { useLazyComponent, useRetryableComponent } from '../../composables/useLazyComponent.js'
import { modalFocusState } from '../../composables/useModalFocus.js'
import { dialog } from '../../utils/dialog.js'
import { TODAY_MODULES, useTodayPreferences } from '../../composables/useTodayPreferences.js'
import { useDelayedLoading } from '../../composables/useDelayedLoading.js'
import TodayHighlights from '../../components/today/TodayHighlights.vue'
import { aggregateTodayHighlights } from '../../data/todayHighlights.js'
import TodayLayout from '../../components/today/TodayLayout.vue'
import TodayChangelogNotice from '../../components/today/TodayChangelogNotice.vue'
import TodayGettingStarted from '../../components/today/TodayGettingStarted.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import TodayActivitySummary from '../../components/today/TodayActivitySummary.vue'
import TodayRedeemCodes from '../../components/today/TodayRedeemCodes.vue'
import TodaySubscriptionSummary from '../../components/today/TodaySubscriptionSummary.vue'
import TodayPrivateItems from '../../components/today/TodayPrivateItems.vue'
import TodayKeyResources from '../../components/today/TodayKeyResources.vue'
import TodayRecentHarvest from '../../components/today/TodayRecentHarvest.vue'
import TodayTrainingPlans from '../../components/today/TodayTrainingPlans.vue'
import TodayLobby from '../../components/today/TodayLobby.vue'
import { FEATURE_KEYS, isFeatureEnabled } from '../../config/features.js'
import { getTodaySummary, listAccounts } from '../../api/accounts.js'
import { getOperatorCurrent } from '../../api/operator.js'
import { getCurrent } from '../../api/inventory.js'
import { getCurrentStarState } from '../../api/starState.js'
import { auth } from '../../store/auth.js'
import { hasLiveAccountEvents, subscribeAccountEvents } from '../../store/accountEvents.js'
import { activeAccount, isAccountGame } from '../../store/activeAccount.js'
import { useReviewWindow } from '../year-review/window.js'
import {
  getTodayDataReadiness,
  getTodayOnboardingStage,
  hasTodayAccountData,
  operatorRecordingCount,
  summarizeTodayInventory,
  summarizeTodayStarState
} from '../../data/todayData.js'

const reviewYear = useReviewWindow(auth)
const reviewLink = computed(() => ({ name: 'year-review', query: { year: reviewYear.value } }))
const reviewKey = computed(() => reviewYear.value ? `yuanhub:year-review:collapsed:${auth.userInfo.id}:${reviewYear.value}` : '')
const reviewCollapsed = ref(false)
watch(reviewKey, key => {
  try { reviewCollapsed.value = !!key && localStorage.getItem(key) === '1' }
  catch { reviewCollapsed.value = false }
}, { immediate: true, flush: 'sync' })

async function collapseReview(event) {
  const content = event.currentTarget.closest('.today-content')
  reviewCollapsed.value = true
  try { localStorage.setItem(reviewKey.value, '1') }
  catch { /* 存储不可用时只在本次页面内收起。 */ }
  await nextTick()
  content?.focus({ preventScroll: true })
}

const DrawResourceEntry = useRetryableComponent(() => import('../../components/inventory/DrawResourceEntry.vue'), '资源表单')
const { component: TodayPreferencesPanel, load: loadPreferencesPanel } =
  useLazyComponent(() => import('../../components/today/TodayPreferencesPanel.vue'))
const { component: RewardEntryWorkspace, load: loadRewards, failed: rewardLoadFailed } =
  useLazyComponent(() => import('../../components/inventory/RewardEntryWorkspace.vue'))
const EMPTY_SUMMARY = Object.freeze({ operatorCount: null, inventoryKindCount: null, inventoryRecorded: null, inventoryHasFullBaseline: null, inventoryKeyResources: undefined, starCount: null })
const preferences = useTodayPreferences()
const { owner: preferenceOwner, layoutMode, active: preferenceActive, columns, shown: moduleShown, gettingStartedShown } = preferences
// 待办跨列会重建目标节点，养成计划须重新绑定已有的 defer Teleport。
const checklistColumn = computed(() => columns.value.findIndex(column => column.includes('checklist')))
const allModulesHidden = computed(() => TODAY_MODULES.every(item => !moduleShown(item.id)))
const customizeOpen = ref(false)
const customizeMounted = ref(false)
const opening = ref(''), failedOpening = ref('')
const recordTrigger = ref(null)
let openingSequence = 0
const accounts = ref([])
const accountsOwner = ref(null)
const accountContext = ref(null)
const rewardEntryWorkspace = ref(null), drawResourceEntry = ref(null)
const recordMounted = ref(false), rewardBusy = ref(false), drawResourceBusy = ref(false)
const dailyRewards = ref(null), dailyWorkspaceBusy = ref(false)
const showDailyRewards = computed(() => moduleShown('daily_rewards'))
// 等另一端偏好读取完成再卸载，也保留正在写入或待确认的工作台。
const keepDailyWorkspace = computed(() => showDailyRewards.value || dailyWorkspaceBusy.value ||
  (!!dailyRewards.value && !preferenceActive.value.snapshot && preferenceActive.value.loading))
const dailyBusy = computed(() => showDailyRewards.value && dailyWorkspaceBusy.value)
const recordBusy = computed(() => rewardBusy.value || drawResourceBusy.value || dailyBusy.value)
const accountSwitchBusy = computed(() => recordBusy.value || dailyWorkspaceBusy.value)
const subscriptionSource = ref(null), privateSource = ref(null), publicActivitySource = ref(null)
const subscriptionState = ref(null), privateState = ref(null), publicActivityState = ref(null)
const redeemSource = ref(null), redeemState = ref(null)
const recentHarvest = ref(null), trainingSource = ref(null)
useAccountListUpdates(next => { accounts.value = next })
const realSummary = ref({ ...EMPTY_SUMMARY })
const accountLoading = ref(false)
const inventoryLoading = ref(false)
const resourceSnapshot = ref(null), resourceLoading = ref(false), resourceError = ref(false)
const archiveLoading = ref(false)
const summaryLoading = computed(() => inventoryLoading.value || archiveLoading.value)
const summarySettled = ref(false)
const inventoryError = ref(false)
const archiveError = ref(false)
const errorMessage = ref('')
const accountLoadFailed = ref(false)
const preferenceRefreshing = useDelayedLoading(computed(() => preferenceActive.value.loading && !!preferenceActive.value.snapshot))
const summaryRefreshing = useDelayedLoading(computed(() => summaryLoading.value && Object.values(realSummary.value).some(value => value != null)))
let loadSequence = 0
let inventorySequence = 0, archiveSequence = 0
let unsubscribeSummaryEvents
let inventoryDirty = false, archiveDirty = false, summaryTimer
let lastInventoryRead = 0, lastArchiveRead = 0

const accountId = computed(function () { return activeAccount.id })

const accountGame = computed(function () { return activeAccount.gameFor(accountId.value) })
const validAccountId = computed(() => auth.isLoggedIn && accountsOwner.value === auth.userInfo?.id &&
  accounts.value.some(account => account.id === accountId.value) ? accountId.value : '')
const showYearReview = computed(() => {
  if (!reviewYear.value) return false
  if (accountLoading.value || accountLoadFailed.value || accountsOwner.value !== auth.userInfo?.id) return true
  return accounts.value.some(account => account.id && isAccountGame(account.game ?? activeAccount.gameFor(account.id)))
})
watch(summaryLoading, loading => { if (!loading && validAccountId.value) summarySettled.value = true })
const initialReadError = computed(() => accountLoadFailed.value || (preferenceActive.value.error && !preferenceActive.value.snapshot))
const overviewPending = ref(false), overviewTimedOut = ref(false)
const changelogSettled = ref(false)
const skeletonColumns = computed(() => columns.value.map(column => column.filter(id => {
  if (preferenceActive.value.snapshot ? !moduleShown(id) : id === 'recent_harvest') return false
  if (id === 'checklist' || id === 'activities') return isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR)
  if (id === 'training') return isFeatureEnabled(FEATURE_KEYS.OPERATOR_GROWTH_TRACKING)
  return id === 'key_resources' || id === 'recent_harvest'
})).filter(column => column.length))
const rememberedHighlights = ref(null), highlightsSettled = ref(false)
const showTodaySkeleton = computed(() => auth.isLoggedIn && !initialReadError.value &&
  !(preferenceActive.value.snapshot && allModulesHidden.value) &&
  (accountLoading.value && !validAccountId.value || !!validAccountId.value &&
    (preferenceActive.value.loading && !preferenceActive.value.snapshot || overviewPending.value)))
const todayLoadingStatus = computed(() => {
  if (accountLoading.value) return '正在读取游戏账号…'
  if (preferenceActive.value.loading) return '正在读取首页设置…'
  if (showTodaySkeleton.value) return '正在读取今日一览…'
  return summaryLoading.value ? '正在读取当前账号状态…' : ''
})
const currentAccountName = computed(() => accounts.value.find(account => account.id === validAccountId.value)?.name || '当前账号')
const recordUnavailableReason = computed(() => {
  if (!auth.isLoggedIn) return '登录后可记一笔'
  if (accountLoading.value) return '正在读取游戏账号…'
  if (accountLoadFailed.value) return '账号读取失败，请先重试'
  if (!validAccountId.value) return '请先创建或选择游戏账号'
  if (inventoryLoading.value) return '正在读取库存状态…'
  if (inventoryError.value || realSummary.value.inventoryRecorded == null) return '库存状态未确认，请先重试'
  return ''
})
const rewardEntryDisabled = computed(() => !!recordUnavailableReason.value)
const calendarEnabled = computed(() => isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR) && auth.isLoggedIn && !accountLoading.value)
const route = useRoute()
const redeemAnchor = computed(() => route?.hash === '#today-redeem-codes')
const redeemEnabled = computed(() => isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES) && !accountLoading.value)
const showRedeemCodes = computed(() => redeemEnabled.value && (!preferenceActive.value.snapshot || moduleShown('redeem_codes')))
const showRedeemCard = computed(() => showRedeemCodes.value || (redeemEnabled.value && redeemAnchor.value && import.meta.env?.MODE === 'android'))
const showHighlights = computed(() => !!validAccountId.value && moduleShown('highlights'))
const showKeyResources = computed(() => !!validAccountId.value && !accountLoading.value && !accountLoadFailed.value && moduleShown('key_resources'))
const showRecentHarvest = computed(() => !!validAccountId.value && !accountLoading.value && !accountLoadFailed.value &&
  !showTodaySkeleton.value && moduleShown('recent_harvest'))
const trainingEnabled = computed(() => isFeatureEnabled(FEATURE_KEYS.OPERATOR_GROWTH_TRACKING) && auth.isLoggedIn && !accountLoading.value && (moduleShown('training') || moduleShown('checklist')))
const calendarGame = computed(function () {
  return auth.isLoggedIn && accounts.value.some(account => account.id === accountId.value)
    ? accountGame.value : ''
})
const highlightContext = computed(() => JSON.stringify([auth.isLoggedIn ? auth.userInfo?.id || '' : '', validAccountId.value, accountGame.value]))
const needsDailyWorkspace = computed(() => !!validAccountId.value && !accountLoading.value && !accountLoadFailed.value && keepDailyWorkspace.value)
watch([needsDailyWorkspace, highlightContext], ([needed]) => {
  if (needed) void loadRewards()
}, { immediate: true })
watch([preferenceOwner, accountId], ([owner], [previousOwner, previousAccount]) => {
  resetOpening()
  // 首次读到默认游戏账号时，保留玩家已打开的首页设置。
  if (owner === previousOwner && !previousAccount) return
  customizeOpen.value = false
}, { flush: 'sync' })
watch(() => modalFocusState.active, active => {
  if (active && (opening.value || failedOpening.value)) resetOpening()
}, { flush: 'sync' })
const highlightStorageKey = computed(() => 'yh_today_highlights:' + highlightContext.value)
watch([highlightContext, calendarEnabled], () => { subscriptionState.value = null; privateState.value = null }, { flush: 'sync' })
watch([highlightContext, showRedeemCard], () => { redeemState.value = null }, { flush: 'sync' })
watch(highlightContext, () => {
  if (opening.value === 'record' || failedOpening.value === 'record') resetOpening()
  dailyWorkspaceBusy.value = false
  if (!rewardEntryWorkspace.value?.ledgerMode) recordMounted.value = false
  rewardBusy.value = false
  drawResourceBusy.value = false
}, { flush: 'sync' })
let overviewTimer
// 首屏只等一次，切换游戏账号时各卡片自行读取。
watch(highlightContext, (_, previous) => {
  clearTimeout(overviewTimer)
  overviewPending.value = !!validAccountId.value && (!previous || accountLoading.value || overviewPending.value)
  overviewTimedOut.value = false
  highlightsSettled.value = false
  rememberedHighlights.value = null
  if (!validAccountId.value) return
  try { rememberedHighlights.value = localStorage.getItem(highlightStorageKey.value) } catch { /* 本机存储不可用。 */ }
  if (!overviewPending.value) return
  overviewTimer = setTimeout(() => {
    overviewTimedOut.value = true
    overviewPending.value = false
  }, 1000)
}, { immediate: true, flush: 'sync' })

let locatedRedeemCard = false
watch([redeemAnchor, showTodaySkeleton, showRedeemCard, () => redeemState.value?.visible], ([anchor, skeleton, shown, ready]) => {
  if (!anchor) { locatedRedeemCard = false; return }
  if (locatedRedeemCard || skeleton || !shown || !ready) return
  const card = document.getElementById('today-redeem-codes')
  if (!card) return
  locatedRedeemCard = true
  card.scrollIntoView?.({ block: 'start' })
  card.focus({ preventScroll: true })
}, { flush: 'post' })

function resetOpening() {
  openingSequence++
  opening.value = failedOpening.value = ''
}
function cancelOpening() {
  const target = opening.value || failedOpening.value
  resetOpening()
  if (target === 'record') recordTrigger.value?.focus({ preventScroll: true })
  else if (target === 'preferences') focusCustomize()
}
async function openPreferences() {
  if (opening.value || customizeOpen.value) return
  const request = ++openingSequence
  failedOpening.value = ''
  opening.value = 'preferences'
  const component = await loadPreferencesPanel()
  if (request !== openingSequence) return
  opening.value = ''
  if (!component) { failedOpening.value = 'preferences'; return }
  focusCustomize()
  customizeMounted.value = customizeOpen.value = true
}
async function openRewardEntry() {
  if (opening.value || rewardEntryDisabled.value || recordBusy.value || rewardEntryWorkspace.value?.mode) return
  const request = ++openingSequence
  const account = validAccountId.value, context = highlightContext.value, sequence = loadSequence
  const trigger = recordTrigger.value
  const current = () => request === openingSequence && sequence === loadSequence &&
    account === validAccountId.value && context === highlightContext.value && trigger?.isConnected &&
    !rewardEntryDisabled.value && !recordBusy.value && !rewardEntryWorkspace.value?.mode
  failedOpening.value = ''
  opening.value = 'record'
  try {
    const component = await loadRewards()
    if (!current()) return
    if (!component) { failedOpening.value = 'record'; return }
    // 此时已拿到同步组件，再等本轮渲染提交，ref 才指向实际工作台。
    recordMounted.value = true
    await nextTick()
    if (!current()) return
    if (!rewardEntryWorkspace.value) { failedOpening.value = 'record'; return }
    rewardEntryWorkspace.value.openManual(trigger)
  } finally {
    if (request === openingSequence) opening.value = ''
  }
}
function confirmDrawDraft() {
  return drawResourceEntry.value?.confirmDiscard?.() ?? true
}
async function beforeAccountSwitch() {
  if (accountSwitchBusy.value) return false
  const context = highlightContext.value, sequence = loadSequence
  const current = () => context === highlightContext.value && sequence === loadSequence && !accountSwitchBusy.value
  const ledger = rewardEntryWorkspace.value?.ledgerMode
  if ((!ledger && !(await confirmDrawDraft())) || !current()) return false
  if (((ledger && drawResourceEntry.value?.hasDraft()) || rewardEntryWorkspace.value?.hasDraft() || dailyRewards.value?.hasDraft()) && !(await dialog.confirm({
    title: '放弃当前账号的录入草稿？', message: '切换账号会清空未保存的记录。已保存的数据不受影响。',
    type: 'danger', confirmText: '放弃并切换', cancelText: '继续填写'
  }))) return false
  return current()
}
function onRewardImported(targetAccountId) {
  if (!auth.isLoggedIn || !validAccountId.value || targetAccountId !== validAccountId.value) return
  queueSummary(true, false)
}
const highlightSources = computed(() => [
  ...(calendarEnabled.value ? [
    { id: 'subscriptions', label: '订阅活动', state: subscriptionState.value, current: subscriptionState.value?.context === highlightContext.value },
    { id: 'private', label: '私人事项', state: privateState.value, current: privateState.value?.context === highlightContext.value },
    { id: 'public', label: '游戏活动', state: publicActivityState.value, current: publicActivityState.value?.game === calendarGame.value }
  ] : []),
  ...(showRedeemCodes.value && validAccountId.value ? [{
    id: 'redeem', label: '兑换码', state: redeemState.value,
    current: redeemState.value?.accountId === validAccountId.value && redeemState.value?.game === accountGame.value &&
      redeemState.value?.userId === preferenceOwner.value
  }] : [])
].map(({ state, current, ...source }) => ({ ...source, ...(current ? state : { items: [], loading: true, error: '' }) })))
const highlights = computed(() => {
  const sources = Object.fromEntries(highlightSources.value.map(source => [source.id, source]))
  const { subscriptions, private: privateItems, public: publicActivities, redeem } = sources
  // Wait for a subscription snapshot before treating public activities as unsubscribed.
  const canDeduplicate = subscriptions?.ready
  return aggregateTodayHighlights({
    subscriptions: subscriptions?.items,
    privateItems: privateItems?.items,
    publicActivities: canDeduplicate ? publicActivities?.items : [],
    redeemCodes: redeem?.items,
    now: Math.max(subscriptions?.now || 0, publicActivities?.now || 0, redeem?.now || 0) || Date.now(),
    game: accountGame.value
  })
})
const highlightsPending = computed(() => highlightSources.value.some(source => source.loading))
watch([showHighlights, highlightsPending, highlightSources, highlights], ([shown, pending, sources, items]) => {
  if (!shown || accountLoading.value || pending || !sources.length) return
  highlightsSettled.value = true
  if (sources.some(source => source.error)) return
  const present = items.length ? '1' : '0'
  if (rememberedHighlights.value === present) return
  try {
    localStorage.setItem(highlightStorageKey.value, present)
    rememberedHighlights.value = present
  } catch { /* 本机存储不可用。 */ }
})
const overviewReady = computed(() => {
  if (!auth.isLoggedIn) return true
  if (accountLoading.value || !preferenceActive.value.snapshot || !changelogSettled.value) return false
  if (gettingStartedShown.value && validAccountId.value && !summarySettled.value) return false
  if (showHighlights.value && highlightsPending.value) return false
  if (calendarEnabled.value && moduleShown('checklist') && subscriptionState.value?.checklistLoading !== false) return false
  if (calendarEnabled.value && moduleShown('private_items') && privateState.value?.loading !== false) return false
  if (showRedeemCard.value && redeemState.value?.loading !== false) return false
  if (trainingEnabled.value && (trainingSource.value?.context !== highlightContext.value || trainingSource.value?.firstReadPending)) return false
  return !summaryLoading.value || !(moduleShown('checklist') || moduleShown('training'))
})
watch([overviewPending, overviewReady], ([pending, ready]) => {
  if (!pending || !ready) return
  clearTimeout(overviewTimer)
  overviewPending.value = false
}, { flush: 'post' })
function retryHighlights(source) {
  if (source === 'subscriptions') subscriptionSource.value?.reload()
  else if (source === 'private') privateSource.value?.reload()
  else if (source === 'public') publicActivitySource.value?.reload()
  else if (source === 'redeem') redeemSource.value?.reload()
}
function focusCustomize() { document.querySelector('.today-customize')?.focus({ preventScroll: true }) }
const dataReadiness = computed(() => getTodayDataReadiness(realSummary.value))
// 各模块仍按原先的规则隐藏自己的空状态，概览本身不依赖引导卡。
const isFreshAccount = computed(() => !!validAccountId.value && summarySettled.value &&
  Object.values(dataReadiness.value).every(status => status === 'empty'))
const onboardingStage = computed(() => getTodayOnboardingStage({
  isLoggedIn: auth.isLoggedIn,
  hasAccounts: accounts.value.length > 0,
  summary: realSummary.value
}))
function dismissGettingStarted() {
  preferences.setGettingStartedShown(false)
  focusCustomize()
}
const showGettingStarted = computed(() => {
  if (!gettingStartedShown.value || showTodaySkeleton.value) return false
  if (!auth.isLoggedIn) return true
  if (accountLoadFailed.value || accountLoading.value) return false
  if (accounts.value.length && (!validAccountId.value || !summarySettled.value)) return false
  return onboardingStage.value !== 'ready'
})
const gettingStartedSteps = computed(() => {
  const hasAccount = !!validAccountId.value
  const { operatorCount, inventoryKindCount, inventoryHasFullBaseline } = realSummary.value
  return {
    account: { status: hasAccount ? 'ready' : 'empty', fact: `${currentAccountName.value}（${accountGame.value}）` },
    operator: { status: hasAccount ? dataReadiness.value.operator : 'empty', fact: `已录入 ${operatorCount} 位` },
    inventory: {
      status: hasAccount ? dataReadiness.value.inventory : 'empty',
      fact: inventoryKindCount === 0
        ? (inventoryHasFullBaseline ? '已盘点' : '已有录入') + '，当前库存为零'
        : `已录入 ${inventoryKindCount} 种`
    }
  }
})
const summaryError = computed(() => {
  const retryInCard = showGettingStarted.value && onboardingStage.value === 'data'
  const inventoryFailed = inventoryError.value && !(retryInCard && dataReadiness.value.inventory === 'unknown')
  const archiveFailed = archiveError.value && !(retryInCard && dataReadiness.value.operator === 'unknown')
  return inventoryFailed || archiveFailed ? '部分状态暂时读取失败，已读取的数据仍可查看。' : ''
})
const lobbyStatusLoading = computed(() => auth.isLoggedIn && (accountLoading.value || summaryLoading.value && !summarySettled.value))
const lobbyStatus = computed(() => {
  if (!auth.isLoggedIn) return '登录后可查看并同步你的个人记录。'
  if (lobbyStatusLoading.value) return ''
  if (accountLoadFailed.value) return '账号暂时无法读取，请稍后重试。'
  if (!accounts.value.length) return '先建一个游戏账号，从这里开始。'
  if (!validAccountId.value) return '选一个游戏账号，看看今天的状态。'
  const statuses = Object.values(dataReadiness.value)
  if (statuses.includes('unknown')) return ''
  if (!hasTodayAccountData(realSummary.value)) return '当前账号尚未建档，先从第一份资料开始吧。'
  return statuses.every(status => status === 'ready') ? '当前账号资料已就绪，今天也辛苦了。' : ''
})
const maaYuanConnectTo = computed(function () {
  return {
    path: '/user/profile',
    query: { connect: 'maayuan', from: 'today' },
    hash: '#maayuan-app-title'
  }
})
function readableError(error, fallback) {
  if (!error || !error.message) return fallback
  return /Failed to fetch|NetworkError|fetch/i.test(error.message) ? '网络异常，请稍后重试' : error.message
}
const accountAccessLost = error => [401, 403, 404].includes(error?.status) || error?.code === 'account_not_found'

async function loadDashboard(reset = true) {
  const sequence = ++loadSequence
  if (reset) {
    accounts.value = []
    realSummary.value = { ...EMPTY_SUMMARY }
  }
  errorMessage.value = ''
  accountLoadFailed.value = false
  accountLoading.value = reset && auth.isLoggedIn
  if (!auth.isLoggedIn) return
  try {
    const data = await listAccounts(auth.userInfo?.id, () => {
      if (sequence === loadSequence) void loadDashboard(false)
    })
    if (sequence !== loadSequence) return
    if (!Array.isArray(data)) throw new Error('游戏账号响应无效，请重试读取')
    accountsOwner.value = auth.userInfo?.id
    accounts.value = data
    activeAccount.syncAccounts(accounts.value)
    if (!validAccountId.value) activeAccount.set(accounts.value[0]?.id)
  } catch (error) {
    if (sequence === loadSequence) {
      accountLoadFailed.value = reset || !validAccountId.value || accountAccessLost(error)
      if (accountLoadFailed.value) accounts.value = []
      errorMessage.value = readableError(error, '游戏账号读取失败，请重试')
    }
  } finally {
    if (sequence === loadSequence) accountLoading.value = false
  }
}

async function refreshInventory(fresh = false) {
  const account = validAccountId.value
  if (!account || accountLoading.value || accountLoadFailed.value) return
  const sequence = ++inventorySequence
  lastInventoryRead = Date.now()
  inventoryLoading.value = true
  resourceLoading.value = resourceError.value = false
  const options = {
    fresh, expectedUserId: auth.userInfo?.id, select: summarizeTodayInventory,
    onRevalidated: () => { if (sequence === inventorySequence) void refreshInventory() }
  }
  try {
    const inventory = await getCurrent({ accountId: account, entityType: 'item', summary: true }, options)
    if (sequence !== inventorySequence) return
    inventoryError.value = inventory.inventoryRecorded == null
    if (!inventoryError.value || realSummary.value.inventoryRecorded == null) realSummary.value = { ...realSummary.value, ...inventory }
    if (inventoryError.value) return
    if (!inventory.inventoryRecorded || inventory.inventoryKeyResources !== undefined) {
      resourceSnapshot.value = inventory
      return
    }
    if (!showKeyResources.value) return
    // 旧版摘要已足够判断能否记账，补读失败只影响资源卡片。
    inventoryLoading.value = false
    resourceLoading.value = true
    const current = await getCurrent({ accountId: account, entityType: 'item' }, options)
    if (sequence !== inventorySequence) return
    if (current.inventoryRecorded == null) resourceError.value = true
    else resourceSnapshot.value = current
  } catch (error) {
    if (sequence !== inventorySequence) return
    if (resourceLoading.value && !accountAccessLost(error)) {
      resourceError.value = true
      return
    }
    if (accountAccessLost(error)) {
      realSummary.value = { ...realSummary.value, inventoryKindCount: null, inventoryRecorded: null, inventoryHasFullBaseline: null, inventoryKeyResources: undefined }
      resourceSnapshot.value = null
    }
    inventoryError.value = true
  } finally {
    if (sequence === inventorySequence) inventoryLoading.value = resourceLoading.value = false
  }
}

async function refreshArchive(fresh = false) {
  const account = validAccountId.value, game = accountGame.value
  if (!account || accountLoading.value || accountLoadFailed.value) return
  const sequence = ++archiveSequence
  lastArchiveRead = Date.now()
  const onRevalidated = () => { if (sequence === archiveSequence) void refreshArchive() }
  const options = { fresh, onRevalidated }
  archiveLoading.value = true
  const count = value => Number.isSafeInteger(value) && value >= 0 ? value : null
  let operatorCount = null, starCount = null
  let clearOperator = false, clearStar = false
  try {
    const data = await getTodaySummary(account, options)
    if (data?.account_id === account) {
      operatorCount = count(data.operator_count)
      starCount = count(data.star_count)
    } else if (data?.account_id != null) clearOperator = clearStar = true
  } catch (error) {
    if (sequence !== archiveSequence) return
    clearOperator = clearStar = accountAccessLost(error)
    const resource = 'v1/accounts/' + encodeURIComponent(account) + '/today-summary'
    if (error?.status === 404 && !error.code &&
      [resource, '/' + resource].some(path => error.message === '请求资源 ' + path + ' 不存在')) {
      const [operator, star] = await Promise.allSettled([
        getOperatorCurrent({ accountId: account, game }, { ...options, select: operatorRecordingCount }),
        getCurrentStarState(account, { ...options, select: summarizeTodayStarState })
      ])
      operatorCount = operator.status === 'fulfilled' ? count(operator.value) : null
      starCount = star.status === 'fulfilled' ? count(star.value) : null
      clearOperator = operator.status === 'rejected' && accountAccessLost(operator.reason)
      clearStar = star.status === 'rejected' && accountAccessLost(star.reason)
    }
  }
  if (sequence !== archiveSequence) return
  realSummary.value = { ...realSummary.value,
    operatorCount: clearOperator ? null : operatorCount ?? realSummary.value.operatorCount,
    starCount: clearStar ? null : starCount ?? realSummary.value.starCount }
  archiveError.value = operatorCount == null || starCount == null
  archiveLoading.value = false
}

function retrySummary() {
  clearTimeout(summaryTimer)
  summaryTimer = undefined
  inventoryDirty = archiveDirty = false
  void refreshInventory(true)
  void refreshArchive(true)
}

function queueSummary(inventory, archive) {
  if (inventory) { inventoryDirty = true; inventorySequence++ }
  if (archive) { archiveDirty = true; archiveSequence++ }
  if ((!inventoryDirty && !archiveDirty) || summaryTimer || document.visibilityState === 'hidden' || recordBusy.value) return
  summaryTimer = setTimeout(() => {
    summaryTimer = undefined
    if (document.visibilityState === 'hidden' || recordBusy.value) return
    if (inventoryDirty) {
      void refreshInventory(true)
      if (showRecentHarvest.value) void recentHarvest.value?.reload()
    }
    if (archiveDirty) void refreshArchive(true)
    inventoryDirty = archiveDirty = false
  }, 60)
}
watch(recordBusy, busy => { if (!busy) queueSummary(false, false) })
watch(() => preferenceActive.value.snapshot && moduleShown('key_resources'), (shown, previous) => {
  if (!shown || inventoryLoading.value || resourceLoading.value || inventoryDirty) return
  const fresh = previous === false || inventoryError.value
  if (fresh || (realSummary.value.inventoryRecorded && realSummary.value.inventoryKeyResources === undefined)) {
    void refreshInventory(fresh)
  }
})

watch([highlightContext, accountLoading], () => {
  clearTimeout(summaryTimer)
  summaryTimer = undefined
  inventoryDirty = archiveDirty = false
  lastInventoryRead = lastArchiveRead = 0
  inventorySequence++
  archiveSequence++
  realSummary.value = { ...EMPTY_SUMMARY }
  resourceSnapshot.value = null
  resourceLoading.value = resourceError.value = false
  summarySettled.value = false
  inventoryLoading.value = archiveLoading.value = false
  inventoryError.value = archiveError.value = false
  if (!auth.isLoggedIn) return
  void refreshInventory()
  void refreshArchive()
}, { flush: 'sync' })

function onSummaryEvent(message) {
  const data = message?.data
  if (!validAccountId.value || data?.preview || (data?.account_id || data?.accountId) !== validAccountId.value) return
  const event = message.event
  if (event === 'account_deleted' || event === 'account_updated') { void loadDashboard(event === 'account_deleted'); return }
  const reconnect = event === 'account_stream_open' && data.reconnected
  const upgrade = ['operator-upgrade', 'operator-upgrade-undone', 'operator_reset'].includes(event)
  queueSummary(reconnect || upgrade || event === 'inventory_changed' || event === 'inventory_import' && data.accepted > 0,
    reconnect || upgrade || ['operator_current_changed', 'operator_scan_import', 'star_state_changed', 'star_inventory_synced'].includes(event))
}

function onSummaryVisible(event) {
  if (document.visibilityState !== 'visible' || (event.type === 'pageshow' && !event.persisted)) return
  const maxAge = hasLiveAccountEvents(validAccountId.value) ? 30_000 : 1_000
  const now = Date.now()
  queueSummary(event.persisted || now - lastInventoryRead >= maxAge, event.persisted || now - lastArchiveRead >= maxAge)
}

onMounted(() => {
  unsubscribeSummaryEvents = subscribeAccountEvents(onSummaryEvent)
  document.addEventListener('visibilitychange', onSummaryVisible)
  window.addEventListener('pageshow', onSummaryVisible)
})

// 同一用户续期 token 不重建账号上下文，避免打断尚待确认的记账。
watch(() => [auth.isLoggedIn, auth.userInfo?.id], () => loadDashboard(), { immediate: true, flush: 'sync' })
onBeforeUnmount(() => {
  resetOpening()
  clearTimeout(summaryTimer)
  clearTimeout(overviewTimer)
  loadSequence++
  inventorySequence++
  archiveSequence++
  unsubscribeSummaryEvents?.()
  document.removeEventListener('visibilitychange', onSummaryVisible)
  window.removeEventListener('pageshow', onSummaryVisible)
})
useStartupReady(() => !showTodaySkeleton.value && (!needsDailyWorkspace.value || !showDailyRewards.value || rewardLoadFailed.value || dailyRewards.value?.dailySettled === true))
</script>

<style scoped>
.guest-tools { display: grid; gap: 12px; margin-top: 20px; }
.guest-tools h2 { grid-column: 1 / -1; margin: 0; color: var(--ink); font: 700 18px/1.4 var(--font-s); }
.guest-tools a { display: grid; align-content: start; gap: 6px; padding: 16px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--ink-60); font-size: 14px; line-height: 1.5; text-decoration: none; }
.guest-tools strong { display: flex; align-items: center; justify-content: space-between; color: var(--tea); font-size: 16px; }
.guest-tools a:hover { border-color: var(--tea); }
.guest-tools a:focus-visible { outline: 2px solid var(--tea); outline-offset: 2px; }
@media (min-width: 768px) {
  .guest-tools { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
.data-account-context-bar.is-loading :deep(.selector-arrow) { visibility: hidden; }
.yr-entry { position: relative; display: flex; align-items: center; gap: 12px; min-height: 76px; margin-bottom: 12px; padding: 12px 16px; overflow: hidden; isolation: isolate; border: 1px solid color-mix(in srgb, var(--accent) 34%, var(--line)); border-radius: 16px; color: var(--accent-strong); background: linear-gradient(110deg, var(--surface) 0%, var(--cream) 45%, color-mix(in srgb, var(--yellow) 70%, var(--cream)) 100%); text-decoration: none; }
.yr-entry-wrap { position: relative; }
.yr-entry-year { position: absolute; z-index: -1; right: 52px; top: 50%; transform: translateY(-46%); font: 900 clamp(56px, 18vw, 72px)/1 var(--font-d); letter-spacing: -.04em; color: color-mix(in srgb, var(--accent) 34%, transparent); }
.yr-entry-text { flex: 1; min-width: 0; display: grid; gap: 3px; }
.yr-entry strong { display: flex; align-items: center; gap: 4px; color: var(--ink); font: 900 20px/1.3 var(--font-s); }
.yr-entry small { font: 600 clamp(11px, 5vw - 5px, 13px)/1.4 var(--font-b); color: var(--ink-60); }
.yr-entry-close { position: absolute; right: 4px; top: 50%; transform: translateY(-50%); display: grid; place-items: center; width: 44px; height: 44px; padding: 0; border: 0; border-radius: 50%; color: var(--ink-60); background: transparent; cursor: pointer; }
.yr-entry-close:hover { color: var(--ink); background: var(--cream); }
.yr-entry-bottom { display: flex; align-items: center; justify-content: center; gap: 4px; margin-top: 12px; min-height: 44px; border: 1px solid var(--line); border-radius: 12px; color: var(--accent-strong); background: linear-gradient(120deg, var(--surface), var(--cream)); text-decoration: none; font: 700 15px/1.4 var(--font-s); }
.yr-entry:focus-visible, .yr-entry-close:focus-visible, .yr-entry-bottom:focus-visible { outline: 2px solid var(--tea); outline-offset: 2px; }
@media (max-width: 409px) {
  .yr-entry-year { transform-origin: right; transform: translateY(-46%) scaleX(.86); }
}
@media (min-width: 1200px) {
  .yr-entry { min-height: 84px; margin-bottom: 16px; padding: 14px 22px; }
  .yr-entry strong { font-size: 22px; }
  .yr-entry-year { right: 72px; font-size: 92px; }
  .yr-entry-close { right: 12px; }
}
#today-training-todos:empty { display: none; }
.today-customize { border: 1px solid var(--line); border-radius: 8px; color: var(--theme-strong-text, var(--tea)); background: var(--cream); cursor: pointer; font: inherit; font-size: 13px; }
.today-record { border: 1px solid var(--tea); border-radius: 8px; color: var(--on-strong); background: var(--tea); cursor: pointer; font: inherit; font-size: 13px; white-space: nowrap; }
.today-record:hover:not(:disabled) { background: var(--tea-deep); }
.today-record:disabled { opacity: .55; cursor: not-allowed; }
.today-customize:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
/* 刻意共享的字段外观，不持有双端布局。 */

.today-actions { position: relative; }
.today-alert { border: 1px solid var(--rouge); background: var(--surface); color: var(--theme-danger-text, var(--rouge)); line-height: 1.7; overflow-wrap: anywhere; }
.today-alerts.is-floating { position: fixed; z-index: var(--z-popover); inset: auto max(12px, env(safe-area-inset-right)) max(12px, env(safe-area-inset-bottom)) auto; width: min(28rem, calc(100% - 24px)); }
.today-alerts.panel-load-status { top: calc(12px + env(safe-area-inset-top)); bottom: auto; }
.panel-load-status .today-alert[role="status"] { border-color: var(--line); color: var(--ink); }
.today-alert button { border: 1px solid currentColor; background: var(--surface); color: inherit; cursor: pointer; }
.today-loading { color: var(--theme-strong-text, var(--tea)); line-height: 1.7; }
a:focus-visible, button:focus-visible, summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
</style>
<style scoped src="../../components/today/todayAccountDesktop.css"></style>
<style scoped src="../../components/today/todayAccountMobile.css"></style>

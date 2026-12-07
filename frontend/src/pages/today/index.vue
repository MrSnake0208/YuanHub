<template>
  <TodayLayout :columns="columns" :show-overview="calendarEnabled || trainingEnabled || showRedeemCard || showRecentHarvest" :hide-overview="showTodaySkeleton">
    <template #lobby>
      <TodayLobby :owner-id="auth.isLoggedIn ? String(auth.userInfo?.id || '') : ''" :status="lobbyStatus"
        :reserve-status-row="auth.isLoggedIn" :status-loading="lobbyStatusLoading" :game="calendarGame">
        <template #actions>
          <div class="today-actions">
            <span v-if="preferenceRefreshing || summaryRefreshing" class="refresh-bar" aria-hidden="true"></span>
            <button v-if="auth.isLoggedIn" type="button" class="today-record" aria-haspopup="dialog" aria-controls="reward-entry-panel"
              :aria-expanded="!!rewardEntryWorkspace?.mode" :disabled="rewardEntryDisabled || recordBusy" :title="recordUnavailableReason || '记录获得、使用与兑换'"
              @click="openRewardEntry($event.currentTarget)"><Plus :size="16" aria-hidden="true" />记一笔</button>
          </div>
        </template>
        <template v-if="auth.isLoggedIn" #utilities>
          <button type="button" class="today-customize" aria-label="自定义首页" title="自定义首页" aria-haspopup="dialog" @click="customizeOpen = true"><SlidersHorizontal :size="16" aria-hidden="true" /><span class="customize-desktop-label">自定义首页</span><span class="customize-mobile-label" aria-hidden="true">自定义</span></button>
          <TutorialEntry v-if="TUTORIALS_ENABLED" task="today-first-data" />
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
      <TodayChangelogNotice />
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

      <TodaySkeleton v-if="showTodaySkeleton" />
      <OnboardingGuide v-if="TUTORIALS_ENABLED" :tasks="['today-first-data']" />
      <TodayPreferencesPanel v-model:open="customizeOpen" :preferences="preferences" />
      <RewardEntryWorkspace v-if="validAccountId && !accountLoading && !accountLoadFailed && keepDailyWorkspace"
        v-show="showDailyRewards && !showTodaySkeleton" :key="'daily:' + highlightContext"
        ref="dailyRewards" class="today-daily-rewards" compact-daily home-daily
        :account-id="validAccountId" :account-name="currentAccountName" :game="accountGame"
        :disabled="rewardEntryDisabled || rewardBusy || drawResourceBusy || !!rewardEntryWorkspace?.mode"
        @busy="dailyWorkspaceBusy = $event" @imported="onRewardImported" />
      <RewardEntryWorkspace v-if="recordMounted && auth.isLoggedIn && validAccountId" :key="highlightContext" ref="rewardEntryWorkspace" compact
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
      <TodayDataOnboarding
        v-if="showDataOnboarding" v-show="!showTodaySkeleton"
        :onboarding-title="onboardingTitle"
        :onboarding-description="onboardingDescription"
        :onboarding-note="onboardingNote"
        :onboarding-stage="onboardingStage"
        :data-setup-items="dataSetupItems"
        :auto-sync-missing-items="autoSyncMissingItems"
        :auto-sync-missing-label="autoSyncMissingLabel"
        :data-readiness="dataReadiness"
        :maa-yuan-connect-to="maaYuanConnectTo"
        @create-account="accountContext?.openManager('create', $event)"
      />
    </template>
  </TodayLayout>
</template>

<script setup>
import TodaySkeleton from '@/components/skeleton/TodaySkeleton.vue'
import { useAccountListUpdates } from '../../store/accountList.js'
import TutorialEntry from '../../components/TutorialEntry.vue'
import OnboardingGuide from '../../components/OnboardingGuide.vue'
import { computed, defineAsyncComponent, h, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { Gem, PackageOpen, Plus, SlidersHorizontal, Users } from '@lucide/vue'
import RewardEntryWorkspace from '../../components/inventory/RewardEntryWorkspace.vue'
import { dialog } from '../../utils/dialog.js'
import { TODAY_MODULES, useTodayPreferences } from '../../composables/useTodayPreferences.js'
import { useDelayedLoading } from '../../composables/useDelayedLoading.js'
import TodayPreferencesPanel from '../../components/today/TodayPreferencesPanel.vue'
import TodayHighlights from '../../components/today/TodayHighlights.vue'
import { aggregateTodayHighlights } from '../../data/todayHighlights.js'
import TodayLayout from '../../components/today/TodayLayout.vue'
import TodayChangelogNotice from '../../components/today/TodayChangelogNotice.vue'
import TodayDataOnboarding from '../../components/today/TodayDataOnboarding.vue'
import DataAccountContextBar from '../../components/DataAccountContextBar.vue'
import TodayActivitySummary from '../../components/today/TodayActivitySummary.vue'
import TodayRedeemCodes from '../../components/today/TodayRedeemCodes.vue'
import TodaySubscriptionSummary from '../../components/today/TodaySubscriptionSummary.vue'
import TodayPrivateItems from '../../components/today/TodayPrivateItems.vue'
import TodayRecentHarvest from '../../components/today/TodayRecentHarvest.vue'
import TodayTrainingPlans from '../../components/today/TodayTrainingPlans.vue'
import TodayLobby from '../../components/today/TodayLobby.vue'
import { FEATURE_KEYS, isFeatureEnabled, TUTORIALS_ENABLED } from '../../config/features.js'
import { getTodaySummary, listAccounts } from '../../api/accounts.js'
import { getOperatorCurrent } from '../../api/operator.js'
import { getCurrent } from '../../api/inventory.js'
import { getCurrentStarState } from '../../api/starState.js'
import { auth } from '../../store/auth.js'
import { hasLiveAccountEvents, subscribeAccountEvents } from '../../store/accountEvents.js'
import { activeAccount } from '../../store/activeAccount.js'
import {
  getTodayDataReadiness,
  getTodayOnboardingStage,
  hasTodayAccountData,
  shouldShowTodayDataOnboarding,
  operatorRecordingCount,
  summarizeTodayInventory,
  summarizeTodayStarState
} from '../../data/todayData.js'

const drawFormAttempt = ref(0)
const DrawResourceEntry = computed(() => {
  const attempt = drawFormAttempt.value
  return defineAsyncComponent({
    loader: () => import('../../components/inventory/DrawResourceEntry.vue'),
    delay: 0,
    loadingComponent: () => h('div', [
      h('span', { class: 'sr-only skeleton-status', role: 'status' }, '正在加载资源表单…'),
      h('div', { class: 'skeleton-form', 'aria-hidden': 'true' }, Array.from({ length: 4 }, () => h('div', { class: 'skeleton-fill' })))
    ]),
    errorComponent: () => h('div', { role: 'alert' }, [
      h('button', { type: 'button', onClick: () => { drawFormAttempt.value = attempt + 1 } }, '资源表单加载失败，点击重试')
    ])
  })
})
const EMPTY_SUMMARY = Object.freeze({ operatorCount: null, inventoryKindCount: null, inventoryRecorded: null, inventoryHasFullBaseline: null, starCount: null })
const DATA_SETUP_CONFIG = Object.freeze([
  {
    key: 'operator',
    title: '密探',
    countKey: 'operatorCount',
    unit: '位',
    icon: Users,
    manualTo: '/operator?tab=current',
    manualLabel: '去密探名册录入',
    emptyDescription: '还没有密探养成数据。可以从密探名册手动录入，也可以让 MaaYuan 自动采集。',
    readyDescription: '密探数据已录入，可在密探名册查看和继续维护。',
    autoSync: true
  },
  {
    key: 'inventory',
    title: '库存',
    countKey: 'inventoryKindCount',
    unit: '种',
    icon: PackageOpen,
    manualTo: '/inventory',
    manualLabel: '去库存追踪录入',
    emptyDescription: '还没有库存数据。可以从库存追踪手动维护，也可以让 MaaYuan 自动识别背包。',
    readyDescription: '库存数据已录入，可在库存追踪查看和继续维护。',
    autoSync: true
  },
  {
    key: 'star',
    title: '星石',
    countKey: 'starCount',
    unit: '颗',
    icon: Gem,
    manualTo: '/star',
    manualLabel: '去星石背包录入',
    emptyDescription: '还没有星石数据。当前先从星石背包录入；MaaYuan 星石自动同步仍在接入中。',
    readyDescription: '星石数据已经可用于背包整理和密探搭配。',
    autoSync: false
  }
])

const preferences = useTodayPreferences()
const { owner: preferenceOwner, layoutMode, active: preferenceActive, columns, shown: moduleShown } = preferences
// 待办跨列会重建目标节点，养成计划须重新绑定已有的 defer Teleport。
const checklistColumn = computed(() => columns.value.findIndex(column => column.includes('checklist')))
const allModulesHidden = computed(() => TODAY_MODULES.every(item => !moduleShown(item.id)))
const customizeOpen = ref(false)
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
const archiveLoading = ref(false)
const summaryLoading = computed(() => inventoryLoading.value || archiveLoading.value)
const summarySettled = ref(false)
const inventoryError = ref(false)
const archiveError = ref(false)
const summaryError = computed(() => inventoryError.value || archiveError.value
  ? '部分状态暂时读取失败，已读取的数据仍可查看。' : '')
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
watch(summaryLoading, loading => { if (!loading && validAccountId.value) summarySettled.value = true })
const initialReadError = computed(() => accountLoadFailed.value || (preferenceActive.value.error && !preferenceActive.value.snapshot))
const overviewPending = ref(false), overviewTimedOut = ref(false)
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
const showRecentHarvest = computed(() => !!validAccountId.value && !accountLoading.value && !accountLoadFailed.value &&
  !showTodaySkeleton.value && moduleShown('recent_harvest'))
const trainingEnabled = computed(() => isFeatureEnabled(FEATURE_KEYS.OPERATOR_GROWTH_TRACKING) && auth.isLoggedIn && !accountLoading.value && (moduleShown('training') || moduleShown('checklist')))
const calendarGame = computed(function () {
  return auth.isLoggedIn && accounts.value.some(account => account.id === accountId.value)
    ? accountGame.value : ''
})
const highlightContext = computed(() => JSON.stringify([auth.isLoggedIn ? auth.userInfo?.id || '' : '', validAccountId.value, accountGame.value]))
const highlightStorageKey = computed(() => 'yh_today_highlights:' + highlightContext.value)
watch([highlightContext, calendarEnabled], () => { subscriptionState.value = null; privateState.value = null }, { flush: 'sync' })
watch([highlightContext, showRedeemCard], () => { redeemState.value = null }, { flush: 'sync' })
watch(highlightContext, () => { dailyWorkspaceBusy.value = false; recordMounted.value = false; rewardBusy.value = false; drawResourceBusy.value = false }, { flush: 'sync' })
let overviewTimer
// 开始等待后，概览继续挂载；同一账号后续的刷新不再打开首屏闸门。
watch(highlightContext, () => {
  clearTimeout(overviewTimer)
  overviewPending.value = !!validAccountId.value
  overviewTimedOut.value = false
  highlightsSettled.value = false
  rememberedHighlights.value = null
  if (!validAccountId.value) return
  try { rememberedHighlights.value = localStorage.getItem(highlightStorageKey.value) } catch { /* 本机存储不可用。 */ }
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

async function openRewardEntry(trigger) {
  if (rewardEntryDisabled.value || recordBusy.value) return
  const context = highlightContext.value, sequence = loadSequence
  recordMounted.value = true
  await nextTick()
  if (context !== highlightContext.value || sequence !== loadSequence || rewardEntryDisabled.value || recordBusy.value) return
  rewardEntryWorkspace.value?.openManual(trigger)
}
function confirmDrawDraft() {
  return drawResourceEntry.value?.confirmDiscard?.() ?? true
}
async function beforeAccountSwitch() {
  if (accountSwitchBusy.value) return false
  const context = highlightContext.value, sequence = loadSequence
  const current = () => context === highlightContext.value && sequence === loadSequence && !accountSwitchBusy.value
  if (!(await confirmDrawDraft()) || !current()) return false
  if ((rewardEntryWorkspace.value?.hasDraft() || dailyRewards.value?.hasDraft()) && !(await dialog.confirm({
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
  if (accountLoading.value || !preferenceActive.value.snapshot) return false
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
const dataReadiness = computed(function () { return getTodayDataReadiness(realSummary.value) })
const isReturningUser = computed(() => !!validAccountId.value && hasTodayAccountData(realSummary.value))
const onboardingStage = computed(function () {
  return getTodayOnboardingStage({
    isLoggedIn: auth.isLoggedIn,
    hasAccounts: accounts.value.length > 0,
    summary: realSummary.value
  })
})
const showDataOnboarding = computed(function () {
  if (isReturningUser.value) return false
  if (auth.isLoggedIn && (accountLoadFailed.value || accountLoading.value || summaryLoading.value && !summarySettled.value ||
    (accounts.value.length && !validAccountId.value))) return false
  return shouldShowTodayDataOnboarding({
    isLoggedIn: auth.isLoggedIn,
    hasAccounts: accounts.value.length > 0,
    summary: realSummary.value
  })
})
const isFreshAccount = computed(() => !isReturningUser.value && (summaryLoading.value && !summarySettled.value ||
  showDataOnboarding.value && onboardingStage.value === 'data' && Object.values(dataReadiness.value).every(status => status === 'empty')))
const dataSetupItems = computed(function () {
  return DATA_SETUP_CONFIG.map(function (item) {
    const status = dataReadiness.value[item.key]
    const count = realSummary.value[item.countKey]
    const zeroInventory = item.key === 'inventory' && status === 'ready' && count === 0
    const hasFullBaseline = realSummary.value.inventoryHasFullBaseline === true
    return {
      ...item,
      status,
      statusLabel: status === 'ready'
        ? zeroInventory
          ? (hasFullBaseline ? '已盘点' : '已有录入') + '，当前库存为零'
          : '已录入 ' + count + ' ' + item.unit
        : status === 'unknown'
          ? count == null ? '暂时无法读取' : '录入状态待确认'
          : '尚未录入',
      description: status === 'ready'
        ? zeroInventory && hasFullBaseline ? '已建立完整库存基准，不需要重复录入。可在库存追踪查看和继续维护。' : item.readyDescription
        : status === 'unknown'
          ? count == null
            ? '这项数据暂时读取失败，不会要求你重新录入。'
            : '暂时无法确认这项数据的录入状态，不会要求你重新录入。'
          : item.emptyDescription
    }
  })
})
const missingDataItems = computed(function () {
  return dataSetupItems.value.filter(function (item) { return item.status === 'empty' })
})
const unknownDataItems = computed(() => dataSetupItems.value.filter(item => item.status === 'unknown'))
const unknownDataLabel = computed(() => unknownDataItems.value.map(item => item.title).join('、'))
const autoSyncMissingItems = computed(function () {
  return missingDataItems.value.filter(function (item) { return item.autoSync })
})
const autoSyncMissingLabel = computed(function () {
  return autoSyncMissingItems.value.map(function (item) { return item.title }).join('、')
})
const onboardingTitle = computed(function () {
  if (onboardingStage.value === 'auth') return '先登录，再开始建立今日一览'
  if (onboardingStage.value === 'account') return '先建立你的游戏子账号'
  return unknownDataItems.value.length ? '部分资料状态待确认' : '从一份资料开始'
})
const onboardingDescription = computed(function () {
  if (onboardingStage.value === 'auth') {
    return '登录后，查看你的今日事项。'
  }
  if (onboardingStage.value === 'account') {
    return '为你的游戏存档分别记录密探、库存和星石。'
  }
  return unknownDataItems.value.length
    ? '仅对确认缺少的数据提供录入入口；状态待确认的资料无需重新录入。'
    : '任选一项录入即可开始，也可以连接 MaaYuan 自动同步密探和库存。'
})
const onboardingNote = computed(function () {
  return '按需录入 · 无需全部填写'
})
const lobbyStatusLoading = computed(() => auth.isLoggedIn && (accountLoading.value || summaryLoading.value && !summarySettled.value))
const lobbyStatus = computed(() => {
  if (!auth.isLoggedIn) return '登录后，一起看看你的今日事项。'
  if (lobbyStatusLoading.value) return ''
  if (accountLoadFailed.value) return '账号暂时无法读取，请稍后重试。'
  if (!accounts.value.length) return '先建一个游戏账号，从这里开始。'
  if (!validAccountId.value) return '选一个游戏账号，看看今天的状态。'
  if (unknownDataItems.value.length) return `${unknownDataLabel.value}状态待确认，无需重复录入。`
  if (!isReturningUser.value) return '当前账号尚未建档，先从第一份资料开始吧。'
  return missingDataItems.value.length
    ? ''
    : '当前账号资料已就绪，今天也辛苦了。'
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
  try {
    const inventory = await getCurrent({ accountId: account, entityType: 'item', summary: true }, {
      fresh, expectedUserId: auth.userInfo?.id, select: summarizeTodayInventory,
      onRevalidated: () => { if (sequence === inventorySequence) void refreshInventory() }
    })
    if (sequence !== inventorySequence) return
    inventoryError.value = inventory.inventoryRecorded == null
    if (!inventoryError.value || realSummary.value.inventoryRecorded == null) realSummary.value = { ...realSummary.value, ...inventory }
  } catch (error) {
    if (sequence !== inventorySequence) return
    if (accountAccessLost(error)) {
      realSummary.value = { ...realSummary.value, inventoryKindCount: null, inventoryRecorded: null, inventoryHasFullBaseline: null }
    }
    inventoryError.value = true
  } finally {
    if (sequence === inventorySequence) inventoryLoading.value = false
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

watch([highlightContext, accountLoading], () => {
  clearTimeout(summaryTimer)
  summaryTimer = undefined
  inventoryDirty = archiveDirty = false
  lastInventoryRead = lastArchiveRead = 0
  inventorySequence++
  archiveSequence++
  realSummary.value = { ...EMPTY_SUMMARY }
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
  clearTimeout(summaryTimer)
  clearTimeout(overviewTimer)
  loadSequence++
  inventorySequence++
  archiveSequence++
  unsubscribeSummaryEvents?.()
  document.removeEventListener('visibilitychange', onSummaryVisible)
  window.removeEventListener('pageshow', onSummaryVisible)
})
</script>

<style scoped>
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
.today-alert button { border: 1px solid currentColor; background: var(--surface); color: inherit; cursor: pointer; }
.today-loading { color: var(--theme-strong-text, var(--tea)); line-height: 1.7; }
a:focus-visible, button:focus-visible, summary:focus-visible { outline: 2px solid var(--theme-focus, var(--accent)); outline-offset: 3px; }
</style>
<style scoped src="../../components/today/todayAccountDesktop.css"></style>
<style scoped src="../../components/today/todayAccountMobile.css"></style>

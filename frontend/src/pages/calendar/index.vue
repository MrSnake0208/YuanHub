<template>
  <div class="calendar-page calendar-public" :class="{ 'calendar-mine-mobile': mobileMine, 'calendar-public-mobile': mobilePublic }">
    <IslandSidebar />
    <main id="main-content">
      <header class="calendar-header wrap">
        <div class="calendar-header-copy">
          <h1>活动日历</h1>
          <div v-if="enabled" class="calendar-header-context">
            <div class="calendar-mobile-context">
              <AccountSwitcher v-if="!subscriptions.accountLoading.value && !subscriptions.accountError.value" :accounts="subscriptions.accounts.value"
                :account-id="subscriptions.account.value?.id || ''" :before-switch="subscriptions.switchAccount" />
              <p v-else-if="subscriptions.accountLoading.value" role="status">正在读取游戏账号…</p>
              <p v-else-if="subscriptions.accountError.value" role="alert">{{ subscriptions.accountError.value }} <button type="button" @click="subscriptions.loadAccounts">重试</button></p>
            </div>
            <button v-if="phone" class="calendar-today-action" type="button" @click="goToday"><LocateFixed :size="17" aria-hidden="true" /> 今天</button>
          </div>
        </div>
        <Teleport :to="mobileViewTools || 'body'" :disabled="!(mobileMine || mobilePublic) || !mobileViewTools">
          <div v-if="enabled" class="calendar-view-tools">
            <button v-if="!phone" class="calendar-today-action" type="button" @click="goToday"><LocateFixed :size="17" aria-hidden="true" /> 今天</button>
            <CalendarViewSwitcher :model-value="currentView" @update:model-value="setView" />
          </div>
        </Teleport>
      </header>
      <div v-if="enabled" class="wrap calendar-content">
        <section class="calendar-subscription-toolbar" aria-label="活动范围与账号">
          <div class="calendar-chips" role="group" aria-label="活动范围">
            <button type="button" :aria-pressed="!mine" @click="setScope(false)">全部活动</button>
            <button type="button" :aria-pressed="mine" @click="setScope(true)">我的日历</button>
          </div>
          <button ref="filterTrigger" class="calendar-filter-trigger" type="button" aria-haspopup="dialog" :aria-expanded="filterOpen" aria-controls="calendar-filter-sheet" :aria-label="`筛选活动，当前：${filterSummary}，已启用 ${activeFilterCount} 个筛选条件`" @click="openFilters">
            <SlidersHorizontal :size="17" aria-hidden="true" /><span>筛选</span>
            <span v-if="activeFilterCount" class="calendar-filter-count" aria-hidden="true">{{ activeFilterCount }}</span>
          </button>
          <p v-if="!phone && !mine && rememberedGame" class="calendar-hint calendar-game-memory" role="status">已记住筛选：{{ rememberedGame }}</p>
          <div v-show="mine || mobilePublic" ref="mobileViewTools" :class="mine ? 'calendar-mine-view-target' : 'calendar-public-view-target'"></div>
          <label v-if="mine && !mobileMine" class="calendar-task-filter">个人活动
            <select :value="taskStatus" aria-label="个人活动状态" @change="setTask($event.target.value, $event.target)">
              <option value="todo">我的待办</option><option value="completed">已完成</option><option value="all">全部订阅</option>
            </select>
          </label>
          <button v-if="mine" type="button" class="calendar-private-add" :disabled="!privateItems.ready.value" @click="privateItems.open(null, anchorDate)"><Plus :size="17" aria-hidden="true" /> 添加私人事项</button>
          <p v-if="mine && !mobileMine && subscriptions.account.value" class="calendar-hint calendar-account-scope">私人事项仅当前账号可见；订阅活动需手动标记本期完成。</p>
          <p v-if="subscriptions.contextNotice.value" class="calendar-hint" role="status">{{ subscriptions.contextNotice.value }}</p>
        </section>
        <div v-if="activeFilterCount" class="calendar-filter-state" aria-label="已启用的筛选">
          <p class="calendar-filter-summary">{{ filterSummary }}</p>
          <div class="calendar-active-filters">
            <button v-for="condition in activeFilters" :key="condition.key" type="button" :aria-label="`取消筛选：${condition.label}`" @click="removeFilter(condition)">
              {{ condition.label }}<X :size="14" aria-hidden="true" />
            </button>
          </div>
          <button v-if="hasClearableFilters" class="calendar-filter-clear" type="button" @click="resetFilters">{{ phone && !hideCompleted ? '清除类型/时间' : '清除筛选' }}</button>
        </div>
        <CalendarFilterSheet :open="filterOpen" :anchor="filterTrigger" :filters="filters" :lock-game="mine" :personal="mobileMine" :task-status="taskStatus" :private-items-hidden="privateItemsHidden" :can-hide-completed="canHideCompleted" :games="CALENDAR_GAMES" :categories="CALENDAR_CATEGORIES" @task="setTask" @change="setFilter" @reset="resetFilters" @close="filterOpen = false" />
        <p v-if="hiddenCompletedCount" class="calendar-hint">
          <span role="status">已隐藏 {{ hiddenCompletedCount }} 项本期已完成的活动</span>
          <button type="button" class="calendar-filter-clear" @click="removeFilter({ key: 'hide_completed', clear: false })">显示</button>
        </p>
        <template v-if="mobilePublic && currentView !== 'agenda'">
          <template v-if="todayInView">
            <p v-if="!loading && !error && !todayCounts.total && visibleItems.length" class="calendar-public-statistics">{{ hideCompleted ? '当前筛选下今日暂无公开活动' : '今日暂无公开活动' }}</p>
            <details v-else-if="loading || error || todayCounts.total" class="calendar-public-statistics">
              <summary>{{ todayStatisticsLabel }}</summary>
              <CalendarTodaySummary :today="today" :counts="todayCounts" :completed-count="todayCompletedCount" :loading="loading" :error="error" />
            </details>
          </template>
        </template>
        <CalendarTodaySummary v-else-if="!mobileMine" :today="today" :counts="todayCounts" :completed-count="todayCompletedCount" :loading="loading" :error="error" />
        <p v-if="!mine && subscriptions.error.value" class="calendar-error" role="alert">个人订阅状态读取失败，公共活动仍可浏览。<button type="button" @click="subscriptions.load">重试订阅</button></p>
        <p v-if="mine && privateItems.notice.value" class="calendar-panel" role="status">{{ privateItems.notice.value }}</p>
        <p v-if="mine && privateItemsHidden" class="calendar-hint" role="status">{{ mobileMine ? '当前筛选仅显示订阅活动，私人事项已隐藏。请在筛选中调整类型、时间或本期状态。' : '当前类型、时间状态或已完成视图仅显示订阅活动，私人事项已隐藏；清除类型/时间筛选或切回我的待办即可查看。' }}</p>
        <ToolTaskPrompt v-if="mine && !subscriptions.account.value" title="先选择或新建游戏账号" />
        <ToolTaskPrompt v-else-if="!(mobilePublic && currentView === 'timeline') && !viewLoading && !viewError && !visibleItems.length"
          class="calendar-filter-empty" :title="calendarEmptyTitle"
          :primary="emptyPrimary" :secondary="hasClearableFilters ? emptyFallback : null"
          @primary="hasClearableFilters ? resetFilters() : runEmptyFallback()" @secondary="runEmptyFallback" />
        <p v-if="viewLoading && !viewError" :class="showCalendarSkeleton ? 'sr-only skeleton-status' : 'calendar-panel'" role="status">正在读取活动日程…</p>
        <div class="calendar-view-content" :class="{ 'skeleton-space': showCalendarSkeleton }" :aria-busy="viewLoading">
          <div v-if="viewError" class="calendar-panel calendar-error" role="alert">
            <p>{{ viewError }}</p><button type="button" @click="retry">重试</button>
          </div>
          <CalendarAgendaView :show-skeleton="showCalendarSkeleton" v-if="currentView === 'agenda'" ref="agendaView" :personal="mobileMine" :compact-public="mobilePublic" :show-rewards="mine" :items="visibleItems" :detail-items="filteredItems" :today="today" :anchor-date="anchorDate" :locate-request="locateRequest" :loading="viewLoading" :error="!!viewError" :detail-error="viewError" @close-detail="clearDetailLink" @retry="retry" />
          <CalendarTimelineView :show-skeleton="showCalendarSkeleton" v-else-if="currentView === 'timeline'" ref="timelineView" :compact-public="mobilePublic" :items="visibleItems" :detail-items="filteredItems" :today="today" :anchor-date="anchorDate" :locate-request="locateRequest" :loading="viewLoading" :error="!!viewError" :detail-error="viewError" :can-create="privateItems.ready.value && !mobilePublic" @select-date="setDate" @create-private="privateItems.open(null, $event)" @close-detail="clearDetailLink" @retry="retry">
            <template v-if="mobilePublic" #empty>
              <ToolTaskPrompt :title="publicEmptyMessage" :primary="emptyPrimary" :secondary="hasClearableFilters ? emptyFallback : null"
                @primary="hasClearableFilters ? resetFilters() : runEmptyFallback()" @secondary="runEmptyFallback" />
            </template>
          </CalendarTimelineView>
          <CalendarMonthView :show-skeleton="showCalendarSkeleton" v-else ref="monthView" :compact-public="mobilePublic" :items="visibleItems" :detail-items="filteredItems" :today="today" :anchor-date="anchorDate" :loading="viewLoading" :error="!!viewError" :detail-error="viewError" :can-create="privateItems.ready.value && !mobilePublic" @select-date="selectMonthDate" @create-private="privateItems.open(null, $event)" @close-detail="clearDetailLink" @retry="retry" />
        </div>
        <section v-if="mine && visibleUnavailable.length" class="calendar-panel" aria-label="不可用的订阅">
          <h2>活动已停用或不可用</h2>
          <article v-for="record in visibleUnavailable" :key="record.event_id" class="calendar-event">
            <p>这项活动已停止提醒，个人记录仍保留。</p>
            <CalendarSubscriptionControls :unavailable="record" />
          </article>
        </section>
        <section class="calendar-contribution" aria-label="社区补充">
          <div class="calendar-contribution-copy">
            <p>发现漏掉的游戏活动？</p>
            <p class="calendar-hint">提交已公布的活动资料，审核通过后会加入日历。</p>
          </div>
          <nav class="calendar-submission-nav calendar-contribution-actions" aria-label="活动资料补充">
            <router-link :to="{ path: '/calendar/suggestions/new', query: filters.game ? { game: filters.game } : {} }">建议补充活动</router-link>
            <router-link class="calendar-contribution-secondary" to="/calendar/suggestions">我的建议</router-link>
            <router-link class="calendar-contribution-secondary" :to="{ path: '/feedback', query: { new: '1', category: 'CALENDAR' } }">反馈日历问题</router-link>
          </nav>
        </section>
      </div>
      <CalendarPrivateItemEditor v-if="subscriptions.account.value" :account="subscriptions.account.value" />
      <SiteFooter v-if="!phone" />
    </main>
  </div>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useCalendarSubscriptions } from '@/composables/useCalendarSubscriptions.js'
import { usePersistedTab } from '@/utils/persistedTab.js'
import { useCalendarPrivateItems } from '@/composables/useCalendarPrivateItems.js'
import CalendarPrivateItemEditor from '@/components/calendar/CalendarPrivateItemEditor.vue'
import { subscriptionScope, subscriptionTask, subscriptionScopeQuery, subscriptionMatchesTask } from '@/data/activityCalendarSubscriptions.js'
import CalendarSubscriptionControls from '@/components/calendar/CalendarSubscriptionControls.vue'
import AccountSwitcher from '@/components/AccountSwitcher.vue'
import ToolTaskPrompt from '@/components/ToolTaskPrompt.vue'
import { isNavigationFailure, NavigationFailureType, useRoute, useRouter } from 'vue-router'
import { X, LocateFixed, SlidersHorizontal, Plus } from '@lucide/vue'
import IslandSidebar from '@/components/IslandSidebar.vue'
import SiteFooter from '@/components/SiteFooter.vue'
import CalendarViewSwitcher from '@/components/calendar/CalendarViewSwitcher.vue'
import CalendarTodaySummary from '@/components/calendar/CalendarTodaySummary.vue'
import CalendarAgendaView from '@/components/calendar/CalendarAgendaView.vue'
import CalendarTimelineView from '@/components/calendar/CalendarTimelineView.vue'
import CalendarMonthView from '@/components/calendar/CalendarMonthView.vue'
import CalendarFilterSheet from '@/components/calendar/CalendarFilterSheet.vue'
import { useViewportTier } from '@/composables/useViewportTier.js'
import { calendarGameFilter, readCalendarGamePreference, saveCalendarGamePreference } from '@/data/calendarGamePreference.js'
import { FEATURE_KEYS, isFeatureEnabled } from '@/config/features.js'
import { listActivityCalendar } from '@/api/activityCalendar.js'
import { revalidatePrivateCalendar, revalidatePublicCalendar } from '@/composables/useCalendarRefresh.js'
import { CALENDAR_DISPLAY_GROUPS } from '@/data/activityCalendarTypes.js'
import { CALENDAR_CATEGORIES, CALENDAR_GAMES, CALENDAR_TIME_FILTERS, CALENDAR_VIEW_STORAGE_KEY, calendarAnchorDate, calendarDateLabel, calendarFilterQuery, calendarFilters, calendarItemsOnDay, calendarRequestRange, calendarView, calendarViewQuery, filterCalendarItems, millisecondsUntilServerMidnight, nextCalendarBoundary, normalizeCalendarItems, serverToday, summarizeCalendarDay, timelineWeekRange } from '@/data/activityCalendar.js'

const route = useRoute(), router = useRouter()
const enabled = isFeatureEnabled(FEATURE_KEYS.ACTIVITY_CALENDAR)
const today = ref(serverToday())
// Width chooses only the initial fallback. User navigation never listens to resize.
const { isPhone: phone, isDesktop } = useViewportTier()
const wide = isDesktop.value
const hideCompletedStorageKey = 'yuanhub.activity-calendar.hide-completed.v1'
let savedView = ''
try { if (enabled) savedView = localStorage.getItem(CALENDAR_VIEW_STORAGE_KEY) || '' } catch { /* Storage can be unavailable in private browsers. */ }
const preferredHideCompleted = ref(false)
try { if (enabled) preferredHideCompleted.value = localStorage.getItem(hideCompletedStorageKey) === '1' } catch { /* The default is to show completed activities. */ }
const preferredGame = ref(enabled ? readCalendarGamePreference() : '')
const rememberedGame = ref(preferredGame.value)
const preferredView = ref(calendarView({}, savedView, wide))
const preferredScope = usePersistedTab('yuanhub.activity-calendar.scope.v1', 'all', ['all', 'mine'])
const mine = computed(() => subscriptionScope(route.query))
const taskStatus = computed(() => subscriptionTask(route.query))
const mobileMine = computed(() => mine.value && phone.value)
const mobilePublic = computed(() => !mine.value && phone.value)
const mobileViewTools = ref(null)
watch(phone, () => {
  const focused = document.activeElement
  nextTick(() => {
    if (focused?.isConnected && document.activeElement !== focused) focused.focus({ preventScroll: true })
    else if (focused && !focused.isConnected) (filterOpen.value ? document.getElementById('calendar-filter-sheet-title') : filterTrigger.value)?.focus({ preventScroll: true })
  })
})
const filters = computed(() => ({ ...calendarFilters(route.query), game: mine.value ? subscriptions.account.value?.game || '' : calendarGameFilter(route.query, preferredGame.value), hide_completed: hideCompleted.value }))
const filterOpen = ref(false), filterTrigger = ref(null), monthView = ref(null), timelineView = ref(null), agendaView = ref(null)
const activeFilters = computed(() => [
  !mine.value && filters.value.game && { key: 'game', label: filters.value.game, clear: '' },
  filters.value.display_group && { key: 'display_group', label: CALENDAR_DISPLAY_GROUPS[filters.value.display_group], clear: '' },
  filters.value.category && { key: 'category', label: CALENDAR_CATEGORIES[filters.value.category], clear: '' },
  filters.value.exclude_recruitment && { key: 'exclude_recruitment', label: '不含招募', clear: false },
  filters.value.status && { key: 'status', label: CALENDAR_TIME_FILTERS[filters.value.status], clear: '' },
  hideCompleted.value && { key: 'hide_completed', label: '隐藏我已完成的', clear: false },
  mobileMine.value && taskStatus.value !== 'todo' && { key: 'task', label: taskStatus.value === 'completed' ? '本期已完成' : '全部订阅', clear: 'todo' },
].filter(Boolean))
const filterSummary = computed(() => activeFilters.value.map(condition => condition.label).join(' · ') || '未启用筛选')
const hasClearableFilters = computed(() => activeFilters.value.some(condition => condition.key !== 'game' && condition.key !== 'task'))
const activeFilterCount = computed(() => activeFilters.value.length)
function openFilters(event) {
  event.currentTarget.focus()
  filterOpen.value = true
}
const currentView = computed(() => calendarView(route.query, preferredView.value, wide))
const anchorDate = computed(() => calendarAnchorDate(route.query, today.value))
const requestRange = computed(() => calendarRequestRange(currentView.value, anchorDate.value, today.value))
const visibleRange = computed(() => mobilePublic.value && currentView.value === 'timeline' ? timelineWeekRange(anchorDate.value) : requestRange.value)
const todayInView = computed(() => visibleRange.value.from <= today.value && today.value <= visibleRange.value.to)
const publicEmptyMessage = computed(() => {
  const { from, to } = requestRange.value
  const options = { month: 'long', day: 'numeric' }
  if (from.slice(0, 4) !== to.slice(0, 4)) options.year = 'numeric'
  return `${activeFilterCount.value ? filterSummary.value + ' ' : ''}在 ${calendarDateLabel(from, options)}–${calendarDateLabel(to, options)} 没有活动`
})
const privateDirty = ref(false)
const subscriptions = useCalendarSubscriptions(enabled, requestRange, computed(() => calendarFilters(route.query).category), privateDirty)
const canHideCompleted = computed(() => !mine.value && subscriptions.permitted.value && !!subscriptions.account.value)
const hideCompleted = computed(() => canHideCompleted.value && preferredHideCompleted.value)
const canShowCompletion = computed(() => canHideCompleted.value && !subscriptions.accountError.value && !subscriptions.error.value)
function isCompleted(item) {
  return canShowCompletion.value && item.game === subscriptions.account.value.game && subscriptionMatchesTask(subscriptions.byId.value[item.id], 'completed')
}
const privateItems = useCalendarPrivateItems(subscriptions, requestRange, mine)
const calendarEmptyTitle = computed(() => {
  if (mobilePublic.value) return publicEmptyMessage.value
  if (!mine.value) return '当前条件下无活动'
  return !subscriptions.count.value && !privateItems.records.value.length ? '我的日历还是空的' : '当前条件下无事项'
})
const emptyFallback = computed(() => {
  if (mine.value) return { label: '浏览全部活动' }
  return todayInView.value ? null : { label: '回到今天' }
})
const emptyPrimary = computed(() => hasClearableFilters.value
  ? { label: mobilePublic.value && !hideCompleted.value ? '清除类型/时间' : '清除筛选' }
  : emptyFallback.value)
function runEmptyFallback() {
  if (mine.value) setScope(false)
  else goToday()
}
watch(privateItems.dirty, value => { privateDirty.value = value }, { immediate: true, flush: 'sync' })
// A committed query update has already passed the shared leave confirmation.
watch(() => route.fullPath, () => { if (subscriptions.dirty.value) subscriptions.discardDrafts(); privateItems.dismiss(); monthView.value?.resetDetail(); timelineView.value?.resetDetail(); agendaView.value?.resetDetail() }, { flush: 'sync' })
const requestKey = computed(() => JSON.stringify({ game: filters.value.game, category: filters.value.category, display_group: filters.value.display_group, ...requestRange.value, today: today.value, identity: subscriptions.identity.value }))
const items = ref([]), summaryItems = ref([]), loading = ref(false), error = ref(''), locateRequest = ref(0)
const todayItems = computed(() => calendarItemsOnDay(filterCalendarItems(summaryItems.value, { ...filters.value, status: '' }), today.value))
const todayCounts = computed(() => summarizeCalendarDay(hideCompleted.value ? todayItems.value.filter(item => !isCompleted(item)) : todayItems.value, today.value))
const todayCompletedCount = computed(() => hideCompleted.value ? 0 : todayItems.value.filter(isCompleted).length)
const todayStatisticsLabel = computed(() => loading.value || error.value || !todayCounts.value.total ? '今日公开活动统计' : `今日开始 ${todayCounts.value.starts} · 结束 ${todayCounts.value.ends} · 进行中 ${todayCounts.value.ongoing}`)
const privateItemsHidden = computed(() => !!(filters.value.category || filters.value.display_group || filters.value.status || (mine.value && taskStatus.value === 'completed')))
const filteredItems = computed(() => {
  const values = mine.value
    ? normalizeCalendarItems(subscriptions.records.value.filter(record => subscriptionMatchesTask(record, taskStatus.value)).map(record => record.item))
    : items.value
  const publicItems = filterCalendarItems(values, filters.value, subscriptions.now.value).map(item => isCompleted(item) ? { ...item, completedForAccount: true } : item)
  return [...publicItems, ...(mine.value && !privateItemsHidden.value ? privateItems.records.value : [])]
    .filter(item => (item.end_date == null || item.end_date >= requestRange.value.from) && item.start_date <= requestRange.value.to)
})
const visibleItems = computed(() => hideCompleted.value ? filteredItems.value.filter(item => !item.completedForAccount) : filteredItems.value)
const hiddenCompletedCount = computed(() => {
  if (!hideCompleted.value) return 0
  const { from, to } = visibleRange.value
  const hidden = filteredItems.value.filter(item => item.completedForAccount && item.start_date <= to && (item.end_date == null || item.end_date >= from))
  const showTodaySummary = !mobilePublic.value || currentView.value !== 'agenda' && todayInView.value
  if (showTodaySummary) hidden.push(...todayItems.value.filter(isCompleted))
  return new Set(hidden.map(item => item.id)).size
})
const visibleUnavailable = computed(() => subscriptions.unavailable.value.filter(record => subscriptionMatchesTask(record, taskStatus.value)))
const viewLoading = computed(() => mine.value ? subscriptions.loading.value || privateItems.loading.value : loading.value)
const viewError = computed(() => mine.value ? subscriptions.error.value || privateItems.error.value : error.value)
const showCalendarSkeleton = computed(() => viewLoading.value && !viewError.value &&
  (!mine.value || !!subscriptions.account.value) && !(mine.value ? subscriptions.records.value.length || privateItems.records.value.length : items.value.length))
let locatedEvent = ''
watch(() => [route.query.event, route.query.detail, visibleItems.value, currentView.value, anchorDate.value, viewLoading.value, subscriptions.accountLoading.value], async () => {
  const eventId = Array.isArray(route.query.event) ? route.query.event[0] : route.query.event
  if (!eventId) { locatedEvent = ''; return }
  if (locatedEvent === eventId) return
  const path = route.fullPath
  await nextTick()
  if (path !== route.fullPath || locatedEvent === eventId) return
  if (currentView.value === 'month' || currentView.value === 'timeline') {
    const view = currentView.value === 'month' ? monthView.value : timelineView.value
    if (viewLoading.value || mine.value && subscriptions.accountLoading.value || !view) return
    view.openEvent(eventId)
    locatedEvent = eventId
    return
  }
  if (route.query.detail === '1') {
    if (viewLoading.value || mine.value && subscriptions.accountLoading.value || !agendaView.value) return
    agendaView.value.openEvent(eventId)
    locatedEvent = eventId
    return
  }
  const card = [...document.querySelectorAll('article.calendar-event[data-event-id]')].find(node => node.dataset.eventId === eventId)
  // 链接定位只消费一次，后续选日或切视图由当前操作接管滚动。
  if (card) locatedEvent = eventId
  card?.scrollIntoView?.({ block: 'nearest', behavior: 'instant' })
  card?.querySelector('.calendar-event-title')?.focus({ preventScroll: true })
}, { flush: 'post' })
function clearDetailLink() {
  if (!route.query.event) return
  const query = { ...route.query }; delete query.event; delete query.detail
  return router.replace({ query })
}
function retry() { if (mine.value) { void subscriptions.load(); void privateItems.load() } else void load() }
async function setScope(value) {
  const failure = await router.replace({ query: subscriptionScopeQuery(route.query, value) })
  if (!failure || isNavigationFailure(failure, NavigationFailureType.duplicated)) preferredScope.value = value ? 'mine' : 'all'
  return failure
}
function setTask(value, input) {
  if (input) input.value = taskStatus.value
  const query = { ...route.query, task: value }; delete query.pending
  return router.replace({ query })
}
let generation = 0, publicContext = ''
let dayTimer = null, minuteTimer = null, boundaryTimer = null, lastRefresh = 0
let previousNow = Date.now(), deferredRefresh = false
function checkServerDate() {
  if (subscriptions.dirty.value) { deferredRefresh = true; return }
  today.value = serverToday()
  clearTimeout(dayTimer)
  dayTimer = setTimeout(checkServerDate, millisecondsUntilServerMidnight() + 100)
}
function refreshVisible(event) {
  if (document.visibilityState === 'hidden') return
  if (subscriptions.dirty.value) { deferredRefresh = true; return }
  const wasDeferred = deferredRefresh
  deferredRefresh = false
  checkServerDate()
  subscriptions.now.value = Date.now()
  scheduleBoundary()
  const subscriptionsChanged = subscriptions.flushChanged()
  const privateChanged = privateItems.flushChanged()
  if ((!wasDeferred && Date.now() - lastRefresh < 1000) || subscriptions.dirty.value) return
  lastRefresh = Date.now()
  if (!subscriptionsChanged) void subscriptions.load()
  if (!privateChanged && privateItems.ready.value) {
    revalidatePrivateCalendar(event, subscriptions.identity.value, subscriptions.account.value?.id)
    void privateItems.load()
  }
  if (subscriptions.permitted.value) {
    revalidatePublicCalendar(event)
    void load()
  }
}
function onVisibilityChange(event) { if (document.visibilityState === 'visible') refreshVisible(event) }
function restoreScope() {
  // 同一历史条目再次挂载时保留原来的范围，避免前进、后退被新偏好改写。
  try {
    const state = window.history.state
    if (state?.calendarVisit === performance.timeOrigin) return
    if (state?.current === route.fullPath) window.history.replaceState({ ...state, calendarVisit: performance.timeOrigin }, '')
  } catch { return } // 历史记录受限时只按 URL 显示。
  if (subscriptions.permitted.value && !Object.keys(route.query).length && preferredScope.value === 'mine') {
    void router.replace({ query: subscriptionScopeQuery(route.query, true), hash: route.hash })
  }
}
onMounted(() => {
  if (!enabled) return
  restoreScope()
  checkServerDate()
  document.addEventListener('visibilitychange', onVisibilityChange)
  window.addEventListener('pageshow', refreshVisible)
  minuteTimer = setInterval(() => {
    if (document.visibilityState === 'hidden') return
    if (subscriptions.dirty.value) { deferredRefresh = true; return }
    const next = Date.now()
    subscriptions.now.value = next
    const crossed = subscriptions.records.value.some(record => record.item?.end_at && Date.parse(record.item.end_at) > previousNow && Date.parse(record.item.end_at) <= next)
    previousNow = next
    if (crossed && !subscriptions.dirty.value) void subscriptions.load()
  }, 60000)
})
onBeforeUnmount(() => {
  generation++
  clearTimeout(dayTimer)
  document.removeEventListener('visibilitychange', onVisibilityChange)
  window.removeEventListener('pageshow', refreshVisible)
  clearInterval(minuteTimer)
  clearTimeout(boundaryTimer)
})
function rememberGame(game) {
  preferredGame.value = game
  rememberedGame.value = saveCalendarGamePreference(game) ? game : ''
}
function rememberHideCompleted(value) {
  preferredHideCompleted.value = value
  try { localStorage.setItem(hideCompletedStorageKey, value ? '1' : '0') } catch { /* The active filter still works. */ }
}
async function setFilter(patch) {
  if (Object.hasOwn(patch, 'hide_completed')) {
    if (!canHideCompleted.value) return
    if (patch.hide_completed && subscriptions.dirty.value) {
      const epoch = subscriptions.epoch.value
      if (!await subscriptions.confirmDiscard() || !canHideCompleted.value || epoch !== subscriptions.epoch.value) return true
      subscriptions.discardDrafts()
    }
    rememberHideCompleted(patch.hide_completed)
    return
  }
  const value = { ...patch }, publicScope = !mine.value
  if (!publicScope) delete value.game
  const query = calendarFilterQuery(publicScope ? { ...route.query, game: filters.value.game } : route.query, value)
  const failure = await router.replace({ query })
  if ((!failure || isNavigationFailure(failure, NavigationFailureType.duplicated)) && publicScope && Object.hasOwn(value, 'game')) rememberGame(value.game)
  return failure
}
async function removeFilter(condition) {
  const failure = await (condition.key === 'task' ? setTask(condition.clear) : setFilter({ [condition.key]: condition.clear }))
  if (failure) return
  await nextTick()
  filterTrigger.value?.focus({ preventScroll: true })
}
async function resetFilters() {
  const query = calendarFilterQuery(route.query, { category: '', display_group: '', exclude_recruitment: false, status: '' })
  if (mine.value && !route.query.task && taskStatus.value === 'all') query.task = 'all'
  delete query.pending
  const failure = await router.replace({ query })
  const resetHidden = hideCompleted.value && (!failure || isNavigationFailure(failure, NavigationFailureType.duplicated))
  if (resetHidden) rememberHideCompleted(false)
  if ((failure && !resetHidden) || filterOpen.value) return failure
  await nextTick()
  filterTrigger.value?.focus({ preventScroll: true })
}
async function setView(view) {
  const query = calendarViewQuery(route.query, { view }, today.value)
  delete query.event
  const failure = await router.replace({ query })
  if (failure) return
  preferredView.value = view
  try { localStorage.setItem(CALENDAR_VIEW_STORAGE_KEY, view) } catch { /* In-memory preference still works. */ }
}
function setDate(date) {
  const query = calendarViewQuery(route.query, { view: currentView.value, date }, today.value)
  delete query.event
  return router.replace({ query })
}
async function selectMonthDate(date, afterSelect) {
  const failure = await setDate(date)
  if (!failure || isNavigationFailure(failure, NavigationFailureType.duplicated)) afterSelect?.()
}
async function goToday() {
  const failure = await setDate(today.value)
  if (!failure || isNavigationFailure(failure, NavigationFailureType.duplicated)) locateRequest.value++
}
async function load() {
  if (!enabled) return
  if (subscriptions.dirty.value) { deferredRefresh = true; return }
  const token = ++generation
  const replacing = publicContext !== requestKey.value
  publicContext = requestKey.value
  const selectedFilters = { game: filters.value.game, category: filters.value.category }, range = { ...requestRange.value }, date = today.value
  loading.value = replacing || !items.value.length
  error.value = ''
  if (replacing) { items.value = []; summaryItems.value = [] }
  const needsSummary = date < range.from || date > range.to
  const normalize = values => normalizeCalendarItems(values).filter(item => (!selectedFilters.game || item.game === selectedFilters.game) && (!selectedFilters.category || item.category === selectedFilters.category))
  try {
    const onRevalidated = () => { if (token === generation) void load() }
    const [result, summary] = await Promise.all([
      listActivityCalendar({ ...selectedFilters, ...range }, onRevalidated),
      needsSummary ? listActivityCalendar({ ...selectedFilters, from: date, to: date }, onRevalidated) : Promise.resolve(null),
    ])
    if (token !== generation) return
    if (subscriptions.dirty.value) { deferredRefresh = true; return }
    items.value = normalize(result?.items).filter(item => (item.end_date == null || item.end_date >= range.from) && item.start_date <= range.to)
    summaryItems.value = needsSummary ? normalize(summary?.items) : items.value
  } catch (err) {
    if (token === generation) {
      if (subscriptions.dirty.value) deferredRefresh = true
      else error.value = err?.message || '活动日程读取失败，请重试。'
    }
  } finally {
    if (token === generation) loading.value = false
  }
}
watch(requestKey, load, { immediate: true, flush: 'sync' })
watch(subscriptions.dirty, value => { if (!value && deferredRefresh) refreshVisible() })
function scheduleBoundary() {
  clearTimeout(boundaryTimer)
  if (!subscriptions.dirty.value) subscriptions.now.value = Date.now()
  const next = nextCalendarBoundary([...items.value, ...normalizeCalendarItems(subscriptions.records.value.map(record => record.item))])
  if (Number.isFinite(next)) boundaryTimer = setTimeout(() => {
    if (subscriptions.dirty.value) { deferredRefresh = true; return }
    subscriptions.now.value = Date.now()
    const crossed = subscriptions.records.value.some(record => record.item?.end_at && Date.parse(record.item.end_at) > previousNow && Date.parse(record.item.end_at) <= subscriptions.now.value)
    previousNow = subscriptions.now.value
    if (crossed) void subscriptions.load()
    scheduleBoundary()
  }, Math.min(2147483647, next - Date.now() + 50))
}
watch(() => [items.value, subscriptions.records.value], scheduleBoundary)
</script>

<style src="./calendar.css"></style>
<style src="./calendarDesktop.css"></style>
<style src="./calendarMobile.css"></style>
<style src="./public-calendar.css"></style>
<style src="./public-calendarDesktop.css"></style>
<style src="./public-calendarMobile.css"></style>
<style scoped>
/* 刻意共享字段外观与动效；布局和密度由独立双端文件持有。 */
.calendar-public .calendar-header h1 { color: var(--theme-strong-text, var(--tea)); }
/* 手机目标承接视图工具，仅桌面隐藏空占位。 */
@media (min-width: 768px) { .calendar-mine-view-target { display: none; } }
</style>
<style scoped src="./calendarPageDesktop.css"></style>
<style scoped src="./calendarPageMobile.css"></style>

<template>
  <Teleport :to="previewTarget || 'body'" :disabled="!previewTarget">
    <div v-if="previewTarget" class="daily-preview" :aria-busy="previewLoading || saving">
      <header class="daily-heading"><h3>今日刷取</h3><time :datetime="date">{{ dateLabel }}</time></header>
      <TodayCardLoading :loading="previewLoading" :has-snapshot="!!snapshot" :rows="0" label="正在读取今日刷取安排…" />
      <TodayTrainingDailySkeleton v-if="previewLoading && !snapshot && !error && !contextError" />
      <div v-if="error" class="daily-error" :class="{ 'today-card-feedback': snapshot }" role="alert"><p>{{ error }}</p><button v-if="!denied" type="button" :disabled="loading || saving" @click="load(true)">读取最新状态</button></div>
      <template v-if="snapshot">
        <div v-if="sourceStatus === 'no_schedule'" class="daily-unsaved">
          <p><strong>尚未保存体力日程</strong>，首页暂不显示刷取安排。</p>
          <router-link class="daily-details" :to="plannerTo">去保存日程<ChevronRight :size="15" aria-hidden="true" /></router-link>
        </div>
        <div v-else-if="planInactive" class="daily-unsaved">
          <p><strong>{{ sourceMessage }}</strong></p>
          <router-link class="daily-details" :to="plannerTo">去养成规划<ChevronRight :size="15" aria-hidden="true" /></router-link>
        </div>
        <p v-else-if="sourceMessage" class="daily-hint">{{ sourceMessage }}</p>
        <template v-if="!planInactive && sourceItems.length">
          <template v-if="!added || snapshot.needs_update">
            <ul class="daily-source-list">
              <li v-for="item in sourceItems" :key="item.id" class="daily-source-row">
                <span class="daily-item-name"><b>{{ item.name }}</b><span v-if="item.stage" class="daily-stage">{{ item.stage }}</span><span class="daily-count">×{{ item.count }}</span></span>
                <strong class="daily-cost">−{{ item.count * item.cost_per }}</strong>
              </li>
            </ul>
            <p class="daily-total">共 <b>{{ totalCount }}</b> 次 · 预计消耗 <strong>{{ totalCost }}</strong> 体力</p>
          </template>
          <p v-else class="daily-summary">
            <template v-if="trainingCount">历练 <b>{{ trainingCount }}</b> 次 · </template>
            <template v-if="plannedStage624">6-24 <b>×{{ plannedStage624.count }}</b> · </template>
            <strong>{{ totalCost }}</strong> 体力
          </p>
        </template>
        <p v-if="snapshot.needs_update" class="daily-warning">今日规划已变化，待办仍保留原安排。更新会保留已完成次数。</p>
        <button v-if="!planInactive && (sourceItems.length || snapshot.needs_update || added)" type="button" class="daily-adopt" :class="{ 'is-added': added && !snapshot.needs_update }" :aria-busy="saving && savingAdoption === 'source'" :disabled="locked || (!snapshot.needs_update && added) || sourceStatus !== 'ready'" @click="adopt()">
          <Loader2 v-if="saving && savingAdoption === 'source'" class="btn-spinner" :size="18" aria-hidden="true" /><Check v-else-if="added && !snapshot.needs_update" :size="18" aria-hidden="true" /><Plus v-else :size="18" aria-hidden="true" />
          {{ snapshot.needs_update ? '更新今日待办' : added ? '已加入今日待办' : '加入今日待办' }}
        </button>
        <div v-if="!planInactive" class="daily-requirement">
          <p v-if="required" class="daily-hint">{{ dutyActivity ? dutyActivity.title + '进行中 · ' : '' }}每日任务需 {{ required }} 次历练</p>
          <p v-if="calendarError" class="daily-error" :class="{ 'today-card-feedback': required }" role="alert">活动日历读取失败，暂时无法确认每日任务次数。 <button type="button" :disabled="calendarLoading" @click="calendarRefresh++">重试</button></p>
          <TodayCardLoading v-else-if="!required" :loading="true" label="正在确认每日任务次数…" />
        </div>
        <section v-if="missing > 0" class="daily-reserve" aria-labelledby="daily-reserve-title">
          <h4 id="daily-reserve-title">储备补足 · 还差 {{ missing }} 次</h4>
          <p v-if="sourceStatus === 'no_schedule'" class="daily-hint">仅按每日任务所需次数补足。</p>
          <p v-if="reserveError" class="daily-error" :class="{ 'today-card-feedback': reserveState }" role="alert">{{ reserveError }} <button type="button" :disabled="reserveLoading || calendarLoading" @click="reserveRefresh++">重试</button></p>
          <TodayCardLoading v-else-if="!reserveState && !calendarError" :loading="true" label="正在读取储备方案和库存…" />
          <p v-if="reserveMessage" class="daily-hint" role="status">
            {{ reserveMessage }}
            <router-link v-if="reserveState?.status === 'no_plan'" :to="reserveTo">前往储备试算</router-link>
          </p>
          <ul v-if="recommendations.length" class="daily-source-list">
            <li v-for="item in recommendations" :key="item.id" class="daily-source-row">
              <span class="daily-item-name"><b>{{ item.name }}</b><span class="daily-stage">{{ item.stage }}</span><span class="daily-count">×{{ item.count }}</span></span>
              <strong class="daily-cost">−{{ item.count * item.cost_per }}</strong>
            </li>
          </ul>
          <button v-if="reserveAction" type="button" class="daily-adopt"
            :class="{ 'is-added': reserveMatches, 'is-secondary': sourceStatus === 'ready' && (snapshot.needs_update || !added && sourceItems.length) }"
            :aria-busy="saving && savingAdoption === 'reserve'" :disabled="locked || reserveMatches || reserveUnconfirmed" aria-describedby="daily-reserve-title" @click="adopt(true)">
            <Loader2 v-if="saving && savingAdoption === 'reserve'" class="btn-spinner" :size="18" aria-hidden="true" /><Check v-else-if="reserveMatches" :size="18" aria-hidden="true" /><Plus v-else :size="18" aria-hidden="true" />
            {{ reserveMatches ? '已加入今日待办' : reserveAdded ? '更新今日待办' : '加入今日待办' }}
          </button>
        </section>
        <p v-else-if="missing === 0 && reserveAdded" class="daily-hint">
          今日规划已够每日要求。 <button type="button" :disabled="locked || reserveUnconfirmed" @click="adopt(true)">更新储备补足</button>
        </p>
      </template>
      <p :class="notice ? 'daily-notice today-card-feedback' : 'sr-only skeleton-status'" role="status">{{ notice }}</p>
      <p v-if="tasks.length && !showTodos" class="daily-hint">首页待办已隐藏，可在「自定义首页」中开启。</p>
      <router-link v-if="snapshot && sourceStatus !== 'no_schedule' && !planInactive" class="daily-details" :to="plannerTo">查看完整规划<ChevronRight :size="15" aria-hidden="true" /></router-link>
      <p v-if="snapshot" class="daily-cloud">北京时间 05:00 换日</p>
    </div>
  </Teleport>
  <Teleport :to="todosTarget || 'body'" :disabled="!todosTarget" defer>
    <section v-if="showTodos && (tasks.length || error && !previewTarget)" class="daily-todos" aria-labelledby="daily-todos-title" :aria-busy="readBusy || saving">
      <header class="daily-heading"><h2 id="daily-todos-title" ref="todoHeading" tabindex="-1"><ListChecks :size="19" aria-hidden="true" />今日待办</h2><span v-if="tasks.length" class="daily-progress" :aria-label="`已完成 ${completedTasks} 项，共 ${tasks.length} 项待办`">{{ completedTasks }}/{{ tasks.length }}</span></header>
      <h3>养成刷取</h3><p class="daily-hint">{{ planName }} · {{ dateLabel }}</p>
      <div v-if="contextError" class="daily-error" :class="{ 'today-card-feedback': snapshot }" role="alert"><p>{{ contextError }}</p><button type="button" @click="emit('retry-context')">重新读取养成信息</button></div>
      <TodayCardLoading :loading="readBusy" :has-snapshot="!!snapshot" :rows="0" label="正在同步养成待办…" />
      <p v-if="snapshot?.needs_update" class="daily-warning">规划已变化，以下仍是原待办，请核对后更新。</p>
      <div v-if="error" class="daily-error" :class="{ 'today-card-feedback': snapshot && !contextError }" role="alert"><p>{{ error }}</p><button v-if="!denied" type="button" :disabled="loading || saving" @click="load(true)">读取最新状态</button></div>
      <ul class="daily-task-list">
        <li v-for="task in tasks" :key="task.reserve ? 'reserve-' + task.id : task.id" :class="{ 'is-completed': task.done }">
          <label class="daily-task-row">
            <input type="checkbox" :checked="task.done" :disabled="locked" :aria-label="`${task.reserve ? '储备补足 · ' : ''}${task.name}${task.stage ? ' ' + task.stage : ''} ×${task.displayCount}，${task.done ? '已完成' : '待完成'}`" @change="toggle(task, $event)" />
            <span class="daily-task-copy"><span class="daily-item-name"><b>{{ task.name }}</b><span v-if="task.stage" class="daily-stage">{{ task.stage }}</span><span class="daily-count">×{{ task.displayCount }}</span><span v-if="task.reserve" class="daily-task-source">储备补足</span></span>
              <small v-if="task.remaining">{{ task.completed_count ? `已完成 ${task.completed_count} 次，还需 ${task.remaining} 次 · ` : '' }}预计消耗 {{ task.remaining * task.cost_per }} 体力</small>
              <small v-else-if="task.count < task.completed_count">保留已完成的 {{ task.completed_count }} 次</small>
            </span>
            <span v-if="task.done" class="daily-done">已完成</span>
          </label>
          <div v-if="task.count > 1" class="daily-task-stepper">
            <button type="button" class="daily-task-step" :disabled="locked || task.completed_count === 0"
              :aria-label="`${task.reserve ? '储备补足 · ' : ''}${task.name}${task.stage ? ' ' + task.stage : ''} 少记一次`" @click="write(task, { completed_count: task.completed_count - 1 })">−</button>
            <span aria-live="polite">已完成 {{ task.completed_count }}/{{ task.count }}</span>
            <button type="button" class="daily-task-step" :disabled="locked || task.completed_count >= task.count"
              :aria-label="`${task.reserve ? '储备补足 · ' : ''}${task.name}${task.stage ? ' ' + task.stage : ''} 多记一次`" @click="write(task, { completed_count: task.completed_count + 1 })">+</button>
          </div>
        </li>
      </ul>
      <p v-if="tasks.length" class="daily-total">{{ tasks.length === completedTasks ? '养成刷取已全部完成' : `还有 ${tasks.length - completedTasks} 项待完成` }}</p>
      <p v-if="!previewTarget" :class="notice ? 'daily-notice today-card-feedback' : 'sr-only skeleton-status'" role="status">{{ notice }}</p>
      <p class="daily-footnote"><Info :size="14" aria-hidden="true" />勾选或调整次数仅记录完成进度</p>
    </section>
  </Teleport>
</template>

<script setup>
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Check, ChevronRight, Info, ListChecks, Loader2, Plus } from '@lucide/vue'
import TodayTrainingDailySkeleton from '../skeleton/TodayTrainingDailySkeleton.vue'
import TodayCardLoading from './TodayCardLoading.vue'
import { auth } from '../../store/auth.js'
import { subscribeAccountEvents } from '../../store/accountEvents.js'
import { listTodayActivities } from '../../api/activityCalendar.js'
import { revalidatePublicCalendar } from '../../composables/useCalendarRefresh.js'
import { getCurrent as getInventoryCurrent } from '../../api/inventory.js'
import { getOperatorReserveWorkspace } from '../../api/operator.js'
import { hasRestoredRead } from '../../api/readCache.js'
import { getOperatorDailyTasks, adoptOperatorDailyTasks, completeOperatorDailyTask, replaceOperatorReserveTasks } from '../../api/operatorDailyTasks.js'
import { refreshAndroidTodoWidget } from '../../platform/androidWidgetBridge.js'
import { addCalendarDays, calendarTimeBounds, millisecondsUntilServerMidnight, normalizeCalendarItems, serverToday } from '../../data/activityCalendar.js'
import { monthlyCardTrainingLimit } from '../../data/dailyStaminaSources.js'
import { reservePlanRequirements, reserveTrainingPlan } from '../../data/operatorReservePlans.js'
import { TRAINING_DAILY_LIMIT, TRAINING_GROUPS } from '../../data/operatorTraining.js'
import { STAGE_624_ENTRY_ID, dailyTrainingStatus, decodeDailyTraining, exceedsDailyTrainingLimit, recommendReserveTraining, sameTrainingTargets, stage624TaskView, trainingTaskView } from '../../data/todayTraining.js'
import { businessDate, nextBusinessDayStartIso } from '../../utils/businessDay.js'
import { trainingStartDateLabel } from '../../data/operatorTrainingPlans.js'
import { dialog } from '../../utils/dialog.js'

const props = defineProps({ accountId: { type: String, required: true }, game: { type: String, default: '' }, planId: { type: String, required: true },
  planName: { type: String, default: '' }, trainingLevels: { type: Object, default: null }, contextReady: { type: Boolean, default: true }, refreshVersion: { type: Number, default: 0 }, contextError: { type: String, default: '' }, previewTarget: { default: null },
  monthlyCard: { type: Object, default: null }, todosTarget: { type: String, default: '' }, showTodos: { type: Boolean, default: true } })
const owner = computed(() => auth.isLoggedIn ? String(auth.userInfo?.id || '') : '')
const emit = defineEmits(['retry-context'])
const todoHeading = ref(null)
const date = ref(businessDate())
const dailyLimit = computed(() => monthlyCardTrainingLimit(props.monthlyCard, date.value))
const key = computed(() => JSON.stringify([owner.value, props.accountId, props.game, props.planId, date.value]))
const dateLabel = computed(() => `${Number(date.value.slice(5, 7))}月${Number(date.value.slice(8, 10))}日`)
const plannerTo = { path: '/operator', query: { tab: 'tracking' } }
const reserveTo = { path: '/operator', query: { tab: 'tracking', planner: 'reserve' } }
const snapshot = ref(null), loading = ref(false), saving = ref(false), error = ref(''), denied = ref(false), notice = ref(''), confirming = ref(false)
const savingAdoption = ref('')
const firstReadPending = computed(() => !snapshot.value && !error.value && !props.contextError)
const readBusy = computed(() => loading.value || firstReadPending.value || (!props.contextReady && !props.contextError))
const waitForOverview = computed(() => firstReadPending.value && !hasRestoredRead(owner.value, 'training-daily', props.accountId))
defineExpose({ firstReadPending: waitForOverview })
const plannedStage624 = computed(() => snapshot.value?.source.stage624)
const sourceItems = computed(() => [
  ...(snapshot.value?.source.items || []).map(trainingTaskView),
  ...(plannedStage624.value ? [stage624TaskView(plannedStage624.value)] : [])
])
const tasks = computed(() => [
  ...(snapshot.value?.tasks || []).map(trainingTaskView),
  ...(snapshot.value?.stage624 ? [stage624TaskView(snapshot.value.stage624)] : []),
  ...(snapshot.value?.reserve_tasks || []).map(item => ({ ...trainingTaskView(item), reserve: true }))
])
const trainingCount = computed(() => (snapshot.value?.source.items || []).reduce((sum, item) => sum + item.count, 0))
const totalCount = computed(() => trainingCount.value + (plannedStage624.value?.count || 0))
const totalCost = computed(() => sourceItems.value.reduce((sum, item) => sum + item.count * item.cost_per, 0))
const added = computed(() => snapshot.value?.schedule_adopted)
const completedTasks = computed(() => tasks.value.filter(task => task.done).length)
const sourceStatus = computed(() => {
  const status = snapshot.value?.source.status
  return status === 'ready' && exceedsDailyTrainingLimit(snapshot.value, dailyLimit.value) ? 'daily_limit' : status
})
const planInactive = computed(() => ['not_started', 'plan_paused'].includes(sourceStatus.value))
const sourceMessage = computed(() => {
  if (sourceStatus.value === 'plan_paused') return '清单已暂停'
  if (sourceStatus.value === 'not_started') {
    const start = snapshot.value.source.start_date
    return start ? trainingStartDateLabel(start) : '清单尚未开始'
  }
  return sourceStatus.value === 'daily_limit'
    ? `新方案加上已完成或储备补足次数超过同类历练每日 ${dailyLimit.value} 次，请调整待办或规划。` +
      (dailyLimit.value === TRAINING_DAILY_LIMIT ? '昭阳月卡可在养成规划的「我的体力来源」设置。' : '')
    : dailyTrainingStatus[sourceStatus.value] || ''
})
const locked = computed(() => !owner.value || !props.contextReady || !snapshot.value || loading.value || saving.value || confirming.value || !!error.value || denied.value)

const previewVisible = computed(() => !!(owner.value && props.previewTarget))
const calendar = ref(null), calendarLoading = ref(false), calendarError = ref(false), calendarNow = ref(Date.now()), calendarRefresh = ref(0)
const calendarDay = computed(() => serverToday(new Date(calendarNow.value)))
const dutyActivity = computed(() => calendar.value?.find(item => item.start <= calendarNow.value && calendarNow.value < item.end))
const required = computed(() => calendar.value ? (dutyActivity.value ? 5 : 3) : null)
const missing = computed(() => snapshot.value && !planInactive.value && required.value
  ? Math.max(0, required.value - (sourceStatus.value === 'ready' ? trainingCount.value : 0)) : null)
const needsReserve = computed(() => missing.value > 0)
const reserveState = ref(null), reserveLoading = ref(false), reserveError = ref(''), reserveRefresh = ref(0)
const reserveUnconfirmed = computed(() => calendarLoading.value || calendarError.value || reserveLoading.value || !!reserveError.value)
const previewLoading = computed(() => readBusy.value || calendarLoading.value || reserveLoading.value)
const recommendation = computed(() => {
  if (missing.value === 0) return []
  if (!needsReserve.value || !reserveState.value) return null
  const plan = reserveState.value.plan
  if (!plan) return []
  const { source, tasks, reserve_tasks: reserveTasks } = snapshot.value
  return recommendReserveTraining(plan, source.items, tasks, reserveTasks, missing.value, dailyLimit.value)
})
const recommendations = computed(() => (recommendation.value || []).map(trainingTaskView))
const reserveAdded = computed(() => snapshot.value?.reserve_tasks.some(item => item.count > 0))
const reserveMatches = computed(() => recommendation.value !== null && sameTrainingTargets(recommendation.value, snapshot.value.reserve_tasks))
const reserveAction = computed(() => recommendations.value.length || reserveAdded.value && recommendation.value !== null)
const reserveMessage = computed(() => {
  if (!reserveState.value) return ''
  if (reserveState.value.status === 'no_plan') return '在培养储备添加方案和培养目标后，可获得历练推荐。'
  const plan = reserveState.value.plan
  if (!plan.gapCount) return '储备材料已满足。'
  if (!plan.groups.length) return plan.blocked ? '储备所需的历练层数尚未开放。' : '剩余储备材料可通过其他途径获得。'
  const available = recommendations.value.reduce((sum, item) => sum + item.count, 0)
  if (available < missing.value) return available
    ? `受同类历练每日 ${dailyLimit.value} 次上限限制，可补足 ${available} 次。` : '所需历练已达到今日同类次数上限。'
  return ''
})

let generation = 0, alive = true, refreshTimer = null, dayTimer = null, unsubscribe = null, refreshAgain = false
let noticeTimer
let initialLoadPending = false, calendarTimer = null, reserveTimer = null
let lastCalendarRead = 0
let tasksChangedWhileHidden = false, reserveChangedWhileHidden = false
const ticket = () => [generation, key.value]
const current = token => alive && token[0] === generation && token[1] === key.value && !!owner.value
function reject(errorValue) {
  denied.value = [401, 403].includes(errorValue?.status) || errorValue?.status === 404
  if (denied.value) snapshot.value = null
  error.value = denied.value ? '账号、清单或权限已失效，请刷新首页后重试。' : errorValue?.message || '养成待办暂时无法读取，请重试。'
}

function syncCalendarClock() {
  clearTimeout(calendarTimer)
  const now = Date.now()
  calendarNow.value = now
  if (!previewVisible.value) return
  const changes = (calendar.value || []).flatMap(item => [item.start, item.end]).filter(time => time > now)
  calendarTimer = setTimeout(syncCalendarClock, Math.min(millisecondsUntilServerMidnight(new Date(now)), ...changes.map(time => time - now)) + 25)
}
watch([key, previewVisible, calendarDay, () => props.refreshVersion, calendarRefresh], async ([context, show, day], previous, onCleanup) => {
  let stale = false
  onCleanup(() => { stale = true })
  if (!show || context !== previous?.[0] || day !== previous?.[2]) { calendar.value = null; calendarError.value = false }
  calendarLoading.value = show
  syncCalendarClock()
  if (!show) return
  lastCalendarRead = Date.now()
  const game = props.game
  try {
    const result = await listTodayActivities(game, day, () => { if (!stale) calendarRefresh.value++ })
    if (stale) return
    if (!Array.isArray(result?.items)) throw new Error('活动日历格式不正确')
    const from = addCalendarDays(day, -1), to = addCalendarDays(day, 1)
    const candidates = result.items.filter(item => item?.enabled !== false && item?.game === game && item.title?.includes('查岗')
      && !(item.start_date > to || item.end_date && item.end_date < from))
    const activities = normalizeCalendarItems(candidates)
    if (activities.length !== candidates.length || activities.some(item => item.start_time && !item.start_at || item.end_time && !item.end_at)) {
      throw new Error('查岗活动时间不完整')
    }
    calendar.value = activities.map(item => ({ title: item.title, ...calendarTimeBounds(item) }))
    calendarError.value = false
    syncCalendarClock()
  } catch {
    if (!stale) calendarError.value = true
  } finally {
    if (!stale) calendarLoading.value = false
  }
}, { immediate: true })

watch([key, previewVisible, needsReserve, dailyLimit, () => props.contextReady, () => props.refreshVersion, reserveRefresh, calendarLoading, calendarError], ([context, show, needs, , ready], previous, onCleanup) => {
  let stale = false
  onCleanup(() => {
    stale = true
    clearTimeout(reserveTimer)
    reserveTimer = null
  })
  if (context !== previous?.[0] || !show || !needs) {
    reserveState.value = null; reserveError.value = ''
  }
  reserveLoading.value = show && needs && ready && !calendarLoading.value && !calendarError.value
  if (!reserveLoading.value) return
  reserveTimer = setTimeout(async () => {
    reserveTimer = null
    if (stale) return
    const account = props.accountId, game = props.game, user = owner.value
    let failure = '培养储备读取失败'
    try {
      const workspace = await getOperatorReserveWorkspace(account, () => { if (!stale) reserveRefresh.value++ })
      if (stale) return
      if (workspace?.schema_version !== 1 || workspace.account_id !== account || !Array.isArray(workspace.plans)) {
        throw new Error('方案的账号或格式不匹配')
      }
      if (workspace.read_only || workspace.game_snapshot !== game) throw new Error('储备方案所属游戏与当前账号不一致')
      const plan = workspace.plans.find(plan => plan?.id === workspace.active_plan_id)
      if (!plan && (workspace.plans.length || workspace.active_plan_id != null)) throw new Error('找不到正在使用的储备方案')
      if (!plan || Array.isArray(plan.demands) && !plan.demands.length) {
        reserveState.value = { status: 'no_plan' }
        reserveError.value = ''
        return
      }
      failure = '当前库存读取失败'
      const stock = await getInventoryCurrent({ accountId: account, entityType: 'item' }, { expectedUserId: user, fresh: true })
      if (stale) return
      const inventory = Array.isArray(stock) && stock.length === 1 ? stock[0] : null
      if (Array.isArray(stock) && !stock.length) throw new Error('请先同步当前账号的材料库存')
      if (inventory?.account_id !== account || inventory.entity_type !== 'item' || !inventory.entries ||
          typeof inventory.entries !== 'object' || Array.isArray(inventory.entries)) throw new Error('库存的账号或格式不匹配')
      const entries = Object.entries(inventory.entries).map(([id, entry]) => [id, entry?.count])
      if (entries.some(([, count]) => !Number.isSafeInteger(count) || count < 0)) throw new Error('材料库存数量不完整')
      failure = '培养储备暂无法计算'
      const calculation = reservePlanRequirements(plan, Object.fromEntries(entries))
      if (!calculation.shortage) throw new Error(calculation.unsupportedReasons[0]?.message || '储备缺口未知')
      const levels = props.trainingLevels
      if (!TRAINING_GROUPS.every(group => Number.isInteger(levels?.[group.id]) && levels[group.id] > 0 && levels[group.id] <= group.stages.length)) {
        throw new Error('历练层数暂不可用')
      }
      reserveState.value = { plan: reserveTrainingPlan(calculation.shortage, levels, dailyLimit.value) }
      reserveError.value = ''
    } catch (err) {
      if (stale) return
      if ([401, 403].includes(err?.status) || err?.code === 'account_not_found') reserveState.value = null
      reserveError.value = failure + (err?.message ? `，${err.message}。` : '。')
    } finally {
      if (!stale) reserveLoading.value = false
    }
  }, 80)
}, { immediate: true })

async function load(explicit = false) {
  if (!owner.value || !props.accountId || !props.planId || !props.contextReady || denied.value || !alive) return
  if (loading.value || saving.value || confirming.value) { refreshAgain = true; return }
  if (error.value && !explicit) return
  const token = ticket(), account = props.accountId, plan = props.planId, day = date.value, user = owner.value
  loading.value = true
  try {
    const result = decodeDailyTraining(await getOperatorDailyTasks(account, plan, day, user, () => { if (current(token)) void load() }), account, plan, day)
    if (!current(token)) return
    snapshot.value = result; error.value = ''
  } catch (err) { if (current(token)) reject(err) }
  finally { if (current(token)) { loading.value = false; if (refreshAgain) { refreshAgain = false; refresh() } } }
}
async function write(task, changes, reserveItems = null) {
  if (locked.value) return
  const token = ticket(), account = props.accountId, plan = props.planId, day = date.value, user = owner.value
  const entry = task?.id
  const before = snapshot.value
  const focused = document.activeElement
  savingAdoption.value = task ? '' : reserveItems ? 'reserve' : 'source'
  saving.value = true; notice.value = ''
  try {
    const version = { expected_version: before.version }
    let raw
    if (entry) {
      raw = await completeOperatorDailyTask(account, plan, day, entry, { ...version, ...changes, ...(task.reserve ? { source: 'reserve' } : {}) }, user)
    } else if (reserveItems) {
      raw = await replaceOperatorReserveTasks(account, plan, day, {
        ...version, items: reserveItems.map(({ group_id, stage_level, count }) => ({ group_id, stage_level, count }))
      }, user)
    } else {
      raw = await adoptOperatorDailyTasks(account, plan, day, { ...version, expected_schedule_revision: before.source.revision }, user)
    }
    if (!current(token)) return
    const result = decodeDailyTraining(raw, account, plan, day)
    let matches = reserveItems ? result.version > 0 && sameTrainingTargets(reserveItems, result.reserve_tasks)
      : result.schedule_adopted && !result.needs_update && (result.stage624?.count || 0) === (before.source.stage624?.count || 0)
    if (task) {
      const updated = entry === STAGE_624_ENTRY_ID ? result.stage624
        : (task.reserve ? result.reserve_tasks : result.tasks).find(item => item.id === entry)
      if (changes.completed) matches = !!updated && updated.completed_count >= updated.count
      else {
        const targetCount = changes.completed_count ?? 0
        matches = updated ? updated.completed_count === targetCount : targetCount === 0 && task.count === 0
      }
    }
    if (result.version < before.version || !matches) throw new Error('保存结果需要确认，请读取最新状态后核对。')
    snapshot.value = result
    refreshAndroidTodoWidget()
    if (!entry) {
      const wasAdded = reserveItems ? before.reserve_tasks.some(item => item.count > 0) : before.schedule_adopted
      const includesStage624 = !reserveItems && !!result.stage624
      const count = reserveItems ? reserveItems.length : result.tasks.length + Number(includesStage624)
      notice.value = wasAdded ? '已更新待办，完成次数已保留' : `已加入 ${count} 项${includesStage624 ? '刷取' : '历练'}待办`
      clearTimeout(noticeTimer)
      noticeTimer = setTimeout(() => { notice.value = '' }, 3500)
    }
  } catch (err) {
    if (current(token)) { reject(err); if (!denied.value) error.value += ' 请读取最新状态，确认后再操作。' }
    return
  } finally { if (current(token)) { saving.value = false; if (refreshAgain) { refreshAgain = false; refresh() } } }
  await nextTick()
  if (!current(token)) return
  if (!entry || !focused?.isConnected) {
    const target = todoHeading.value || props.previewTarget?.querySelector('.daily-details')
    target?.focus({ preventScroll: true })
    if (!entry && todoHeading.value) target?.scrollIntoView?.({ block: 'nearest' })
  } else if (focused.matches('.daily-task-step') && [focused, document.body].includes(document.activeElement)) {
    const target = focused.disabled ? focused.parentElement.querySelector('button:not(:disabled)') : focused
    target?.focus({ preventScroll: true })
  }
}
async function adopt(reserve = false) {
  if (locked.value) return
  if (reserve ? !reserveAction.value || reserveMatches.value || reserveUnconfirmed.value : sourceStatus.value !== 'ready') return
  const items = reserve ? recommendation.value : null
  if (reserve ? reserveAdded.value : snapshot.value.needs_update) {
    const token = ticket(), version = snapshot.value.version, revision = snapshot.value.source.revision
    confirming.value = true
    const accepted = await dialog.confirm({
      title: reserve ? '更新储备补足待办' : '更新今日刷取待办',
      message: reserve ? '将按当前推荐更新储备补足。已完成次数会保留，未完成项按新推荐调整。'
        : '将采用已保存的今日规划。保留已完成次数，新增次数记为待完成，移除不再需要的未完成项。',
      confirmText: '更新待办'
    })
    if (!current(token)) return
    confirming.value = false
    const recommendationChanged = reserve && (reserveUnconfirmed.value || !recommendation.value || !sameTrainingTargets(items, recommendation.value))
    if (!accepted || version !== snapshot.value?.version || revision !== snapshot.value?.source.revision ||
        (reserve ? recommendationChanged : sourceStatus.value !== 'ready')) {
      if (refreshAgain) { refreshAgain = false; refresh() }
      return
    }
  }
  await write(null, null, items)
}
function toggle(task, event) {
  const desired = event.target.checked
  event.target.checked = task.done
  void write(task, { completed: desired })
}
function checkDay() {
  clearTimeout(dayTimer)
  date.value = businessDate()
  dayTimer = setTimeout(checkDay, Math.max(25, Date.parse(nextBusinessDayStartIso(date.value)) - Date.now() + 25))
}
function refresh() {
  if (!alive || document.visibilityState === 'hidden') return
  checkDay()
  if (!props.contextReady || initialLoadPending) return
  if (refreshTimer != null) return
  refreshTimer = setTimeout(() => { refreshTimer = null; void load() }, 180)
}
watch([key, () => props.contextReady, () => props.refreshVersion], ([context, ready], previous) => {
  if (context !== previous?.[0]) {
    generation++; clearTimeout(refreshTimer); clearTimeout(noticeTimer); refreshTimer = null; refreshAgain = false
    snapshot.value = null; loading.value = false; saving.value = false; confirming.value = false; error.value = ''; denied.value = false; notice.value = ''
    const token = ticket()
    initialLoadPending = true
    nextTick(() => { if (current(token)) { initialLoadPending = false; void load() } })
  } else if (ready && !initialLoadPending) refresh()
}, { immediate: true, flush: 'sync' })
function onCalendarVisible(event) {
  if (document.visibilityState !== 'visible') return
  if (tasksChangedWhileHidden) { tasksChangedWhileHidden = false; refresh() }
  if (reserveChangedWhileHidden) { reserveChangedWhileHidden = false; reserveRefresh.value++ }
  if (!previewVisible.value || Date.now() - lastCalendarRead < 1000) return
  revalidatePublicCalendar(event)
  calendarRefresh.value++
}
onMounted(() => {
  document.addEventListener('visibilitychange', onCalendarVisible)
  checkDay()
  unsubscribe = subscribeAccountEvents(message => {
    if (message?.data?.account_id && message.data.account_id !== props.accountId || message?.data?.plan_id && message.data.plan_id !== props.planId) return
    if (message?.data?.preview) return
    if (['operator_training_workspace', 'operator_stamina_schedule', 'operator_training_tasks'].includes(message?.event)) {
      if (document.visibilityState === 'hidden') tasksChangedWhileHidden = true
      else refresh()
    }
    if (['operator_reserve_workspace', 'inventory_changed', 'inventory_import', 'operator_scan_import', 'operator-upgrade', 'operator-upgrade-undone'].includes(message?.event)) {
      if (document.visibilityState === 'hidden') reserveChangedWhileHidden = true
      else reserveRefresh.value++
    }
  })
})
onBeforeUnmount(() => { alive = false; generation++; document.removeEventListener('visibilitychange', onCalendarVisible); clearTimeout(refreshTimer); clearTimeout(dayTimer); clearTimeout(calendarTimer); clearTimeout(reserveTimer); clearTimeout(noticeTimer); unsubscribe?.() })
</script>

<style scoped>
.daily-preview, .daily-todos { position: relative; min-width: 0; color: var(--ink); }
.daily-preview { border-top: 1px solid var(--line); }
.daily-todos { border: 1px solid var(--line); background: var(--surface); }
.daily-heading, .daily-item-name, .daily-details, .daily-cloud, .daily-footnote { display: flex; align-items: center; gap: 8px; }
.daily-heading { justify-content: space-between; flex-wrap: wrap; line-height: 1.4; }
h2, h3, p { margin: 0; overflow-wrap: anywhere; }
h2, h3 { color: var(--theme-strong-text, var(--tea)); font-family: var(--font-s); }
h2 { display: flex; align-items: center; gap: 8px; font-weight: 800; }
.daily-heading time, .daily-hint, .daily-cloud, .daily-footnote, small { color: var(--ink-60); }
ul { list-style: none; padding: 0; }
.daily-source-row, .daily-task-list li { border: 1px solid var(--line); border-radius: 10px; background: var(--surface); }
.daily-source-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; border-left: 4px solid var(--theme-info-line, #668fa7); }
.daily-item-name { flex-wrap: wrap; min-width: 0; }
.daily-stage { padding: 3px 7px; border: 1px solid var(--theme-info-line, #c2d2d6); border-radius: 6px; background: var(--theme-info-bg, #edf2f3); color: var(--theme-info-text, #466c80); white-space: nowrap; }
.daily-count { color: var(--theme-info-text, #466c80); font-weight: 700; white-space: nowrap; }
.daily-cost, .daily-total strong, .daily-summary strong { color: var(--theme-danger-text, var(--rouge)); font-variant-numeric: tabular-nums; }
.daily-total { border-top: 1px dashed var(--line); text-align: center; }
.daily-adopt { width: 100%; display: flex; justify-content: center; align-items: center; gap: 8px; background: var(--tea); color: var(--on-surface); font-weight: 700; }
.daily-adopt.is-secondary { background: var(--cream); color: var(--theme-strong-text, var(--tea)); }
.daily-adopt.is-added { background: var(--theme-success-bg, #e5eee5); color: var(--theme-success-text, #365b43); border-color: var(--theme-success-line, #b4cbb5); }
.daily-requirement { position: relative; margin-top: 10px; }
.daily-reserve { position: relative; margin-top: 12px; padding-top: 10px; border-top: 1px solid var(--line); }
.daily-reserve h4 { margin: 0 0 4px; color: var(--theme-strong-text, var(--tea)); font: 700 14px/1.5 var(--font-b); }
.daily-reserve a { display: inline-block; color: var(--theme-strong-text, var(--tea)); padding-block: 4px; }
.daily-task-source { padding: 2px 6px; border-radius: 5px; background: var(--cream); color: var(--theme-strong-text, var(--tea)); white-space: nowrap; font-size: 12px; }
.daily-details { justify-content: center; color: var(--theme-strong-text, var(--tea)); text-decoration: none; }
.daily-unsaved { margin-top: 10px; padding: 8px 10px 0; border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.daily-unsaved .daily-details { font-weight: 700; }
.daily-cloud { justify-content: center; border-top: 1px dashed var(--line); flex-wrap: wrap; }
.daily-task-row { display: flex; align-items: flex-start; gap: 12px; cursor: pointer; }
.daily-task-row input { flex: none; width: 22px; height: 22px; margin: 2px 0 0; cursor: pointer; }
.daily-task-row input:disabled { cursor: default; }
.daily-task-copy { flex: 1; min-width: 0; }
.daily-task-copy small { display: block; margin-top: 5px; line-height: 1.6; }
.daily-done { color: var(--theme-success-text, #365b43); white-space: nowrap; }
.is-completed .daily-item-name > b { color: var(--ink-60); text-decoration: line-through; }
.daily-notice { border: 1px solid var(--theme-success-line, #b4cbb5); border-radius: 8px; background: var(--theme-success-bg, #eef4e9); color: var(--theme-success-text, #365b43); padding: 8px 10px; }
.daily-error { color: var(--theme-danger-text, var(--rouge)); }
.daily-warning { color: var(--theme-text, #815b2e); }
button { border: 1px solid var(--line); border-radius: 9px; cursor: pointer; }
button:not(.daily-adopt) { background: var(--cream); color: var(--theme-strong-text, var(--tea)); padding: 6px 10px; }
.daily-task-stepper { display: flex; align-items: center; gap: 8px; color: var(--theme-strong-text, var(--tea)); font-size: 12px; font-variant-numeric: tabular-nums; }
button.daily-task-step { flex: none; padding: 0; font-size: 16px; line-height: 1; }
button:disabled { cursor: default; opacity: .65; }
.daily-adopt.is-added:disabled { opacity: 1; }
a:focus-visible, button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
.daily-progress { font-family: var(--font-d); color: var(--theme-strong-text, var(--tea)); }
@media (hover: hover) { .daily-details:hover { text-decoration: underline; text-underline-offset: 3px; } }
</style>
<style scoped src="./todayTrainingDailyMobile.css"></style>
<style scoped src="./todayTrainingDailyDesktop.css"></style>

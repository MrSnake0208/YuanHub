<template>
  <section v-if="visible && (!hideEmpty || error || activePlan || plans.length || otherNotes.length)" class="today-training" aria-labelledby="today-training-title" :aria-busy="loading">
    <header class="training-heading">
      <div class="training-heading-copy">
        <h2 id="today-training-title"><UsersRound :size="19" aria-hidden="true" /> 我的养成计划</h2>
        <p v-if="snapshot && plans.length" class="training-hint">{{ plans.length }} 个清单 · {{ planMemberCount }} 条培养目标</p>
        <p v-else-if="loading && !snapshot && !error" class="training-hint skeleton-fill" aria-hidden="true">&nbsp;</p>
      </div>
      <router-link v-if="!showTrainingSetup" class="training-manage" :to="{ path: '/operator', query: { tab: 'tracking' } }">管理养成<ArrowRight :size="14" aria-hidden="true" /></router-link>
    </header>
    <p v-if="!identity || !accountId">登录并选择游戏账号后，可查看养成计划。</p>
    <template v-else>
      <TodayCardLoading :loading="loading" :has-snapshot="!!snapshot" :rows="0" label="正在读取养成计划…" />
      <TodayTrainingDailySkeleton v-if="loading && !snapshot && !error" heading />
      <div v-if="error" class="training-error" :class="{ 'today-card-feedback': snapshot }" role="alert">
        <p>{{ error }}</p>
        <p v-if="snapshot" class="training-hint">下方保留上次读取内容。</p>
        <button v-if="!denied" type="button" :disabled="loading" @click="load">重试读取</button>
      </div>
      <template v-if="snapshot">
        <div v-if="activePlan" ref="dailyPreview"></div>
        <div v-if="showTrainingSetup" class="training-empty">
          <p>还没有培养成员。</p>
          <router-link class="training-cta" :to="{ path: '/operator', query: { tab: activePlan ? 'tracking' : 'current' } }">去设置养成计划<ArrowRight :size="14" aria-hidden="true" /></router-link>
        </div>
        <article v-for="plan in plans.slice(0, 1)" :key="plan.id" class="training-plan" :class="{ 'is-current': plan.id === snapshot.workspace.activePlanId }">
          <header class="training-plan-heading">
            <h3>{{ plan.name }}</h3>
            <span class="training-count">{{ plan.members.length }}人</span>
            <span v-if="plan.id === snapshot.workspace.activePlanId" class="training-current">当前清单</span>
          </header>
          <ul class="training-list">
            <li v-for="member in plan.members.slice(0, 5)" :key="member.id">
              <router-link class="training-member" :to="operatorTo(member.id)">
                <OperatorAvatar :operator-id="member.id" :avatar="member.avatar" :name="member.name" :rarity="member.rarity" aria-hidden="true" />
                <span class="training-member-name">{{ member.name }}</span>
              </router-link>
            </li>
          </ul>
          <p v-if="plan.members.length > 5" class="training-hint">另有 {{ plan.members.length - 5 }} 名密探</p>
        </article>
        <div v-if="plans.length > 1 || otherNotes.length" class="training-extra">
          <p v-if="plans.length > 1" class="training-hint">另有 {{ plans.length - 1 }} 个清单。</p>
          <p v-if="otherNotes.length" class="training-hint">{{ otherNotes.length }} 名清单外密探有备注。</p>
        </div>
        <p v-if="notePreview" class="training-note">{{ notePreview }}</p>
      </template>
    </template>
  </section>
  <TodayTrainingDaily v-if="activePlan" ref="dailyTraining" :account-id="accountId" :game="game" :plan-id="activePlan.id" :plan-name="activePlan.name" :training-levels="snapshot.trainingLevels" :monthly-card="snapshot.workspace.staminaSources?.monthlyCard" :context-ready="!loading && !error" :refresh-version="refreshVersion" :context-error="error" :preview-target="dailyPreview" :todos-target="todosTarget" :show-todos="showTodos" @retry-context="load" />
</template>

<script setup>
import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowRight, UsersRound } from '@lucide/vue'
import OperatorAvatar from '../operator/OperatorAvatar.vue'
import TodayTrainingDaily from './TodayTrainingDaily.vue'
import TodayTrainingDailySkeleton from '../skeleton/TodayTrainingDailySkeleton.vue'
import TodayCardLoading from './TodayCardLoading.vue'
import { auth } from '../../store/auth.js'
import { subscribeAccountEvents } from '../../store/accountEvents.js'
import { getTrainingWorkspace } from '../../api/operatorPlanner.js'
import { getOperatorCatalog, getOperatorAnnotations } from '../../api/operator.js'
import { isFavoritesChange, readOperatorFavorites } from '../../composables/useOperatorFavorites.js'
import { workspaceFromRemote } from '../../data/operatorPlannerRemote.js'
import { trainingPlanMemberIds } from '../../data/operatorTrainingPlans.js'
import { operatorAgents } from '../../store/operatorCatalog.js'

const props = defineProps({ accountId: { type: String, default: '' }, game: { type: String, default: '' }, hideEmpty: Boolean, visible: { type: Boolean, default: true }, todosTarget: { type: String, default: '' }, showTodos: { type: Boolean, default: true } })
const identity = computed(() => auth.isLoggedIn && !auth.endingSession ? auth.userInfo?.id || '' : '')
const key = computed(() => JSON.stringify([identity.value, props.accountId, props.game]))
// 展示条目以密探图鉴为准；图鉴未加载时先使用本地目录兜底。
const catalogBase = () => new Map(operatorAgents.value.map(entry => [entry.id, entry]))
const snapshot = ref(null), loading = ref(true), error = ref(''), denied = ref(false)
const dailyPreview = ref(null), dailyTraining = ref(null)
const refreshVersion = ref(0)
const activePlan = computed(() => snapshot.value?.workspace.plans.find(plan => plan.id === snapshot.value.workspace.activePlanId))
const firstReadPending = computed(() => !error.value && (!snapshot.value || props.showTodos && !!activePlan.value &&
  dailyTraining.value?.firstReadPending !== false))
defineExpose({ context: key, firstReadPending })
let generation = 0, refreshTimer = null, unsubscribe = null, refreshAgain = false, lastLoadAt = 0
const operatorTo = id => ({ path: '/operator', query: { tab: 'current', focus: id } })
function member(id) {
  const entry = displayCatalog.value.get(id) || { id, name: id }
  return { id, name: entry.name, avatar: typeof entry.avatar === 'string' ? entry.avatar : '', rarity: Number(entry.rarity) || 3,
    note: snapshot.value.notes[id] || '' }
}
const plans = computed(() => (snapshot.value?.workspace.plans || []).map(plan => ({ ...plan,
  members: [...trainingPlanMemberIds(plan, snapshot.value.favorites)].map(member)
})).filter(plan => plan.members.length)
  .sort((a, b) => Number(b.id === snapshot.value.workspace.activePlanId) - Number(a.id === snapshot.value.workspace.activePlanId)))
const planMemberCount = computed(() => plans.value.reduce((total, plan) => total + plan.members.length, 0))
const otherNotes = computed(() => {
  const planned = new Set(plans.value.flatMap(plan => plan.members.map(item => item.id)))
  return Object.keys(snapshot.value?.notes || {}).filter(id => !planned.has(id) && snapshot.value.notes[id].trim()).map(id => member(id))
})
const showTrainingSetup = computed(() => !error.value && identity.value && props.accountId && snapshot.value && !plans.value.length && !otherNotes.value.length)
const notePreview = computed(() => {
  const note = Object.values(snapshot.value?.notes || {}).find(value => value.trim())?.trim() || ''
  return note.length > 80 ? note.slice(0, 80) + '…' : note
})
function itemsFrom(data, account) {
  if (data?.account_id !== account || !Array.isArray(data.items)
    || data.items.some(item => !item || typeof item.operator_id !== 'string' || !item.operator_id
      || item.account_id != null && item.account_id !== account)) throw new Error('养成数据的账号或格式不匹配，请重试。')
  return data.items
}
const displayCatalog = ref(catalogBase())
const beginCatalog = useCatalogUpdates('operator', operatorCatalog => {
  const resolvedCatalog = catalogBase()
  for (const entry of Array.isArray(operatorCatalog?.operators) ? operatorCatalog.operators : []) {
    if (typeof entry?.id === 'string' && typeof entry.name === 'string' && entry.name.trim()) {
      resolvedCatalog.set(entry.id, { ...resolvedCatalog.get(entry.id), ...entry, name: entry.name.trim() })
    }
  }
  displayCatalog.value = resolvedCatalog
})
async function load() {
  if (!identity.value || !props.accountId || denied.value) return
  lastLoadAt = Date.now()
  const token = ++generation, account = props.accountId
  const acceptCatalog = beginCatalog(() => token === generation)
  loading.value = true
  try {
    const onRevalidated = () => { if (token === generation) refresh() }
    const workspaceRead = getTrainingWorkspace(account, { onRevalidated })
    const cardReads = props.visible ? [
      getOperatorAnnotations(account, onRevalidated), readOperatorFavorites(account, onRevalidated), getOperatorCatalog().catch(() => null)
    ] : []
    const [workspace, annotations, favorites, operatorCatalog] = await Promise.all([workspaceRead, ...cardReads])
    if (token !== generation) return
    const notes = cardReads.length ? itemsFrom(annotations, account) : []
    if (!Array.isArray(workspace?.plans) || notes.some(item => item.note != null && typeof item.note !== 'string'))
      throw new Error('养成数据读取结果不完整，请重试。')
    if (cardReads.length) acceptCatalog(operatorCatalog)
    snapshot.value = { workspace: workspaceFromRemote(workspace, account), trainingLevels: workspace.training_levels ?? null, favorites: favorites ?? new Set(),
      notes: Object.fromEntries(notes.map(item => [item.operator_id, item.note || ''])) }
    error.value = ''
    refreshVersion.value++
  } catch (err) {
    if (token !== generation) return
    if ([401, 403].includes(err?.status) || err?.status === 404 && err?.code === 'account_not_found') {
      snapshot.value = null; denied.value = true
      error.value = '身份、权限或账号已失效，请重新登录或选择账号。'
    } else error.value = err?.message || '养成计划暂时无法读取，请重试。'
  } finally {
    if (token === generation) {
      loading.value = false
      if (refreshAgain) { refreshAgain = false; refresh() }
    }
  }
}
watch([key, () => auth.sessionGeneration], () => {
  const token = ++generation
  clearTimeout(refreshTimer); refreshTimer = null; refreshAgain = false; lastLoadAt = 0
  snapshot.value = null; loading.value = Boolean(identity.value && props.accountId); error.value = ''; denied.value = false
  nextTick(() => { if (token === generation) void load() })
}, { immediate: true, flush: 'sync' })
watch(() => props.visible, () => { void load() })
function refresh() {
  if (document.visibilityState === 'hidden') { refreshAgain = true; return }
  if (refreshTimer != null) return
  if (loading.value) { refreshAgain = true; return }
  refreshTimer = setTimeout(() => {
    refreshTimer = null
    if (document.visibilityState === 'hidden') refreshAgain = true
    else void load()
  }, 180)
}
function onVisible() {
  if (document.visibilityState === 'hidden' || (!refreshAgain && Date.now() - lastLoadAt < 60_000)) return
  refreshAgain = false
  refresh()
}
function onAccountEvent(message) {
  const account = message?.data?.account_id || message?.data?.accountId
  if (account && account !== props.accountId) return
  if (message?.event === 'account_stream_open' && !message.data?.reconnected) return
  if (message?.data?.preview) return
  if (props.visible && isFavoritesChange(message, props.accountId)) {
    // 旧名单可能已读完，仍在等同批的养成计划或图鉴。
    generation++
    loading.value = false
    refreshAgain = false
    refresh()
  } else if (['operator_training_workspace', 'account_stream_open'].includes(message?.event)
    || props.visible && message?.event === 'operator_annotation') refresh()
}
onMounted(() => {
  document.addEventListener('visibilitychange', onVisible); window.addEventListener('pageshow', onVisible)
  unsubscribe = subscribeAccountEvents(onAccountEvent)
})
onBeforeUnmount(() => {
  generation++; clearTimeout(refreshTimer); unsubscribe?.()
  document.removeEventListener('visibilitychange', onVisible); window.removeEventListener('pageshow', onVisible)
})
</script>

<style scoped>
.today-training { position: relative; border: 1px solid var(--line); background: var(--surface); color: var(--ink); }
h2 { color: var(--theme-strong-text, var(--tea)); font: 800 20px/1.5 var(--font-s); }
h3 { color: var(--theme-strong-text, var(--tea)); font: 700 15px/1.5 var(--font-b); }
p { line-height: 1.7; }
.training-hint { color: var(--ink-60); font-weight: 400; }
.training-plan { border-top: 1px solid var(--line); }
.training-current { border: 1px solid var(--theme-success-line, #a8c6b3); background: var(--theme-success-bg, #e5eee5); color: var(--theme-success-text, #365b43); font-weight: 600; }
.training-count, .training-chevron { color: var(--ink-60); font-weight: 400; }
.training-list { list-style: none; }
a, button { color: var(--theme-strong-text, var(--tea)); font-weight: 700; }
.training-manage, .training-member, .training-cta { text-decoration: none; }
.training-cta { border: 1px solid var(--line); border-radius: 8px; background: var(--cream); }
.training-manage { font-weight: 500; }
.training-member:focus-visible { background: var(--cream); }
.training-note { border-left: 2px solid var(--line); background: var(--cream); color: var(--ink-60); }
@media (hover: hover) {
  .training-manage:hover { text-decoration: underline; text-underline-offset: 3px; }
  .training-member:hover { background: var(--cream); }
}
.training-error { color: var(--theme-danger-text, var(--rouge)); }
button { border: 1px solid var(--line); background: var(--cream); cursor: pointer; }
button:disabled { opacity: .6; cursor: wait; }
a:focus-visible, button:focus-visible { outline: 2px solid var(--theme-focus, var(--tea)); outline-offset: 3px; }
</style>
<style scoped src="./todayTrainingDesktop.css"></style>
<style scoped src="./todayTrainingMobile.css"></style>

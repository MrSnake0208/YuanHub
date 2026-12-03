import { useCalendarRefresh } from './useCalendarRefresh.js'
import { computed, nextTick, onBeforeUnmount, provide, ref, watch } from 'vue'
import { useAccountListUpdates } from '../store/accountList.js'
import { auth } from '../store/auth.js'
import { activeAccount } from '../store/activeAccount.js'
import { listAccounts } from '../api/accounts.js'
import { listCalendarSubscriptions, getCalendarSubscription, setCalendarSubscription, saveCalendarProgress, setCalendarCompletion, setCalendarRewardProgress } from '../api/activityCalendarSubscriptions.js'
import { refreshAndroidActivityTodoWidget } from '../platform/androidWidgetBridge.js'
import { CALENDAR_SUBSCRIPTIONS, subscriptionCompleted } from '../data/activityCalendarSubscriptions.js'
import { useUnsavedChanges } from '../utils/useUnsavedChanges.js'

// Page-owned state shared by the three calendar views, never a cross-user singleton.
export function useCalendarSubscriptions(enabled, range, category, privateDirty = ref(false)) {
  let alive = true, accountGeneration = 0, generation = 0, deferredLoad = false, acceptedSwitch = false
  const permitted = computed(() => enabled && auth.isLoggedIn && !!auth.userInfo?.id)
  const identity = computed(() => permitted.value ? String(auth.userInfo.id) : '')
  const accounts = ref([]), accountError = ref(''), accountLoading = ref(false)
  useAccountListUpdates(next => {
    if (!identity.value) return
    accountGeneration++; accountLoading.value = false; accountError.value = ''
    accounts.value = next
    activeAccount.syncAccounts(next)
  })
  const selectedAccount = ref(activeAccount.id)
  const account = computed(() => accounts.value.find(value => value.id === selectedAccount.value) || null)
  const key = computed(() => JSON.stringify([identity.value, account.value?.id, account.value?.game, range.value, category.value]))
  const records = ref([]), unavailable = ref([]), count = ref(0), loading = ref(false), error = ref('')
  const now = ref(Date.now()), drafts = ref({})
  const busyControls = ref(new Set())
  const refreshBlocked = computed(() => dirty.value || busyControls.value.size > 0)
  let remoteRevision = 0
  const epoch = ref(0), contextNotice = ref('')
  const dirty = computed(() => privateDirty.value || Object.values(drafts.value).some(Boolean))
  const confirmDiscard = useUnsavedChanges(dirty, '日历内容', { title: '还有未保存的日历修改' })
  const byId = computed(() => Object.fromEntries(records.value.map(record => [record.event_id, record])))
  async function loadAccounts() {
    const token = ++accountGeneration, user = identity.value
    accountError.value = ''; accountLoading.value = !!user
    if (!user) return
    try {
      const result = await listAccounts(user)
      if (!alive || token !== accountGeneration || user !== identity.value) return
      accounts.value = Array.isArray(result) ? result : []
      activeAccount.syncAccounts(accounts.value)
    } catch (err) {
      if (alive && token === accountGeneration) accountError.value = err?.message || '账号读取失败，请重试。'
    } finally { if (alive && token === accountGeneration) accountLoading.value = false }
  }
  watch(identity, () => { accounts.value = []; void loadAccounts() }, { immediate: true, flush: 'sync' })
  watch(() => JSON.stringify([identity.value, account.value?.id, account.value?.game]), () => {
    if (dirty.value && !acceptedSwitch) contextNotice.value = '身份、权限或游戏账号已变化，未保存的日历内容已清除。'
  }, { flush: 'sync' })
  watch(key, () => {
    epoch.value++; deferredLoad = false; records.value = []; unavailable.value = []; drafts.value = {}; count.value = 0
  }, { flush: 'sync' })
  const ticket = () => [key.value, epoch.value]
  const current = context => alive && context[0] === key.value && context[1] === epoch.value && !!identity.value && !!account.value
  async function switchAccount(id) {
    const context = ticket()
    if (id === selectedAccount.value) return true
    if (!await confirmDiscard() || !alive || context[0] !== key.value || context[1] !== epoch.value || !identity.value || !accounts.value.some(value => value.id === id)) return false
    contextNotice.value = ''
    acceptedSwitch = true
    selectedAccount.value = id
    acceptedSwitch = false
    activeAccount.set(id)
    return true
  }
  watch(() => activeAccount.id, id => {
    if (id === selectedAccount.value) return
    if (!dirty.value || !identity.value || !account.value || !accounts.value.some(value => value.id === id)) {
      selectedAccount.value = id
      return
    }
    // Keep the accepted page context stable while a global entry asks to switch.
    activeAccount.set(selectedAccount.value)
    void switchAccount(id)
  }, { flush: 'sync' })
  async function load() {
    if (refreshBlocked.value) { deferredLoad = true; return }
    deferredLoad = false
    const token = ++generation, context = ticket(), user = identity.value, owner = account.value?.id
    error.value = ''; loading.value = !!owner
    if (!user || !owner) { records.value = []; unavailable.value = []; count.value = 0; return }
    try {
      const result = await listCalendarSubscriptions({ account_id: owner, ...range.value, category: category.value }, user)
      if (!current(context) || token !== generation) return
      if (refreshBlocked.value) { deferredLoad = true; return }
      records.value = result.items || []; unavailable.value = result.unavailable_items || []; count.value = result.subscribed_count || 0
    } catch (err) {
      if (current(context) && token === generation) {
        if (refreshBlocked.value) deferredLoad = true
        else error.value = err?.message || '订阅读取失败，请重试。'
      }
    } finally { if (alive && token === generation) loading.value = false }
  }
  watch(() => JSON.stringify([key.value, range.value, category.value]), load, { immediate: true, flush: 'sync' })
  watch(refreshBlocked, value => { if (!value && deferredLoad && alive) void load() })
  const updateSource = {}
  const flushChanged = useCalendarRefresh('calendar_subscriptions_changed', 'calendar-subscriptions-updated',
    () => identity.value, () => account.value?.id, () => epoch.value,
    () => { generation++; remoteRevision++; loading.value = false }, load, updateSource)
  function apply(record) {
    generation++; loading.value = false; error.value = ''
    const wasSubscribed = records.value.some(value => value.event_id === record.event_id) || unavailable.value.some(value => value.event_id === record.event_id)
    if (record.subscribed !== wasSubscribed) count.value = Math.max(0, count.value + (record.subscribed ? 1 : -1))
    records.value = records.value.filter(value => value.event_id !== record.event_id)
    unavailable.value = unavailable.value.filter(value => value.event_id !== record.event_id)
    if (record.subscribed) (record.item ? records.value : unavailable.value).push(record)
  }
  async function refreshOne(id) {
    const context = ticket(), user = identity.value, owner = account.value?.id
    if (!current(context)) throw new Error('请先选择游戏账号。')
    const revision = remoteRevision
    try {
      const result = await getCalendarSubscription(id, owner, user)
      if (!current(context)) return null
      if (revision !== remoteRevision) throw new Error('订阅状态已变化，请重新读取。')
      return result
    } catch (err) {
      if (revision === remoteRevision && err?.status === 404 && err?.code === 'subscription_not_found' && current(context)) return null
      throw err
    }
  }
  async function subscribe(id, subscribed) {
    const context = ticket(), user = identity.value, owner = account.value?.id
    if (!current(context)) throw new Error('请先选择游戏账号。')
    const previous = await refreshOne(id)
    if (!current(context)) return null
    const result = await setCalendarSubscription(id, { account_id: owner, expected_version: previous?.version ?? null, subscribed }, user, updateSource)
    if (!current(context)) return null
    apply(result)
    refreshAndroidActivityTodoWidget()
    return result
  }
  async function progress(id, version, draft) {
    const context = ticket(), user = identity.value, owner = account.value?.id
    if (!current(context)) throw new Error('请先选择游戏账号。')
    const result = await saveCalendarProgress(id, { account_id: owner, expected_version: version, completed: false, progress_mode: 'checklist', checklist: draft.checklist }, user, updateSource)
    if (!current(context)) return null
    if (result?.event_id !== id || !Number.isInteger(result.version) || result.version <= version || result.completed !== subscriptionCompleted(result)) throw new Error('保存结果需要确认，请读取最新状态。')
    apply(result)
    refreshAndroidActivityTodoWidget()
    return result
  }
  async function collectReward(id, itemId, collected) {
    const context = ticket(), user = identity.value, owner = account.value?.id
    if (!current(context)) throw new Error('请先选择游戏账号。')
    const previous = byId.value[id] || await refreshOne(id)
    if (!current(context)) return null
    const result = await setCalendarRewardProgress(id, {
      account_id: owner, expected_version: previous?.version ?? null, item_id: itemId, collected,
    }, user, updateSource)
    if (!current(context)) return null
    if (result?.event_id !== id || !Number.isInteger(result.version) || result.version < (previous?.version ?? 0) ||
      !result.subscribed || result.reward_collected_ids?.includes(itemId) !== collected) {
      throw new Error('奖励记录需要确认，请读取最新状态。')
    }
    apply(result)
    if (!previous?.subscribed) refreshAndroidActivityTodoWidget()
    return result
  }
  async function complete(id, version, completed) {
    const context = ticket(), user = identity.value, owner = account.value?.id
    if (!current(context)) throw new Error('请先选择游戏账号。')
    if (dirty.value) throw new Error('请先保存或收起未保存的日历修改，再标记本期状态。')
    const result = await setCalendarCompletion(id, { account_id: owner, expected_version: version, completed }, user, updateSource)
    if (!current(context)) return null
    if (result?.event_id !== id || !Number.isInteger(result.version) || result.version < version || !result.subscribed || result.completed !== completed || subscriptionCompleted(result) !== completed) throw new Error('保存结果需要确认，请读取最新状态。')
    apply(result)
    refreshAndroidActivityTodoWidget()
    contextNotice.value = completed ? '本期已完成，可在已完成中撤销。' : '已恢复为本期待办。'
    await nextTick()
    if (current(context) && document.activeElement === document.body) {
      const personalTarget = document.querySelector('[aria-label="个人活动状态"]') || document.querySelector('.calendar-mine-mobile .calendar-filter-trigger')
      if (personalTarget) personalTarget.focus()
      else (document.querySelector('.calendar-detail-mask:not([aria-hidden="true"]) #calendar-detail-title') || document.querySelector('.calendar-content .calendar-filter-trigger'))?.focus({ preventScroll: true })
    }
    return result
  }
  function discardDrafts() { epoch.value++; drafts.value = {} }
  const state = { flushChanged, permitted, identity, account, accounts, accountError, accountLoading, loadAccounts, key, epoch, contextNotice, records, unavailable, count, byId, loading, error, now, dirty, confirmDiscard, switchAccount, discardDrafts, load, refreshOne, subscribe, progress, complete, collectReward, accept: apply, remoteRevision: () => remoteRevision, setBusy: (control, value) => { if (value) busyControls.value.add(control); else busyControls.value.delete(control) }, setDirty: (id, value) => { drafts.value = { ...drafts.value, [id]: value } } }
  provide(CALENDAR_SUBSCRIPTIONS, state)
  onBeforeUnmount(() => { alive = false; generation++; accountGeneration++ })
  return state
}

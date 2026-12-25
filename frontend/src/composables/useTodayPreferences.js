import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { auth } from '../store/auth.js'
import { getTodayPreferences, saveTodayPreferences } from '../api/todayPreferences.js'
import { useViewportTier } from './useViewportTier.js'
import { FEATURE_KEYS, isFeatureEnabled } from '../config/features.js'

export const TODAY_LAYOUT_LABELS = Object.freeze({ desktop: '电脑和平板', mobile: '手机端' })

export const TODAY_MODULES = Object.freeze([
  { id: 'daily_rewards', label: '今日奖励', description: '勾选并记录已领取的每日固定奖励' },
  { id: 'highlights', label: '今日重点', description: '临期活动、活动待办与私人提醒' },
  { id: 'key_resources', label: '重要资源', description: '查看白金币、符传、天机符传与茱萸的库存和折算' },
  { id: 'checklist', label: '今日待办', description: '活动待办清单与已加入的养成刷取安排' },
  { id: 'activities', label: '游戏活动', description: '公开活动与招募日程' },
  ...(isFeatureEnabled(FEATURE_KEYS.REDEEM_CODES) ? [{ id: 'redeem_codes', label: '兑换码', description: '查看可用兑换码并记录兑换状态' }] : []),
  { id: 'training', label: '我的养成计划', description: '今日刷取与密探培养清单摘要' },
  { id: 'recent_harvest', label: '近 7 天收获', description: '查看白金币价值、心纸总数和前三名', defaultOff: true },
  { id: 'private_items', label: '私人安排', description: '自己创建的日期事项' }
])
const MODES = ['desktop', 'mobile']
const gettingStartedSession = new Map()
const optionalModules = new Set(TODAY_MODULES.filter(item => item.defaultOff).map(item => item.id))
export const TODAY_FIXED_MODULES = ['daily_rewards', 'highlights']
const sortableModules = new Set(TODAY_MODULES.map(item => item.id).filter(id => !TODAY_FIXED_MODULES.includes(id)))
const desktopColumns = [
  ['checklist', 'training'],
  ['key_resources', 'activities', 'redeem_codes', 'recent_harvest', 'private_items'].filter(id => sortableModules.has(id))
]
const defaultColumns = {
  desktop: desktopColumns,
  mobile: [['key_resources', ...desktopColumns.flat().filter(id => id !== 'key_resources')]]
}
// 显示草稿只记录偏离默认的模块：默认开的是隐藏项，默认关的是开启项。
const freshState = mode => ({
  snapshot: null, draft: [], baseline: [], draftColumns: defaultColumns[mode], baselineColumns: [],
  baseVersion: 0, loading: false, saving: false, error: '', saveError: '', conflict: false, notice: '', checkedAt: 0
})
const same = (left, right) => JSON.stringify([...left].sort()) === JSON.stringify([...right].sort())
const sameColumns = (left, right) => JSON.stringify(left) === JSON.stringify(right)

function normalizeColumns(mode, columns) {
  const defaults = defaultColumns[mode]
  if (columns.length !== defaults.length) return defaults
  const seen = new Set()
  const layout = columns.map(column => column.filter(id => {
    if (!sortableModules.has(id) || seen.has(id)) return false
    seen.add(id)
    return true
  }))
  defaults.forEach((column, index) => layout[index].push(...column.filter(id => !seen.has(id))))
  return layout
}

function decode(value, mode) {
  const shown = value?.shown_modules === undefined ? [] : value.shown_modules
  const columns = value?.module_columns === undefined ? [] : value.module_columns
  if (value?.layout_mode !== mode || value.schema_version !== 1 || !Number.isSafeInteger(value.version) || value.version < 0 ||
      !Array.isArray(value.hidden_modules) || value.hidden_modules.some(id => typeof id !== 'string') || new Set(value.hidden_modules).size !== value.hidden_modules.length ||
      !Array.isArray(shown) || shown.some(id => !optionalModules.has(id)) || new Set(shown).size !== shown.length ||
      !Array.isArray(columns) || columns.some(column => !Array.isArray(column) || column.some(id => typeof id !== 'string'))) {
    throw new Error('首页设置响应格式不正确，请重试')
  }
  return { ...value, hidden_modules: [...value.hidden_modules], shown_modules: [...shown], module_columns: columns.map(column => [...column]) }
}

// 今日页面的唯一偏好控制器；游戏子账号不参与身份和请求键。
export function useTodayPreferences() {
  const owner = computed(() => auth.isLoggedIn ? String(auth.userInfo?.id || '') : '')
  const gettingStartedKey = computed(() => {
    const scope = auth.isLoggedIn ? owner.value : 'guest'
    return scope ? 'yuanhub:today-getting-started-dismissed:v1:' + scope : ''
  })
  const gettingStartedShown = ref(true)
  watch(gettingStartedKey, key => {
    gettingStartedShown.value = true
    if (!key) return
    if (gettingStartedSession.has(key)) {
      gettingStartedShown.value = gettingStartedSession.get(key)
      return
    }
    try { gettingStartedShown.value = localStorage.getItem(key) !== '1' } catch { /* 本机存储不可用。 */ }
  }, { immediate: true, flush: 'sync' })
  function setGettingStartedShown(shown) {
    const key = gettingStartedKey.value
    if (!key) return
    gettingStartedShown.value = shown
    try {
      if (shown) localStorage.removeItem(key)
      else localStorage.setItem(key, '1')
      gettingStartedSession.delete(key)
    } catch {
      gettingStartedSession.set(key, shown)
    }
  }

  const states = reactive({ desktop: freshState('desktop'), mobile: freshState('mobile') })
  const { isPhone } = useViewportTier()
  const layoutMode = computed(() => isPhone.value ? 'mobile' : 'desktop')
  const active = computed(() => states[layoutMode.value])
  const columns = computed(() => normalizeColumns(layoutMode.value, active.value.snapshot?.module_columns ?? []))
  const flights = new Map()
  let epoch = 0, alive = true
  const orderDirty = mode => !sameColumns(states[mode].draftColumns, normalizeColumns(mode, states[mode].baselineColumns))
  const dirty = mode => !same(states[mode].draft, states[mode].baseline) || orderDirty(mode)
  const anyDirty = computed(() => MODES.some(dirty))
  const anySaving = computed(() => MODES.some(mode => states[mode].saving))
  const current = (user, ticket) => alive && owner.value === user && epoch === ticket
  const shown = id => {
    const snapshot = active.value.snapshot
    return !!snapshot && (optionalModules.has(id) ? snapshot.shown_modules.includes(id) : !snapshot.hidden_modules.includes(id))
  }
  const draftShown = (mode, id) => optionalModules.has(id) === states[mode].draft.includes(id)

  function adoptDraft(state, snapshot) {
    state.draft = [...snapshot.hidden_modules, ...snapshot.shown_modules]
    state.baseline = [...state.draft]
    state.baselineColumns = snapshot.module_columns
    state.draftColumns = normalizeColumns(snapshot.layout_mode, snapshot.module_columns)
    state.baseVersion = snapshot.version
    state.conflict = false; state.saveError = ''
  }
  function load(mode, { replaceDraft = false, ifStale = false, revalidated = false } = {}) {
    if (!owner.value || states[mode].saving || (ifStale && Date.now() - states[mode].checkedAt < 30000)) return Promise.resolve(false)
    if (flights.has(mode)) {
      const pending = flights.get(mode), user = owner.value, ticket = epoch
      if (!replaceDraft) return pending
      return pending.then(ok => {
        if (!ok || !current(user, ticket)) return false
        adoptDraft(states[mode], states[mode].snapshot)
        return true
      })
    }
    const user = owner.value, ticket = epoch, state = states[mode]
    const fresh = !revalidated && Boolean(state.snapshot || replaceDraft || state.error)
    state.loading = true; state.error = ''; state.checkedAt = Date.now()
    const promise = (async () => {
      try {
        const snapshot = decode(await getTodayPreferences(mode, user, fresh, () => {
          if (current(user, ticket)) void load(mode, { revalidated: true })
        }), mode)
        if (!current(user, ticket)) return false
        const keepDraft = dirty(mode) || state.conflict
        state.snapshot = snapshot
        if (replaceDraft || !keepDraft) {
          adoptDraft(state, snapshot)
        }
        state.checkedAt = Date.now()
        return true
      } catch (error) {
        if (current(user, ticket)) state.error = error?.message || '读取首页设置失败，请重试'
        return false
      } finally {
        if (current(user, ticket)) { state.loading = false; flights.delete(mode) }
      }
    })()
    flights.set(mode, promise)
    return promise
  }
  async function save(mode) {
    const state = states[mode], user = owner.value, ticket = epoch
    if (!user || !state.snapshot || state.loading || state.saving || state.conflict || state.error) return false
    const hidden = state.draft.filter(id => !optionalModules.has(id))
    const shown = state.draft.filter(id => optionalModules.has(id))
    const expected = state.baseVersion
    const body = { schema_version: 1, expected_version: expected, hidden_modules: hidden }
    if (!same(shown, state.baseline.filter(id => optionalModules.has(id)))) body.shown_modules = shown
    if (orderDirty(mode)) body.module_columns = sameColumns(state.draftColumns, defaultColumns[mode]) ? [] : state.draftColumns
    const expectedColumns = body.module_columns ?? state.baselineColumns
    state.saving = true; state.saveError = ''; state.notice = ''
    try {
      const snapshot = decode(await saveTodayPreferences(mode, body, user), mode)
      if (!current(user, ticket)) return false
      if (snapshot.version !== expected + 1 || !same(snapshot.hidden_modules, hidden) || !same(snapshot.shown_modules, shown) ||
          !sameColumns(snapshot.module_columns, expectedColumns)) {
        throw new Error('保存结果未确认，请读取最新设置后重试')
      }
      state.snapshot = snapshot; adoptDraft(state, snapshot); state.checkedAt = Date.now()
      state.notice = `已保存，将同步到同账号的${TODAY_LAYOUT_LABELS[mode]}`
      return true
    } catch (error) {
      if (current(user, ticket)) {
        state.saveError = error?.message || '保存失败，请重试'
        state.conflict = error?.status === 409
      }
      return false
    } finally {
      if (current(user, ticket)) state.saving = false
    }
  }
  function discardDrafts() {
    MODES.forEach(mode => {
      const state = states[mode]
      if (state.snapshot) adoptDraft(state, state.snapshot)
      state.saveError = ''; state.conflict = false; state.notice = ''
    })
  }
  function setShown(mode, id, visible) {
    const state = states[mode]
    const overridesDefault = visible === optionalModules.has(id)
    state.draft = overridesDefault ? [...new Set([...state.draft, id])] : state.draft.filter(item => item !== id)
    state.notice = ''
  }
  function setColumns(mode, columns) {
    states[mode].draftColumns = columns
    states[mode].notice = ''
  }
  function reset(mode) {
    states[mode].draft = []
    setColumns(mode, defaultColumns[mode])
  }
  function resume() {
    if (document.visibilityState === 'hidden') return
    void load(layoutMode.value, { ifStale: true })
  }
  watch(owner, () => {
    epoch++; flights.clear()
    MODES.forEach(mode => { states[mode] = freshState(mode) })
    if (owner.value) void load(layoutMode.value)
  }, { immediate: true, flush: 'sync' })
  watch(layoutMode, mode => {
    if (owner.value && !states[mode].snapshot && !states[mode].loading) {
      void load(mode)
    }
  }, { flush: 'sync' })
  onMounted(() => {
    document.addEventListener('visibilitychange', resume)
    window.addEventListener('pageshow', resume)
    window.addEventListener('focus', resume)
  })
  onBeforeUnmount(() => {
    alive = false; epoch++; flights.clear()
    document.removeEventListener('visibilitychange', resume)
    window.removeEventListener('pageshow', resume)
    window.removeEventListener('focus', resume)
  })
  return { owner, states, layoutMode, active, columns, shown, draftShown, dirty, anyDirty, anySaving, load, save, setShown, setColumns, reset, discardDrafts, gettingStartedShown, setGettingStartedShown }
}

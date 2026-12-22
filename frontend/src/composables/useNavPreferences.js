import { computed, reactive, watch } from 'vue'
import { getNavPreferences, saveNavPreferences } from '../api/navPreferences.js'
import { auth } from '../store/auth.js'

const modes = ['desktop', 'mobile']
const freshState = () => ({ snapshot: null, hiddenItems: [], checkedAt: null, loading: false, saving: false, error: '' })
const states = reactive({ desktop: freshState(), mobile: freshState() })
const owner = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
const reads = new Map()
const cacheKey = (user, mode) => `yuanhub:nav-preferences:v1:${mode}:${user}`

export const sameNavItems = (left, right) => left.length === right.length && left.every(id => right.includes(id))

function decode(value, mode) {
  if (value?.layout_mode !== mode || value.schema_version !== 1 || !Number.isSafeInteger(value.version) || value.version < 0 ||
      !Array.isArray(value.hidden_items) || value.hidden_items.some(id => typeof id !== 'string') ||
      new Set(value.hidden_items).size !== value.hidden_items.length) {
    throw new Error('导航设置响应格式不正确，请重试')
  }
  return value
}

// 切换身份时同步替换两端设置，避免沿用上个账号的导航。
watch(owner, user => {
  reads.clear()
  for (const mode of modes) {
    const state = freshState()
    if (user) {
      try {
        state.hiddenItems = decode(JSON.parse(localStorage.getItem(cacheKey(user, mode))), mode).hidden_items
      } catch { /* 缓存不可用时显示默认导航。 */ }
    }
    states[mode] = state
  }
}, { immediate: true, flush: 'sync' })

function applySnapshot(state, snapshot, user, mode) {
  state.snapshot = snapshot
  state.hiddenItems = snapshot.hidden_items
  state.checkedAt = Date.now()
  state.error = ''
  try { localStorage.setItem(cacheKey(user, mode), JSON.stringify(snapshot)) } catch { /* 当前页面仍使用服务器结果。 */ }
}

function load(mode, { ifStale = false } = {}) {
  const user = owner.value, state = states[mode]
  if (!user || state.saving) return Promise.resolve(null)
  const pending = reads.get(mode)
  if (pending) {
    if (!ifStale) state.loading = true
    return pending
  }
  const firstRead = state.checkedAt === null
  if (ifStale && !firstRead && Date.now() - state.checkedAt < 30_000) return Promise.resolve(state.snapshot)
  state.loading = !ifStale || firstRead
  state.checkedAt = Date.now()
  const current = () => states[mode] === state && reads.get(mode) === flight
  const flight = Promise.resolve().then(async () => {
    try {
      const snapshot = decode(await getNavPreferences(mode, user), mode)
      if (!current()) return null
      applySnapshot(state, snapshot, user, mode)
      return snapshot
    } catch (error) {
      if (current()) state.error = error?.message || '读取导航设置失败，请重试'
      return null
    } finally {
      if (current()) {
        state.loading = false
        reads.delete(mode)
      }
    }
  })
  reads.set(mode, flight)
  return flight
}

async function save(mode, expectedVersion, hiddenItems) {
  const user = owner.value, state = states[mode]
  if (!user || !state.snapshot || state.loading || state.saving || state.error) return null
  state.saving = true
  reads.delete(mode)
  try {
    const snapshot = decode(await saveNavPreferences(mode, {
      schema_version: 1,
      expected_version: expectedVersion,
      hidden_items: hiddenItems
    }, user), mode)
    if (states[mode] !== state) return null
    if (snapshot.version !== expectedVersion + 1 || !sameNavItems(snapshot.hidden_items, hiddenItems)) {
      throw new Error('保存结果未确认，请读取最新设置后重试')
    }
    applySnapshot(state, snapshot, user, mode)
    return snapshot
  } catch (error) {
    if (states[mode] !== state) return null
    throw error
  } finally {
    if (states[mode] === state) state.saving = false
  }
}

export function useNavPreferences(layoutMode) {
  const shown = id => !states[layoutMode.value].hiddenItems.includes(id)
  return { owner, layoutMode, states, shown, load, save }
}

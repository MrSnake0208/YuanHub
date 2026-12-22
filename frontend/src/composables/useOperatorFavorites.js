import { onScopeDispose, ref, shallowRef, watch } from 'vue'
import { addAgentFavorite, listAgentFavorites, removeAgentFavorite } from '../api/inventory.js'
import { confirmDisplayedReads, hasUnconfirmedReads, invalidateReads } from '../api/readCache.js'
import { activeAccount } from '../store/activeAccount.js'
import { auth } from '../store/auth.js'

const owner = () => auth.isLoggedIn && !auth.endingSession ? String(auth.userInfo?.id || '') : ''
// 跨页先等同一身份的写入结束再读。切号时换一张表，返回原账号也不接旧回执。
const writes = shallowRef(new Map())
watch([owner, () => auth.sessionGeneration, () => activeAccount.id, () => activeAccount.gameFor(activeAccount.id)],
  () => { writes.value = new Map() }, { flush: 'sync' })

export function isFavoritesChange(message, account) {
  const data = message?.data
  const target = data?.account_id || data?.accountId
  return !data?.preview && (!target || target === account) &&
    (message?.event === 'operator_favorites' || message?.event === 'account_stream_open' && !!data?.reconnected)
}

export async function readOperatorFavorites(account, onRevalidated) {
  const session = writes.value, user = owner()
  if (!account || !user) throw new Error('请登录并选择游戏账号。')
  if (session.size) await Promise.allSettled(session.values())
  if (session !== writes.value) throw new Error('账号已切换，请重新读取。')
  const data = await listAgentFavorites(account, onRevalidated)
  if (session !== writes.value) throw new Error('账号已切换，请重新读取。')
  if (data?.account_id !== account || !Array.isArray(data.agent_ids) ||
      data.agent_ids.some(id => typeof id !== 'string' || !id.trim())) {
    invalidateReads(user, account, ['inventory'])
    throw new Error('特别关注读取结果不完整，请重试。')
  }
  return new Set(data.agent_ids)
}

export function useOperatorFavorites({ enabled, humanErr, captureToast, clearToast }) {
  const favoriteAgentIds = ref(new Set()), favoriteBusyIds = ref(new Set())
  const favoriteLoading = ref(false), favoriteLoaded = ref(false), favoriteError = ref('')
  let sequence = 0, timer = null, refreshPending = false, disposed = false

  function reset() {
    sequence++
    clearTimeout(timer)
    timer = null
    refreshPending = false
    favoriteAgentIds.value = new Set()
    favoriteBusyIds.value = new Set()
    favoriteLoading.value = favoriteLoaded.value = false
    favoriteError.value = ''
    clearToast?.()
  }

  function invalidate() {
    sequence++
    favoriteLoaded.value = false
    favoriteLoading.value = false
    refreshPending = true
    clearToast?.()
    if (timer != null || !enabled()) return
    timer = setTimeout(() => {
      timer = null
      if (refreshPending) void loadAgentFavorites()
    }, 180)
  }

  async function loadAgentFavorites() {
    if (disposed || !enabled() || !owner() || favoriteLoading.value) return
    if (favoriteBusyIds.value.size) {
      refreshPending = true
      return
    }
    refreshPending = false
    const token = ++sequence, account = activeAccount.id
    const applyToast = captureToast?.(account)
    favoriteLoading.value = true
    favoriteError.value = ''
    try {
      const ids = await readOperatorFavorites(account, () => { if (token === sequence) invalidate() })
      if (token !== sequence) return
      favoriteAgentIds.value = ids
      favoriteLoaded.value = true
      applyToast?.({ account_id: account, agent_ids: [...ids] })
    } catch (error) {
      if (token !== sequence) return
      favoriteLoaded.value = false
      favoriteAgentIds.value = new Set()
      applyToast?.(null)
      favoriteError.value = humanErr(error, '特别关注同步失败')
    } finally {
      if (token === sequence) favoriteLoading.value = false
    }
  }

  function setFavorite(id, favorite) {
    if (favorite) favoriteAgentIds.value.add(id)
    else favoriteAgentIds.value.delete(id)
  }

  async function toggleAgentFavorite(entry) {
    const id = entry?.id, account = activeAccount.id, expectedUserId = owner()
    const session = writes.value
    const current = () => !disposed && session === writes.value
    if (hasUnconfirmedReads() && (!await confirmDisplayedReads(account, ['inventory']) || !current())) return
    if (disposed || !id || !account || !expectedUserId || !enabled() || favoriteLoading.value || session.has(id)) return
    if (!favoriteLoaded.value && !favoriteBusyIds.value.size) return loadAgentFavorites()
    const applyToast = captureToast?.(account)
    const wasFavorite = favoriteAgentIds.value.has(id)
    const save = wasFavorite ? removeAgentFavorite : addAgentFavorite
    setFavorite(id, !wasFavorite)
    favoriteBusyIds.value.add(id)
    favoriteError.value = ''
    try {
      const request = save(account, id, { expectedUserId })
      session.set(id, request)
      const data = await request
      if (!current()) return
      if (data?.account_id !== account || data.agent_id !== id || typeof data.favorite !== 'boolean') {
        throw new Error('关注状态未确认，请重试。')
      }
      setFavorite(id, data.favorite)
      applyToast?.({ account_id: account, agent_id: id, favorite: data.favorite })
    } catch (error) {
      if (!current()) return
      setFavorite(id, wasFavorite)
      favoriteError.value = humanErr(error, '关注状态保存失败，请重试')
    } finally {
      session.delete(id)
      if (current()) {
        favoriteBusyIds.value.delete(id)
        if (refreshPending && !favoriteBusyIds.value.size && timer == null) void loadAgentFavorites()
      }
    }
  }

  watch(writes, reset, { flush: 'sync' })
  watch([enabled, writes], loadAgentFavorites, { immediate: true })
  onScopeDispose(() => { disposed = true; reset() })
  return { favoriteAgentIds, favoriteBusyIds, favoriteLoading, favoriteLoaded, favoriteError,
    loadAgentFavorites, toggleAgentFavorite, invalidate }
}

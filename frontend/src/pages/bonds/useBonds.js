import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { computed, nextTick, onScopeDispose, reactive, ref, shallowRef, watch } from 'vue'
import * as api from '../../api/bonds.js'
import { useAccountList } from '../../composables/useAccountList.js'
import { getOperatorCatalog, getOperatorCurrent } from '../../api/operator.js'
import { operatorRosterPosition } from '../../data/operatorRosterOrder.js'
import { activeAccount, DEFAULT_ACCOUNT_GAME } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { matchesProfSubFilter } from '../../utils/operatorFilters.js'
import { matchesOperatorQuality } from '../../utils/operatorForms.js'
import { operatorHuaji } from '../../utils/operatorHuaji.js'
import { filterBonds, groupBonds, groupBondsByOperator, missingBattleMembers } from './rules.js'

const SORT_STORAGE_KEY = 'yuanhub:bonds:sort'

export function useBondPreference(key, initial, alternative) {
  const value = ref(initial)
  try {
    if (localStorage.getItem(key) === String(alternative)) value.value = alternative
  } catch { /* 存储受限时使用默认值 */ }
  watch(value, next => {
    try { localStorage.setItem(key, next) } catch { /* 存储受限时仅保留本次选择 */ }
  })
  return value
}

export function sortByRoster(groups, position) {
  // 稳定排序让同位次及未收录项沿用原有顺序。
  return groups.sort((a, b) => (position(a) - position(b)) || 0)
}

export function useBondOperatorFilters(operators, sortKey = SORT_STORAGE_KEY) {
  const operatorFilters = reactive({ quality: 'all', prof: '', subProf: '' })
  const operatorFilterCount = computed(() => [operatorFilters.quality !== 'all', operatorFilters.prof, operatorFilters.subProf].filter(Boolean).length)
  const operatorIds = computed(() => operatorFilterCount.value ? new Set(operators()
    .filter(op => matchesOperatorQuality(op, operatorFilters.quality) && matchesProfSubFilter(op, operatorFilters.prof, operatorFilters.subProf))
    .map(op => op.id)) : null)
  const sortOrder = useBondPreference(sortKey, 'roster', 'catalog')
  return { operatorFilters, operatorFilterCount, operatorIds, sortOrder }
}

export function useBonds() {
  const state = reactive({ accounts: [], accountsLoading: false, accountsError: '', catalog: null, archive: null, operators: [], owned: null, loading: false, busy: false, saveProgress: '', error: '', catalogError: '', operatorError: '', ownedError: '', notice: '', generation: 0, battleSavingId: '', battleError: null })
  const publicGame = ref(DEFAULT_ACCOUNT_GAME)
  const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
  const accountId = computed(() => activeAccount.id)
  const account = computed(() => state.accounts.find(a => a.id === accountId.value))
  const available = computed(() => !!identity.value && !!account.value)
  const game = computed(() => available.value ? account.value.game : publicGame.value)
  const writable = computed(() => available.value && !!state.archive && !!state.catalog && !state.loading && !state.busy && !state.catalogError && !state.error)
  const filters = reactive({ query: '', action: '', weather: '', effect: '', status: 'active', recorded: '', onlyOwned: false })
  const { operatorFilters, operatorFilterCount, operatorIds, sortOrder } = useBondOperatorFilters(() => state.operators)
  const pending = reactive(new Map())
  const canSave = computed(() => writable.value && !pending.size)
  const confirmed = computed(() => available.value ? state.archive?.records || [] : [])
  const confirmedIds = computed(() => new Set(confirmed.value.filter(row => row.triggered).map(row => row.bond_id)))
  const recorded = id => pending.get(id) ?? confirmedIds.value.has(id)
  const records = computed(() => pending.size ? [
    ...confirmed.value.filter(row => !pending.has(row.bond_id)),
    ...Array.from(pending, ([bond_id, triggered]) => ({ bond_id, triggered }))
  ] : confirmed.value)
  const hideOnRecord = useBondPreference('yuanhub:bonds:hideOnRecord', false, true)
  const autoHide = computed(() => filters.recorded === 'missing' && hideOnRecord.value)
  // 默认保留筛选时的快照，连续录入和回退都不挪动格子。
  const filterRecords = shallowRef([])
  let hiddenPending = false
  const filtered = computed(() => filterBonds(state.catalog?.entries || [], filterRecords.value, state.operators, filters, state.owned, operatorIds.value))
  const groups = computed(() => {
    const pairs = groupBonds(filtered.value)
    return sortOrder.value === 'roster' ? sortByRoster(pairs, pair => Math.min(...pair.members.map(operatorRosterPosition))) : pairs
  })
  const selected = ref([]), page = ref(0), batchMode = ref(false)
  const view = useBondPreference('yuanhub:bonds:view', 'codex', 'find')
  const operatorGroups = computed(() => {
    const groups = groupBondsByOperator(filtered.value, state.catalog?.entries || [], records.value, operatorIds.value)
    return sortOrder.value === 'roster' ? sortByRoster(groups, group => operatorRosterPosition(group.id)) : groups
  })
  const pageGroups = computed(() => operatorGroups.value.slice(page.value * 20, (page.value + 1) * 20))
  const summary = computed(() => state.archive?.summary || null)
  function refilter() {
    filterRecords.value = records.value
    // 保存途中取消勾选不会改变快照，失败时仍需找回已隐藏的格子。
    hiddenPending = autoHide.value && pending.size > 0
    if (!page.value) return
    const count = view.value === 'find' ? groups.value.length : operatorGroups.value.length
    page.value = Math.min(page.value, Math.max(0, Math.ceil(count / 20) - 1))
  }
  const saveError = ref('')
  let saving = null, errorTimer
  const sending = new Set()
  const waitForSaves = () => saving ?? true
  function showSaveError(message) {
    clearTimeout(errorTimer)
    saveError.value = message
    errorTimer = setTimeout(() => { saveError.value = '' }, 6000)
  }
  let alive = true, read = 0
  const capture = () => ({ generation: state.generation, identity: identity.value, accountId: accountId.value, game: game.value })
  const matches = token => alive && token.generation === state.generation && token.identity === identity.value && token.accountId === accountId.value && token.game === game.value
  let ownedEntries = []
  const beginOperators = useCatalogUpdates('operator', data => {
    state.operators = data?.operators || []
    if (data) state.operatorError = ''
    state.owned = ownedEntries.length
      ? new Map(ownedEntries.map(([id, row]) => [id, operatorHuaji({ ...state.operators.find(op => op.id === id), ...row }).owned]))
      : null
  })
  function reset() {
    pending.clear(); sending.clear(); saving = null
    clearTimeout(errorTimer); saveError.value = ''; filterRecords.value = []
    ownedEntries = []
    state.generation++; read++
    Object.assign(state, { catalog: null, archive: null, operators: [], owned: null, loading: false, busy: false, saveProgress: '', error: '', catalogError: '', operatorError: '', ownedError: '', notice: '', battleSavingId: '', battleError: null })
    selected.value = []; page.value = 0; filters.onlyOwned = false; filters.recorded = ''
  }
  async function refresh() {
    if (state.busy || pending.size || auth.endingSession) return false
    const token = capture(), serial = ++read
    const acceptOperators = beginOperators(() => matches(token))
    state.loading = true; state.error = ''; state.catalogError = ''; state.operatorError = ''; state.ownedError = ''; state.battleError = null
    try {
      const result = await Promise.allSettled([
        api.getBondCatalog(token.game), available.value ? api.getBondArchive(token.accountId, token.identity) : Promise.resolve(null),
        getOperatorCatalog(), available.value ? getOperatorCurrent({ accountId: token.accountId, game: token.game }) : Promise.resolve(null)
      ])
      if (!matches(token) || serial !== read) return false
      const [catalog, archive, operators, owned] = result
      state.catalog = catalog.status === 'fulfilled' ? catalog.value : null
      if (!state.catalog) state.catalogError = catalog.reason?.message || '羁绊目录读取失败，请重试。'
      state.archive = archive.status === 'fulfilled' ? archive.value : null
      if (archive.status === 'rejected') state.error = archive.reason?.message || '个人档案读取失败，请重试。'
      if (state.catalog?.game !== token.game && state.catalog) throw new Error('目录游戏不匹配，请重新读取。')
      if (state.archive && (state.archive.account_id !== token.accountId || state.archive.game !== token.game)) throw new Error('个人档案归属不一致，请重新读取。')
      if (state.archive && state.catalog && state.archive.catalog_version !== state.catalog.catalog_version) {
        state.archive = null; state.error = '目录正在更新，请刷新后继续；未显示旧版进度。'
      }
      if (state.catalog && selected.value.length) {
        const ids = new Set(state.catalog.entries.map(entry => entry.bond_id))
        selected.value = selected.value.filter(id => ids.has(id))
      }
      ownedEntries = []
      if (owned.status === 'fulfilled' && owned.value) {
        const documents = Array.isArray(owned.value) ? owned.value : [owned.value]
        ownedEntries = documents.filter(d => d.account_id === token.accountId && d.game === token.game).flatMap(d => Object.entries(d.entries || {}))
      }
      acceptOperators(operators.status === 'fulfilled' ? operators.value : null)
      if (operators.status === 'rejected') state.operatorError = operators.reason?.message || '密探资料读取失败。'
      if (owned.status === 'rejected') state.ownedError = '密探拥有资料读取失败，已显示全部组合。'
      if (!state.owned) filters.onlyOwned = false
      // 单格保存冲突时自动重读，保持当前筛选下的格子位置。
      if (!saving) refilter()
      return !!state.catalog && (!available.value || !!state.archive)
    } catch (error) {
      if (matches(token) && serial === read) { state.archive = null; state.error = error.message }
      return false
    } finally { if (matches(token) && serial === read) state.loading = false }
  }
  async function write(token, chunk, battle = false) {
    const version = state.catalog.catalog_version
    const result = battle
      ? await api.writeBattleBond(token.accountId, token.identity, state.archive.revision, version, chunk[0].bond_id, chunk[0].triggered)
      : await api.writeBonds(token.accountId, token.identity, state.archive.revision, version, chunk)
    if (result.account_id !== token.accountId || result.game !== token.game || result.catalog_version !== version) throw new Error('保存响应归属或目录不一致，请刷新核对。')
    return result
  }
  function toggleEntry(id) {
    if (!writable.value) return false
    const triggered = !recorded(id)
    // 已经发出的格子要等响应回来，才能判断反向点击是否还要写入。
    if (!sending.has(id) && triggered === confirmedIds.value.has(id)) pending.delete(id)
    else pending.set(id, triggered)
    if (autoHide.value) refilter()
    if (!saving) saving = drain(capture())
    return saving
  }
  async function drain(token) {
    try {
      while (pending.size && matches(token)) {
        const chunk = []
        for (const [bond_id, triggered] of pending) {
          sending.add(bond_id)
          chunk.push({ bond_id, triggered })
          if (chunk.length === 50) break
        }
        const result = await write(token, chunk)
        if (!matches(token)) return false
        state.archive = result
        for (const [id, triggered] of pending) {
          if (triggered === confirmedIds.value.has(id)) pending.delete(id)
        }
        // 只补写发送后改变的选择，不能重复提交服务器未确认的同一批。
        if (chunk.some(row => pending.get(row.bond_id) === row.triggered)) throw new Error('档案未确认保存结果。')
        sending.clear()
      }
      return true
    } catch (error) {
      if (!matches(token)) return false
      const count = pending.size
      pending.clear()
      if (error.status === 409) {
        const refreshed = await refresh()
        if (matches(token)) showSaveError(`${count} 格未保存。` + (refreshed ? '档案或目录已更新，请核对后重试。' : '刷新失败，请重新读取后重试。'))
      } else showSaveError(`${count} 格未保存，已恢复到上次保存的状态，请重试。`)
      if (matches(token) && (autoHide.value || hiddenPending)) refilter()
      return false
    } finally {
      if (matches(token)) { sending.clear(); saving = null; hiddenPending = false }
    }
  }
  function saveSelected(triggered) {
    return save(selected.value.map(bond_id => ({ bond_id, triggered })))
  }
  async function save(changes, battle = false) {
    if (!canSave.value || !changes.length) return false
    const token = capture()
    let saved = 0
    state.busy = true; state.notice = ''; state.error = ''; read++
    if (battle) { state.battleSavingId = changes[0].bond_id; state.battleError = null }
    try {
      for (let offset = 0; offset < changes.length; offset += 50) {
        if (!matches(token)) return false
        if (!battle) state.saveProgress = `正在保存 ${offset / 50 + 1} / ${Math.ceil(changes.length / 50)} 批…`
        const chunk = changes.slice(offset, offset + 50)
        const result = await write(token, chunk, battle)
        if (!matches(token)) return false
        state.archive = result; saved += chunk.length
        if (!battle) {
          const savedIds = new Set(chunk.map(change => change.bond_id))
          selected.value = selected.value.filter(id => !savedIds.has(id))
        }
      }
      if (!battle) state.notice = `已保存 ${saved} 条`
      return true
    } catch (error) {
      if (matches(token)) {
        const progress = `已保存 ${saved} 条，剩余 ${changes.length - saved} 条未保存，可重试。`
        if (error.status === 409) {
          state.busy = false
          const refreshed = await refresh()
          if (matches(token)) {
            if (battle) {
              state.battleError = {
                id: changes[0].bond_id,
                message: refreshed ? '档案或目录已更新，已刷新。请核对后重试。' : '档案或目录版本冲突，刷新失败。请重新读取后重试。'
              }
            } else state.notice = (refreshed ? '档案或目录已更新，请核对后重试。' : '刷新失败，请重新读取。') + progress
          }
        }
        else if (battle) state.battleError = { id: changes[0].bond_id, message: error.message || '保存失败，请重试。' }
        else state.notice = (error.message || '保存失败。') + ' ' + progress
      }
      return false
    } finally {
      if (matches(token)) {
        state.busy = false; state.saveProgress = ''; state.battleSavingId = ''
        if (!battle) refilter()
      }
    }
  }
  function saveBattle(id) {
    const entry = state.catalog?.battle?.find(row => row.bond_id === id)
    const records = state.archive?.battle_records
    if (!entry || !Array.isArray(records) || missingBattleMembers(entry, state.owned).length) return false
    return save([{ bond_id: id, triggered: !records.some(row => row.bond_id === id && row.triggered) }], true)
  }
  function select(id) {
    if (!writable.value) return
    if (selected.value.includes(id)) selected.value = selected.value.filter(value => value !== id)
    else selected.value.push(id)
  }
  watch([filters, operatorFilters, view], () => { page.value = 0 }, { flush: 'sync' })
  watch([filters, operatorFilters, sortOrder, view, batchMode], refilter, { flush: 'sync' })
  watch(hideOnRecord, () => { if (autoHide.value) refilter() }, { flush: 'sync' })
  watch(batchMode, active => { if (!active) selected.value = [] }, { flush: 'sync' })
  const loadAccounts = useAccountList(state, identity, {
    onStart() { state.accountsError = '' },
    onError(error) { state.accountsError = error.message }
  })
  watch([identity, accountId, game, available], ([owner], [previousOwner]) => {
    reset()
    if (owner || !previousOwner) refresh()
  }, { flush: 'sync', immediate: true })
  watch(() => auth.endingSession, async ending => {
    if (ending) return reset()
    // 正常退出会在结束请求后同步清空身份，等它完成再判断是否需要恢复。
    const token = capture()
    await nextTick()
    if (token.identity && matches(token)) await refresh()
  }, { flush: 'sync' })
  onScopeDispose(() => { alive = false; state.generation++; read++; clearTimeout(errorTimer) })
  return {
    state, identity, accountId, account, available, game, publicGame, writable, canSave, capture, matches, refresh, loadAccounts,
    filters, hideOnRecord, operatorFilters, operatorFilterCount, sortOrder, view, records, filtered, groups, operatorGroups, pageGroups, page, summary, recorded, refilter,
    batchMode, selected, select, saveSelected, saveBattle, pending, toggleEntry, waitForSaves, saveError
  }
}

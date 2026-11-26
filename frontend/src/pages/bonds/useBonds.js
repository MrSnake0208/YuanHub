import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { computed, onScopeDispose, reactive, ref, watch } from 'vue'
import * as api from '../../api/bonds.js'
import { listAccounts } from '../../api/accounts.js'
import { getOperatorCatalog, getOperatorCurrent } from '../../api/operator.js'
import { operatorRosterPosition } from '../../data/operatorRosterOrder.js'
import { activeAccount, DEFAULT_ACCOUNT_GAME } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import { matchesProfSubFilter } from '../../utils/operatorFilters.js'
import { matchesOperatorQuality } from '../../utils/operatorForms.js'
import { operatorHuaji } from '../../utils/operatorHuaji.js'
import { filterBonds, groupBonds, groupBondsByOperator, missingBattleMembers } from './rules.js'

const SORT_STORAGE_KEY = 'yuanhub:bonds:sort'

export function useBondPreference(key, initial, alternative) {
  const value = ref(initial)
  try {
    if (localStorage.getItem(key) === alternative) value.value = alternative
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
  const records = computed(() => available.value ? state.archive?.records || [] : [])
  const filtered = computed(() => filterBonds(state.catalog?.entries || [], records.value, state.operators, filters, state.owned, operatorIds.value))
  const groups = computed(() => {
    const pairs = groupBonds(filtered.value)
    return sortOrder.value === 'roster' ? sortByRoster(pairs, pair => Math.min(...pair.members.map(operatorRosterPosition))) : pairs
  })
  const selected = ref([]), page = ref(0)
  const operatorGroups = computed(() => {
    const groups = groupBondsByOperator(filtered.value, state.catalog?.entries || [], records.value, operatorIds.value)
    return sortOrder.value === 'roster' ? sortByRoster(groups, group => operatorRosterPosition(group.id)) : groups
  })
  const pageGroups = computed(() => operatorGroups.value.slice(page.value * 20, (page.value + 1) * 20))
  const summary = computed(() => state.archive?.summary || null)
  const recorded = id => records.value.some(r => r.bond_id === id && r.triggered)
  let alive = true, read = 0, accountRead = 0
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
    ownedEntries = []
    state.generation++; read++
    Object.assign(state, { catalog: null, archive: null, operators: [], owned: null, loading: false, busy: false, saveProgress: '', error: '', catalogError: '', operatorError: '', ownedError: '', notice: '', battleSavingId: '', battleError: null })
    selected.value = []; page.value = 0; filters.onlyOwned = false; filters.recorded = ''
  }
  async function refresh() {
    if (state.busy) return false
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
      ownedEntries = []
      if (owned.status === 'fulfilled' && owned.value) {
        const documents = Array.isArray(owned.value) ? owned.value : [owned.value]
        ownedEntries = documents.filter(d => d.account_id === token.accountId && d.game === token.game).flatMap(d => Object.entries(d.entries || {}))
      }
      acceptOperators(operators.status === 'fulfilled' ? operators.value : null)
      if (operators.status === 'rejected') state.operatorError = operators.reason?.message || '密探资料读取失败。'
      if (owned.status === 'rejected') state.ownedError = '密探拥有资料读取失败，已显示全部组合。'
      if (!state.owned) filters.onlyOwned = false
      return !!state.catalog && (!available.value || !!state.archive)
    } catch (error) {
      if (matches(token) && serial === read) { state.archive = null; state.error = error.message }
      return false
    } finally { if (matches(token) && serial === read) state.loading = false }
  }
  async function loadAccounts() {
    const owner = identity.value, serial = ++accountRead
    if (!owner) return
    state.accountsLoading = true; state.accountsError = ''
    try {
      const accounts = await listAccounts(owner)
      if (!alive || identity.value !== owner || serial !== accountRead) return
      state.accounts = accounts; activeAccount.syncAccounts(accounts)
      if (!accounts.some(a => a.id === accountId.value)) activeAccount.set(accounts[0]?.id || '')
    } catch (error) { if (alive && identity.value === owner && serial === accountRead) state.accountsError = error.message }
    finally { if (alive && identity.value === owner && serial === accountRead) state.accountsLoading = false }
  }
  async function save(changes, batch = false, battle = false) {
    if (!writable.value || !changes.length) return false
    const token = capture(), version = state.catalog.catalog_version
    let saved = 0
    state.busy = true; state.notice = ''; state.error = ''; read++
    if (battle) { state.battleSavingId = changes[0].bond_id; state.battleError = null }
    try {
      for (let offset = 0; offset < changes.length; offset += 50) {
        if (!matches(token)) return false
        if (batch) state.saveProgress = `正在保存 ${offset / 50 + 1} / ${Math.ceil(changes.length / 50)} 批…`
        const chunk = changes.slice(offset, offset + 50)
        const result = battle
          ? await api.writeBattleBond(token.accountId, token.identity, state.archive.revision, version, chunk[0].bond_id, chunk[0].triggered)
          : await api.writeBonds(token.accountId, token.identity, state.archive.revision, version, chunk)
        if (!matches(token)) return false
        if (result.account_id !== token.accountId || result.game !== token.game || result.catalog_version !== version) throw new Error('保存响应归属或目录不一致，请刷新核对。')
        state.archive = result; saved += chunk.length
        if (!battle) {
          const savedIds = new Set(chunk.map(change => change.bond_id))
          selected.value = selected.value.filter(id => !savedIds.has(id))
        }
      }
      if (!battle) selected.value = []
      if (batch) state.notice = `已保存 ${saved} 条`
      return true
    } catch (error) {
      if (matches(token)) {
        const progress = `已保存 ${saved} 条，剩余 ${changes.length - saved} 条未保存，可重试。`
        if (error.status === 409) {
          const remaining = [...selected.value]
          state.busy = false
          const refreshed = await refresh()
          if (matches(token)) {
            if (batch) selected.value = remaining
            if (battle) {
              state.battleError = {
                id: changes[0].bond_id,
                message: refreshed ? '档案或目录已更新，已刷新。请核对后重试。' : '档案或目录版本冲突，刷新失败。请重新读取后重试。'
              }
            } else state.error = '档案或目录版本冲突，已尝试刷新。请核对后重试。' + (batch ? progress : '')
          }
        }
        else if (battle) state.battleError = { id: changes[0].bond_id, message: error.message || '保存失败，请重试。' }
        else if (batch) state.notice = (error.message || '保存失败。') + ' ' + progress
        else state.error = error.message || '保存失败，未显示为已保存；请刷新后重试。'
      }
      return false
    } finally { if (matches(token)) { state.busy = false; state.saveProgress = ''; state.battleSavingId = '' } }
  }
  function saveBattle(id) {
    const entry = state.catalog?.battle?.find(row => row.bond_id === id)
    const records = state.archive?.battle_records
    if (!entry || !Array.isArray(records) || missingBattleMembers(entry, state.owned).length) return false
    return save([{ bond_id: id, triggered: !records.some(row => row.bond_id === id && row.triggered) }], false, true)
  }
  function select(id) {
    if (!writable.value) return
    if (selected.value.includes(id)) selected.value = selected.value.filter(value => value !== id)
    else selected.value.push(id)
  }
  watch([filters, operatorFilters], () => { selected.value = []; page.value = 0 }, { flush: 'sync' })
  watch(page, () => { selected.value = [] }, { flush: 'sync' })
  useAccountListUpdates(next => { state.accounts = next; activeAccount.syncAccounts(next) })
  watch(identity, () => { state.accounts = []; accountRead++; loadAccounts() }, { flush: 'sync', immediate: true })
  watch([identity, accountId, game, available], () => { reset(); refresh() }, { flush: 'sync', immediate: true })
  onScopeDispose(() => { alive = false; state.generation++; accountRead++; read++ })
  return { state, identity, accountId, account, available, game, publicGame, writable, filters, operatorFilters, operatorFilterCount, sortOrder, records, filtered, groups, operatorGroups, pageGroups, selected, page, summary, recorded, capture, matches, refresh, loadAccounts, save, saveBattle, select }
}

import { useCatalogUpdates } from '../../composables/useCatalogUpdates.js'
import { createRecruitmentId } from './createRecruitmentId.js'
import { isRecruitmentOperator } from '../../utils/operatorForms.js'
import { computed, onScopeDispose, reactive, watch } from 'vue'
import * as api from '../../api/recruitment.js'
import { listAccounts } from '../../api/accounts.js'
import { getOperatorCatalog } from '../../api/operator.js'
import { useAccountListUpdates } from '../../store/accountList.js'
import { activeAccount } from '../../store/activeAccount.js'
import { auth } from '../../store/auth.js'
import { subscribeAccountEvents } from '../../store/accountEvents.js'
import { operatorCatalogEntries } from './rules.js'
import { useRecruitmentPreviews } from './useRecruitmentPreviews.js'

function checkRecordPage(page, poolId, seen, revision, poolIds) {
  if (!Array.isArray(page.items) || !Number.isInteger(page.archive_revision)) throw new Error('记录分页不完整，请重新读取')
  if (revision != null && page.archive_revision !== revision) {
    if (poolIds) throw Object.assign(new Error('档案已变化'), { code: 'ARCHIVE_CHANGED' })
    throw new Error('档案已变化，请关闭后重新打开本池')
  }
  for (const event of page.items) {
    const belongs = poolIds ? poolIds.has(event.pool_id) : event.pool_id === poolId
    if (!event.event_id || seen.has(event.event_id) || !belongs || event.deleted_at) {
      throw new Error(poolIds ? '档案记录不完整，请重新读取' : '记录分页不完整或不属于本池，请重新读取')
    }
    seen.add(event.event_id)
  }
}

export function useRecruitment() {
  const state = reactive({ accounts: [], archive: null, catalog: [], operators: [], loading: false, refreshing: false, accountsLoading: false, busy: false, error: '', catalogError: '', notice: '', contextVersion: 0, requestVersion: 0, records: [], recordsLoading: false, recordsError: '', recordsRevision: null, recordsCursor: null })
  useAccountListUpdates(next => { state.accounts = next })
  const identity = computed(() => auth.accessToken && auth.userInfo?.id ? String(auth.userInfo.id) : '')
  const accountId = computed(() => activeAccount.id)
  const game = computed(() => activeAccount.gameFor(accountId.value))
  const available = computed(() => !!identity.value && state.accounts.some(account => account.id === accountId.value))
  const writable = computed(() => available.value && !!state.archive && !state.archive.game_mismatch && !state.loading && !state.busy)
  const agents = computed(() => state.operators.filter(agent => isRecruitmentOperator(agent, game.value)))
  let generation = 0, readGeneration = 0, accountsGeneration = 0, alive = true, pendingCommand = null, recordsGeneration = 0
  let refreshFlight = null, catalogGame = '', catalogLoaded = false, operatorsLoaded = false, catalogError = '', operatorsError = ''
  const capture = () => ({ generation, identity: identity.value, accountId: accountId.value, game: game.value })
  const matches = token => alive && token.generation === generation && token.identity === identity.value && token.accountId === accountId.value && token.game === game.value && available.value
  const { previews, load: loadPreview } = useRecruitmentPreviews({ state, capture, matches, available })
  function updateCatalogError() {
    state.catalogError = [catalogError, operatorsError].filter(Boolean).join('；')
    if (state.catalogError) state.catalogError += '。已有档案仍可查看和维护，新增需等待目录恢复。'
  }
  const beginPools = useCatalogUpdates(() => 'recruitment:' + game.value, data => {
    state.catalog = data.pools
    catalogLoaded = true; catalogError = ''
    updateCatalogError()
  })
  const beginOperators = useCatalogUpdates('operator', data => {
    state.operators = operatorCatalogEntries(data)
    operatorsLoaded = true; operatorsError = ''
    updateCatalogError()
  })
  function reset() {
    generation++; readGeneration++; recordsGeneration++; pendingCommand = null
    refreshFlight = null
    state.refreshing = false
    const keepCatalog = catalogGame === game.value
    if (!keepCatalog) { catalogGame = game.value; catalogLoaded = false; operatorsLoaded = false; catalogError = ''; operatorsError = '' }
    Object.assign(state, { archive: null, catalog: keepCatalog ? state.catalog : [], operators: keepCatalog ? state.operators : [], records: [], recordsLoading: false, recordsError: '', recordsRevision: null, recordsCursor: null, loading: false, busy: false, error: '', catalogError: keepCatalog ? state.catalogError : '', notice: '', contextVersion: state.contextVersion + 1, requestVersion: state.requestVersion + 1 })
  }
  function refresh(revision) {
    if (!available.value) return
    const requestedRevision = Number.isInteger(revision) ? revision : null
    if (requestedRevision != null && state.archive && requestedRevision <= state.archive.archive_revision) return
    if (refreshFlight && matches(refreshFlight)) {
      if (requestedRevision == null) refreshFlight.rerun = true
      else refreshFlight.revision = Math.max(refreshFlight.revision ?? requestedRevision, requestedRevision)
      return refreshFlight.promise
    }
    const flight = { ...capture(), revision: requestedRevision, rerun: false }
    refreshFlight = flight
    state.refreshing = true
    flight.promise = (async () => {
      for (let attempt = 0; attempt < 2; attempt++) {
        flight.rerun = false
        if (!await readArchive(flight)) break
        if (!matches(flight) || !flight.rerun && (flight.revision == null || state.archive && state.archive.archive_revision >= flight.revision)) break
      }
    })().finally(() => {
      if (refreshFlight !== flight) return
      refreshFlight = null
      state.refreshing = false
    })
    return flight.promise
  }
  async function readArchive(token) {
    const read = ++readGeneration
    const sameGame = () => available.value && game.value === token.game
    const acceptPools = catalogLoaded ? null : beginPools(sameGame)
    const acceptOperators = operatorsLoaded ? null : beginOperators(sameGame)
    state.loading = !state.archive
    try {
      const [archive, catalog, operators] = await Promise.all([
        api.getRecruitmentArchive(token.accountId),
        !acceptPools ? null : api.getRecruitmentCatalog(token.game).then(data => { if (!Array.isArray(data?.pools)) throw new Error('公共卡池目录响应无效'); return data }).catch(error => ({ pools: [], error: error.message })),
        !acceptOperators ? null : getOperatorCatalog().catch(error => ({ error: error.message }))
      ])
      if (!matches(token) || read !== readGeneration) return
      if (state.archive && state.archive.archive_revision !== archive.archive_revision) state.requestVersion++
      archive.pools = archive.pools.map(pool => ({ ...pool, catalog_state: archive.pool_states?.[pool.pool_id] }))
      state.archive = archive
      state.error = ''
      if (catalog?.error) catalogError = catalog.error
      else if (acceptPools) acceptPools(catalog)
      if (operators?.error) operatorsError = operators.error
      else if (acceptOperators) {
        try { acceptOperators(operators) } catch (error) { operatorsError = error.message }
      }
      updateCatalogError()
      return true
    } catch (error) {
      if (matches(token) && read === readGeneration) {
        state.error = error.message || '读取失败，请重试'
        if (error.status === 404) await loadAccounts(false)
      }
    } finally { if (matches(token) && read === readGeneration) state.loading = false }
  }
  async function loadPoolRecords(poolId, cursor = null) {
    if (!available.value) return false
    const token = capture(), read = ++recordsGeneration
    state.recordsLoading = true; state.recordsError = ''
    if (!cursor) { state.records = []; state.recordsRevision = null; state.recordsCursor = null }
    try {
      const page = await api.listRecruitmentEvents({ accountId: token.accountId, poolId, cursor, order: 'asc', limit: 100 })
      if (!matches(token) || read !== recordsGeneration) return false
      checkRecordPage(page, poolId, new Set(state.records.map(event => event.event_id)), state.recordsRevision)
      state.records = cursor ? state.records.concat(page.items) : page.items
      state.recordsRevision = page.archive_revision; state.recordsCursor = page.next_cursor
      return true
    } catch (error) {
      if (matches(token) && read === recordsGeneration) state.recordsError = error.message || '读取出货记录失败，请重试'
      return false
    } finally { if (matches(token) && read === recordsGeneration) state.recordsLoading = false }
  }
  // 分享独立续读，不改变编辑器的游标、筛选和已加载范围。
  async function readShareRecords(poolId, signal) {
    const all = poolId == null
    const token = capture(), read = recordsGeneration, revision = all ? state.archive?.archive_revision : state.recordsRevision
    function checkContext() {
      const editorChanged = !all && (read !== recordsGeneration || state.recordsLoading || state.recordsError)
      if (signal.aborted || !matches(token) || editorChanged || state.busy || state.loading ||
        !Number.isInteger(revision) || revision !== state.archive?.archive_revision) {
        throw new Error(all ? '档案已变化或尚未就绪，请重新打开分享' : '档案已变化或尚未就绪，请重新打开本池')
      }
    }
    checkContext()
    const count = all ? state.archive.summary.event_count : state.archive.pool_summaries?.[poolId]?.event_count
    const records = all ? [] : state.records.slice(), seen = new Set(), cursors = new Set()
    const incomplete = all ? '档案记录未读完整，请重新读取' : '本池记录未读完整，请重新读取'
    if (!Number.isInteger(count) || count < records.length) throw new Error(incomplete)
    if (count > 20000) throw new Error(all ? '分享最多支持 20000 条记录' : '记录过多，请改用手动截图')
    const poolIds = all ? new Set(state.archive.pools.map(pool => pool.pool_id)) : null
    if (!all) checkRecordPage({ items: records, archive_revision: revision }, poolId, seen, revision)
    let cursor = all ? null : state.recordsCursor
    while (cursor || (all && !records.length && count)) {
      if (cursors.has(cursor) || records.length >= count) throw new Error(incomplete)
      cursors.add(cursor)
      const query = { accountId: token.accountId, cursor, order: 'asc', limit: 100 }
      if (!all) query.poolId = poolId
      const page = await api.listRecruitmentEvents(query)
      checkContext()
      checkRecordPage(page, poolId, seen, revision, poolIds)
      if (!page.items.length || records.length + page.items.length > count) throw new Error(incomplete)
      records.push(...page.items)
      cursor = page.next_cursor
    }
    if (records.length !== count) throw new Error(incomplete)
    return records
  }
  async function command(operation, data, options = {}) {
    if (!writable.value) return null
    const token = capture()
    const content = JSON.stringify({ operation, data, explicitRevision: options.expectedRevision })
    if (!pendingCommand || pendingCommand.content !== content) pendingCommand = { content, id: options.requestId || createRecruitmentId(), revision: options.expectedRevision ?? state.archive.archive_revision }
    const requestId = pendingCommand.id, expectedRevision = pendingCommand.revision
    state.busy = true; state.error = ''; state.notice = ''
    let result, failure
    try {
      result = await api.recruitmentCommand({ accountId: token.accountId, expectedRevision, requestId, operation, data })
    } catch (error) {
      failure = error
    } finally { if (matches(token)) state.busy = false }
    if (!matches(token)) return null
    if (failure) {
      if (failure.status === 409) { pendingCommand = null; state.requestVersion++; await refresh(); if (matches(token)) state.error = '档案已发生变化。草稿已保留，请核对后重新提交。' }
      else state.error = failure.message || '保存失败，草稿已保留'
      throw failure
    }
    pendingCommand = null; state.requestVersion++
    await refresh(result.archive_revision)
    return matches(token) ? result : null
  }
  async function loadAccounts(reload = true) {
    const owner = identity.value, version = generation, read = ++accountsGeneration
    if (!owner) return
    state.accountsLoading = true
    try {
      const accounts = await listAccounts()
      if (!alive || owner !== identity.value || version !== generation || read !== accountsGeneration) return
      state.accounts = accounts; activeAccount.syncAccounts(accounts)
      if (!accounts.some(account => account.id === accountId.value)) activeAccount.set(accounts[0]?.id || '')
      else if (reload) await refresh()
    } catch (error) { if (owner === identity.value && version === generation && read === accountsGeneration) state.error = error.message }
    finally { if (owner === identity.value && read === accountsGeneration) state.accountsLoading = false }
  }
  watch(identity, () => { reset(); state.accounts = []; loadAccounts() }, { immediate: true, flush: 'sync' })
  watch([accountId, game], () => { reset(); refresh() }, { flush: 'sync' })
  const unsubscribe = subscribeAccountEvents(message => {
    if (!available.value || message.data?.account_id !== accountId.value) return
    const event = message.event || message.type
    if (event === 'account_stream_open' && !message.data?.reconnected) return
    if (['account_updated', 'account_deleted', 'account_stream_open'].includes(event)) loadAccounts()
    else if (event === 'recruitment_changed') refresh(message.data?.archive_revision)
  })
  onScopeDispose(() => { alive = false; generation++; unsubscribe() })
  return { state, accountId, identity, game, available, writable, agents, capture, matches, refresh, command, loadPoolRecords, readShareRecords, loadAccounts, previews, loadPreview }
}

import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { createBattleDraft, battleDraftDiscError } from '../utils/battleImages.js'
import { battleCloudCacheKey, battleDraftKey, decodeBattleCloudCache, decodeBattleDraft, encodeBattleCloudCache, encodeBattleDraft, validateBattleDraft } from '../utils/battleDraft.js'
import { createBattleDraft as createCloudDraft, deleteBattleDraft, getBattleDraft, listBattleDrafts, saveBattleDraft } from '../api/battleDrafts.js'
import { dialog } from '../utils/dialog.js'

const DEFAULT_DRAFT_LIMIT = 100
const SYNC_DELAY = 1500
const teamDraftModel = {
  create: previous => ({ ...createBattleDraft(), author: previous?.author?.trim() || '' }), validate: validateBattleDraft, error: battleDraftDiscError,
  localKey: battleDraftKey, cacheKey: battleCloudCacheKey, encode: encodeBattleDraft, decode: decodeBattleDraft,
  encodeCache: encodeBattleCloudCache, decodeCache: decodeBattleCloudCache,
  api: { createBattleDraft: createCloudDraft, deleteBattleDraft, getBattleDraft, listBattleDrafts, saveBattleDraft },
}

/**
 * 游客或无游戏账号：单份本机草稿（原行为）。
 * 已登录且选中游戏账号：云草稿数量按服务端返回的上限控制；编辑即时写入本机缓存，停顿后按版本号同步云端。
 */
export function useBattleDraft(userId, accountId, accountGame, model = teamDraftModel) {
  const { create: createBattleDraft, validate: validateBattleDraft, error: battleDraftDiscError,
    localKey: battleDraftKey, cacheKey: battleCloudCacheKey, encode: encodeBattleDraft, decode: decodeBattleDraft,
    encodeCache: encodeBattleCloudCache, decodeCache: decodeBattleCloudCache } = model
  const { createBattleDraft: createCloudDraft, deleteBattleDraft, getBattleDraft, listBattleDrafts, saveBattleDraft } = model.api
  const draft = ref(createBattleDraft()), status = ref(''), storageError = ref(''), blocked = ref(false), revision = ref(0)
  const discError = computed(() => battleDraftDiscError(draft.value))
  const saveError = computed(() => discError.value ? discError.value + '修正后自动保存，原存档未覆盖。' : storageError.value)
  const cloud = computed(() => Boolean(userId.value && accountId.value))
  const draftLimit = ref(DEFAULT_DRAFT_LIMIT)
  const missingCloudDraft = ref(false)
  const drafts = ref([]), currentId = ref(''), cloudLoading = ref(false), cloudError = ref(''), conflict = ref(false), syncing = ref(false), cloudUnavailable = ref(false)
  const localKey = computed(() => battleDraftKey(userId.value, accountId.value))
  const cacheKey = computed(() => cloud.value ? battleCloudCacheKey(userId.value, accountId.value) : '')
  // 页面用 key 判断异步操作期间是否换了草稿；云模式下切换草稿也算换范围。
  const key = computed(() => cloud.value ? cacheKey.value + ':' + currentId.value : localKey.value)
  const saved = ref('')
  const scopeSeq = ref(0), cloudMutating = ref(false)
  let restoring = false, degraded = false, disposed = false, baseRevision = 0, cloudSaved = '', syncTimer = 0, syncPromise = null
  const dirty = computed(() => JSON.stringify(draft.value) !== saved.value)
  const blank = previous => ({ ...createBattleDraft(previous), game: accountGame.value || model.game || '如鸢' })

  function apply(value, persisted = JSON.stringify(value)) {
    restoring = true; draft.value = value; saved.value = persisted; revision.value++; restoring = false
  }

  function save() {
    if (blocked.value) return false
    if (discError.value) { status.value = '命盘待修正，尚未保存'; return false }
    if (cloud.value && !currentId.value) return false
    try {
      const text = JSON.stringify(draft.value)
      if (cloud.value) localStorage.setItem(cacheKey.value, encodeBattleCloudCache(currentId.value, baseRevision, draft.value, conflict.value || syncing.value || text !== cloudSaved))
      else localStorage.setItem(localKey.value, encodeBattleDraft(draft.value))
      saved.value = text
      storageError.value = ''
    } catch {
      status.value = ''
      storageError.value = cloud.value ? '本机缓存未保存，云端同步完成前请勿关闭页面。' : '本机攻略未保存，请导出攻略文件备份后再离开。'
      if (!cloud.value) return false
    }
    if (missingCloudDraft.value) { status.value = '本机草稿待处理'; return true }
    if (cloud.value) { status.value = storageError.value ? '等待云端同步' : '已保存到本机，等待同步'; scheduleSync() } else status.value = '已保存到本机'
    return true
  }

  // ---------- 云端同步 ----------
  const cloudPending = () => cloud.value && Boolean(currentId.value) && JSON.stringify(draft.value) !== cloudSaved
  function scheduleSync() {
    clearTimeout(syncTimer)
    syncTimer = setTimeout(() => { void flush() }, SYNC_DELAY)
  }
  function summarize(record) {
    return { id: record.id, title: record.title, game: record.game, revision: record.revision, updated_at: record.updated_at }
  }
  function upsertSummary(record) {
    drafts.value = [summarize(record), ...drafts.value.filter(item => item.id !== record.id)]
  }
  /** 立即同步当前攻略；返回 true 表示云端已是最新（或无需同步）。 */
  async function flush() {
    if (disposed) return false
    const seq = scopeSeq.value
    clearTimeout(syncTimer); syncTimer = 0
    while (syncPromise) await syncPromise
    if (seq !== scopeSeq.value) return false
    if (!cloudPending()) return !conflict.value
    if (conflict.value || discError.value || cloudLoading.value) return false
    syncPromise = push().finally(() => { syncPromise = null })
    return syncPromise
  }
  async function push() {
    const seq = scopeSeq.value, id = currentId.value, text = JSON.stringify(draft.value)
    let body
    try { body = validateBattleDraft(draft.value) } catch (reason) { cloudError.value = reason.message; return false }
    syncing.value = true
    try {
      const record = await saveBattleDraft(userId.value, accountId.value, id, baseRevision, body)
      if (seq !== scopeSeq.value || id !== currentId.value) return false
      baseRevision = record.revision; cloudSaved = text; cloudError.value = ''
      upsertSummary(record)
      writeCache()
      if (cloudPending()) { status.value = '已保存到本机，等待同步'; scheduleSync() } else status.value = '已同步到云端'
      return true
    } catch (reason) {
      if (seq !== scopeSeq.value || id !== currentId.value) return false
      if (reason?.code === 'battle_draft_revision_conflict') {
        conflict.value = true; cloudError.value = '这份云端攻略已在其他设备更新，本机修改尚未同步。'
      } else if (reason?.code === 'battle_draft_not_found') {
        markCloudDraftMissing()
      } else {
        cloudError.value = storageError.value
          ? '本机和云端都未保存，请先导出攻略文件备份。'
          : '云端同步失败，修改已保存在本机，继续编辑时会自动重试。'
      }
      status.value = '尚未同步到云端'
      return false
    } finally { if (seq === scopeSeq.value) syncing.value = false }
  }
  function writeCache() {
    if (blocked.value) return
    try { localStorage.setItem(cacheKey.value, encodeBattleCloudCache(currentId.value, baseRevision, draft.value, cloudPending())) } catch { /* 命盘错误或存储已满时保留上次缓存 */ }
  }
  function readCache() {
    try {
      const raw = localStorage.getItem(cacheKey.value)
      return raw ? decodeBattleCloudCache(raw) : null
    } catch {
      blocked.value = true
      storageError.value = '本机草稿缓存无法读取，原存档未覆盖。请先备份原存档，再确认覆盖。'
      return null
    }
  }

  /** 打开一份云端攻略记录；cache 为同一份攻略的本机缓存时，恢复未同步修改或询问冲突。 */
  async function open(record, seq, cache) {
    const remote = validateBattleDraft(record.draft)
    let value = remote, pending = false
    const remoteText = JSON.stringify(remote)
    if (cache?.pending && cache.id === record.id && JSON.stringify(cache.draft) !== remoteText) {
      if (cache.revision === record.revision) { value = cache.draft; pending = true }
      else if (await dialog.confirm({ title: '保留本机未同步的修改？', message: `“${record.title || '未命名攻略'}”已在其他设备更新，本机还有尚未同步的修改。保留本机修改会覆盖云端版本；使用云端版本会丢弃本机修改。`, confirmText: '保留本机修改', cancelText: '使用云端版本' })) {
        value = cache.draft; pending = true
      }
      if (seq !== scopeSeq.value) return
    }
    baseRevision = record.revision; cloudSaved = remoteText; conflict.value = false; missingCloudDraft.value = false; cloudError.value = ''
    currentId.value = record.id
    apply(value)
    writeCache()
    status.value = pending ? '已保存到本机，等待同步' : '已同步到云端'
    if (pending) scheduleSync()
  }

  function resetCloud() {
    clearTimeout(syncTimer); syncTimer = 0
    cloudMutating.value = false
    draftLimit.value = DEFAULT_DRAFT_LIMIT
    drafts.value = []; currentId.value = ''; conflict.value = false; cloudError.value = ''; cloudUnavailable.value = false; syncing.value = false
    baseRevision = 0; cloudSaved = ''; degraded = false; missingCloudDraft.value = false
  }

  function markCloudDraftMissing() {
    missingCloudDraft.value = true
    conflict.value = true
    drafts.value = drafts.value.filter(item => item.id !== currentId.value)
    status.value = '本机草稿待处理'
    cloudError.value = '原云端攻略已删除，本机内容仍保留。可以另存为云端攻略或导出文件。'
  }

  function recoverMissingCache(cache) {
    currentId.value = cache.id; baseRevision = cache.revision
    apply(cache.draft)
    markCloudDraftMissing()
  }

  // 旧版单份本机草稿：首次进入云草稿时作为一份云草稿迁移，成功后才删除本机原件。
  async function migrateLegacy(list) {
    const sourceKey = localKey.value
    let raw, legacy
    try {
      raw = localStorage.getItem(sourceKey)
      if (!raw) return list
      legacy = decodeBattleDraft(raw)
    } catch { return list }
    const empty = JSON.stringify({ ...legacy, game: '' }) === JSON.stringify({ ...createBattleDraft(), game: '' })
    if (!empty) {
      if (list.length >= draftLimit.value || legacy.game !== accountGame.value) return list
      list = [summarize(await createCloudDraft(userId.value, accountId.value, legacy)), ...list]
    }
    try {
      if (localStorage.getItem(sourceKey) === raw) localStorage.removeItem(sourceKey)
    } catch { /* 存储不可用时保留本机原件。 */ }
    return list
  }

  async function loadCloud() {
    const seq = ++scopeSeq.value
    resetCloud()
    apply(blank())
    if (!accountGame.value) { cloudLoading.value = true; return }
    cloudLoading.value = true; status.value = ''
    const cache = readCache()
    try {
      const result = await listBattleDrafts(userId.value, accountId.value)
      if (seq !== scopeSeq.value) return
      draftLimit.value = result.limit ?? DEFAULT_DRAFT_LIMIT
      const list = await migrateLegacy(result.drafts || [])
      if (seq !== scopeSeq.value) return
      drafts.value = list
      const cachedRecord = list.find(item => item.id === cache?.id)
      if (cache?.pending && !cachedRecord) {
        recoverMissingCache(cache)
        return
      }
      if (!list.length) {
        const record = await createCloudDraft(userId.value, accountId.value, validateBattleDraft(blank()))
        if (seq !== scopeSeq.value) return
        drafts.value = [summarize(record)]
        await open(record, seq, null)
        return
      }
      const id = cachedRecord?.id || list[0].id
      const record = await getBattleDraft(userId.value, accountId.value, id)
      if (seq !== scopeSeq.value) return
      await open(record, seq, cache)
    } catch (reason) {
      if (seq !== scopeSeq.value) return
      if (cache?.pending && reason?.code === 'battle_draft_not_found') {
        recoverMissingCache(cache)
        return
      }
      // 云端不可用时用本机缓存继续编辑；同步按缓存记录的版本号进行，冲突时再提示。
      if (cache && cache.draft.game === accountGame.value) {
        currentId.value = cache.id; baseRevision = cache.revision
        drafts.value = [{ id: cache.id, title: cache.draft.title, game: cache.draft.game, revision: cache.revision, updated_at: null }]
        apply(cache.draft); cloudSaved = cache.pending ? '' : JSON.stringify(cache.draft); degraded = true
        cloudError.value = '云端攻略列表读取失败，正在编辑本机缓存的攻略，恢复连接后会自动同步。'
      } else {
        cloudUnavailable.value = true
        cloudError.value = reason?.message ? `云端攻略读取失败：${reason.message}` : '云端攻略读取失败，请重试。'
      }
    } finally { if (seq === scopeSeq.value) cloudLoading.value = false }
  }

  /** 切换到另一份云端攻略；当前攻略未能同步时拒绝切换，避免本机缓存被覆盖。 */
  async function switchTo(id) {
    if (!cloud.value || id === currentId.value) return true
    if (cloudLoading.value || cloudMutating.value) return false
    const previousScope = scopeSeq.value
    if (!await flush() || previousScope !== scopeSeq.value || cloudMutating.value) return false
    const seq = ++scopeSeq.value
    cloudLoading.value = true
    try {
      const record = await getBattleDraft(userId.value, accountId.value, id)
      if (seq !== scopeSeq.value) return false
      await open(record, seq, null)
      return true
    } catch (reason) {
      if (seq === scopeSeq.value) cloudError.value = reason?.message ? `攻略打开失败：${reason.message}` : '攻略打开失败，请重试。'
      return false
    } finally { if (seq === scopeSeq.value) cloudLoading.value = false }
  }

  async function create(value = blank(draft.value)) {
    if (!cloud.value || cloudLoading.value || cloudMutating.value) return false
    if (drafts.value.length >= draftLimit.value) { cloudError.value = `每个账号最多 ${draftLimit.value} 份云端攻略，请先删除不需要的攻略。`; return false }
    const previousScope = scopeSeq.value
    if (!await flush() || previousScope !== scopeSeq.value || cloudMutating.value) return false
    const seq = ++scopeSeq.value
    cloudLoading.value = true
    try {
      const record = await createCloudDraft(userId.value, accountId.value, validateBattleDraft(value))
      if (seq !== scopeSeq.value) return false
      upsertSummary(record)
      await open(record, seq, null)
      return true
    } catch (reason) {
      if (seq === scopeSeq.value) cloudError.value = reason?.message || '新建云端攻略失败，请重试。'
      return false
    } finally { if (seq === scopeSeq.value) cloudLoading.value = false }
  }

  async function remove(id) {
    if (!cloud.value || cloudLoading.value || cloudMutating.value) return null
    const removingCurrent = id === currentId.value
    let seq = scopeSeq.value
    cloudMutating.value = true
    try {
      if (removingCurrent) {
        if (!conflict.value && (!await flush() || seq !== scopeSeq.value)) {
          if (seq === scopeSeq.value) cloudError.value ||= '请先同步当前攻略，再删除。'
          return null
        }
        clearTimeout(syncTimer)
        cloudLoading.value = true
      }
      const value = removingCurrent && (conflict.value || cloudPending())
        ? validateBattleDraft(draft.value)
        : validateBattleDraft((await getBattleDraft(userId.value, accountId.value, id)).draft)
      if (seq !== scopeSeq.value) return null
      await deleteBattleDraft(userId.value, accountId.value, id).catch(reason => { if (reason?.code !== 'battle_draft_not_found') throw reason })
      if (seq !== scopeSeq.value) return null
      drafts.value = drafts.value.filter(item => item.id !== id)
      if (removingCurrent) {
        seq = ++scopeSeq.value
        try { localStorage.removeItem(cacheKey.value) } catch { /* 缓存 id 已不在列表中，下次加载会忽略 */ }
        currentId.value = ''
        conflict.value = false
        const next = drafts.value[0]
        try {
          const record = next ? await getBattleDraft(userId.value, accountId.value, next.id) : await createCloudDraft(userId.value, accountId.value, validateBattleDraft(blank()))
          if (seq !== scopeSeq.value) return null
          upsertSummary(record)
          await open(record, seq, null)
        } catch {
          if (seq !== scopeSeq.value) return null
          apply(blank())
          cloudUnavailable.value = true
          cloudError.value = '已删除攻略，打开下一份攻略失败，请重试。'
        }
      }
      return { value, removingCurrent, seq }
    } catch (reason) {
      if (seq === scopeSeq.value) cloudError.value = reason?.message ? `删除失败：${reason.message}` : '删除失败，请重试。'
      return null
    } finally {
      if (seq === scopeSeq.value) {
        cloudMutating.value = false
        if (removingCurrent) {
          cloudLoading.value = false
          if (cloudPending() && !conflict.value && !discError.value) scheduleSync()
        }
      }
    }
  }

  async function restoreDeleted({ value, removingCurrent, seq }) {
    if (!cloud.value || seq !== scopeSeq.value || cloudLoading.value || cloudMutating.value) return false
    const exportHint = '可导出已删除的攻略文件。'
    cloudMutating.value = true
    try {
      if (drafts.value.length >= draftLimit.value) {
        cloudError.value = `撤销失败：当前账号的攻略已达 ${draftLimit.value} 份。${exportHint}`
        return false
      }
      if (removingCurrent) {
        if (!await flush() || seq !== scopeSeq.value || cloudPending()) {
          if (seq === scopeSeq.value) cloudError.value = `撤销失败：当前攻略尚未同步。${exportHint}`
          return false
        }
        cloudLoading.value = true
      }
      const record = await createCloudDraft(userId.value, accountId.value, value)
      if (seq !== scopeSeq.value) return false
      upsertSummary(record)
      if (removingCurrent) {
        await open(record, seq, null)
        cloudUnavailable.value = false
      }
      return true
    } catch (reason) {
      if (seq === scopeSeq.value) {
        const message = reason?.code === 'battle_draft_limit' ? '当前账号的攻略已达上限。' : '重新保存到云端失败。'
        cloudError.value = `撤销失败：${message}${exportHint}`
      }
      return false
    } finally {
      if (seq === scopeSeq.value) {
        cloudMutating.value = false
        if (removingCurrent) {
          cloudLoading.value = false
          if (cloudPending() && !conflict.value && !discError.value) scheduleSync()
        }
      }
    }
  }

  /** 处理同步冲突：keepLocal 用本机内容覆盖云端（云端已删除则另存为新攻略），否则载入云端版本。 */
  async function resolveConflict(keepLocal) {
    if (!conflict.value || cloudLoading.value || cloudMutating.value) return
    const seq = scopeSeq.value, id = currentId.value
    cloudMutating.value = true
    try {
      if (!missingCloudDraft.value) {
        let latest
        try { latest = await getBattleDraft(userId.value, accountId.value, id) } catch (reason) { if (reason?.code !== 'battle_draft_not_found') throw reason }
        if (seq !== scopeSeq.value) return
        if (latest) {
          const remoteText = JSON.stringify(validateBattleDraft(latest.draft))
          if (!keepLocal || remoteText === JSON.stringify(draft.value)) { await open(latest, seq, null); return }
          baseRevision = latest.revision; cloudSaved = remoteText; conflict.value = false; cloudError.value = ''
          await flush()
          return
        }
        markCloudDraftMissing()
        if (!keepLocal) return
      }
      if (!keepLocal) {
        const cached = readCache()
        if (cached?.id === id && JSON.stringify(cached.draft) === JSON.stringify(validateBattleDraft(draft.value))) {
          localStorage.removeItem(cacheKey.value)
        }
        await loadCloud()
        return
      }
      cloudLoading.value = true
      const uploaded = validateBattleDraft(draft.value)
      const record = await createCloudDraft(userId.value, accountId.value, uploaded)
      if (seq !== scopeSeq.value) return
      // 另一个标签页在上传期间可能保存了更新的本机草稿。
      const cached = readCache()
      if (cached?.pending && (cached.id !== id || JSON.stringify(cached.draft) !== JSON.stringify(uploaded))) {
        await loadCloud()
        return
      }
      upsertSummary(record)
      await open(record, seq, null)
    } catch (reason) {
      if (seq === scopeSeq.value) cloudError.value = reason?.message || '操作失败，请重试。'
    } finally {
      if (seq === scopeSeq.value) { cloudMutating.value = false; cloudLoading.value = false }
    }
  }

  // ---------- 本机模式（游客或无游戏账号） ----------
  function loadLocal() {
    ++scopeSeq.value
    resetCloud(); cloudLoading.value = false
    blocked.value = false; storageError.value = ''; status.value = ''
    let value = createBattleDraft()
    try {
      const raw = localStorage.getItem(localKey.value)
      if (raw) { value = decodeBattleDraft(raw); status.value = '已恢复本机攻略' }
    } catch {
      blocked.value = true
      storageError.value = '本机攻略无法读取，原存档未覆盖。可导入备份，或确认覆盖本机存档。'
    }
    apply(value)
  }

  watch(() => JSON.stringify([userId.value, accountId.value, cloud.value ? accountGame.value || '' : '']), () => {
    blocked.value = false; storageError.value = ''
    if (cloud.value) void loadCloud()
    else loadLocal()
  }, { immediate: true, flush: 'sync' })
  watch(draft, () => { if (!restoring) save() }, { deep: true, flush: 'sync' })
  function replace(value) { draft.value = value; revision.value++ }
  function overwrite() { blocked.value = false; return save() }
  function retryCloud() {
    if (!cloudMutating.value) return cloudUnavailable.value || degraded ? loadCloud() : flush()
  }
  onBeforeUnmount(() => { void flush(); disposed = true; clearTimeout(syncTimer); scopeSeq.value++ })
  return {
    draft, key, revision, dirty, status, saveError, discError, blocked, save, replace, overwrite,
    cloud, drafts, draftLimit, currentId, cloudLoading, cloudError, cloudUnavailable, conflict, missingCloudDraft, syncing,
    scopeSeq, cloudMutating, flush, switchTo, create, remove, restoreDeleted, resolveConflict, retryCloud,
  }
}

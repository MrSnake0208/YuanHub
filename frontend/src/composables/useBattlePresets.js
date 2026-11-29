import { computed, onMounted, onScopeDispose, ref, watch } from 'vue'
import { createBattlePreset, deleteBattlePreset, listBattlePresets, updateBattlePreset } from '../api/battlePresets.js'
import { BATTLE_DRAFT_MAX_BYTES, battleStorageScope, validateBattleOperator } from '../utils/battleDraft.js'
import { BATTLE_MAX_TEAM_SLOTS, battleDiscError } from '../utils/battleImages.js'
import { createUuid } from '../utils/createUuid.js'

const LIMIT = 50
const LIMIT_MESSAGE = `最多保存 ${LIMIT} 个练度方案，请先删除不需要的方案。`
const conflict = (message, code) => Object.assign(new Error(message), { status: 409, code })

function validatePreset({ name, game, members }) {
  name = typeof name === 'string' ? name.trim() : ''
  if (!name || name.length > 120) throw new Error('请填写 1–120 字的方案名称。')
  if (!['如鸢', '代号鸢'].includes(game)) throw new Error('方案游戏无效。')
  if (!Array.isArray(members) || !members.length || members.length > BATTLE_MAX_TEAM_SLOTS) throw new Error('每个方案须有 1–10 位密探。')
  const checked = members.map(value => {
    let member
    try { member = validateBattleOperator(value) } catch (reason) {
      throw new Error(reason.message.replace(/^(草稿|攻略)格式无效/, '方案格式无效'))
    }
    if (!member.name.trim()) throw new Error('密探名称不能为空。')
    const error = battleDiscError(member.discs)
    if (error) throw new Error(`${member.name}：${error}`)
    delete member.panelNote
    return member
  })
  const body = { name, game, members: checked }
  if (new TextEncoder().encode(JSON.stringify(body)).length > BATTLE_DRAFT_MAX_BYTES) throw new Error('方案不能超过 1 MB。')
  return body
}

function readRecord(value) {
  const { id, revision, updated_at } = value
  if (typeof id !== 'string' || !id || !Number.isSafeInteger(revision) || revision < 1 || typeof updated_at !== 'string' || !Number.isFinite(Date.parse(updated_at))) {
    throw new Error('方案记录格式无效。')
  }
  return { ...validatePreset(value), id, revision, updated_at }
}

export function useBattlePresets(userId, accountId) {
  const records = ref([]), loading = ref(false), writing = ref(false), error = ref(''), scope = ref(0)
  const cloud = computed(() => Boolean(userId.value && accountId.value))
  const key = computed(() => 'yh_battle_presets:v1:' + battleStorageScope(userId.value, accountId.value))
  const full = computed(() => records.value.length >= LIMIT)
  const busy = computed(() => loading.value || writing.value)
  const saveDisabledReason = computed(() => error.value || (full.value ? LIMIT_MESSAGE : ''))
  let read = 0

  function readLocal() {
    try {
      const raw = localStorage.getItem(key.value)
      return raw ? JSON.parse(raw).map(readRecord) : []
    } catch {
      throw new Error('无法读取本机练度方案，请检查浏览器存储后重试。')
    }
  }

  async function refresh() {
    const seq = ++read
    loading.value = true; error.value = ''
    try {
      const rows = cloud.value ? (await listBattlePresets(userId.value, accountId.value)).presets.map(readRecord) : readLocal()
      if (seq === read) records.value = rows
    } catch (reason) {
      if (seq === read) error.value = reason?.message || '读取练度方案失败，请重试。'
    } finally {
      if (seq === read) loading.value = false
    }
  }

  async function mutate(remote, local) {
    if (error.value) throw new Error(error.value)
    if (busy.value) throw new Error('正在处理练度方案，请稍后重试。')
    const origin = scope.value
    writing.value = true
    try {
      if (cloud.value) {
        const apply = await remote(userId.value, accountId.value)
        if (scope.value === origin) records.value = apply(records.value)
      } else {
        const write = () => {
          if (scope.value !== origin) return
          const rows = local(readLocal())
          try { localStorage.setItem(key.value, JSON.stringify(rows)) } catch {
            throw new Error('无法保存本机练度方案，请检查浏览器存储权限或剩余空间。')
          }
          records.value = rows
        }
        if (navigator.locks) await navigator.locks.request(key.value, write)
        else write()
      }
    } catch (reason) {
      if (scope.value === origin && [404, 409].includes(reason?.status)) await refresh()
      throw reason
    } finally {
      if (scope.value === origin) writing.value = false
    }
  }

  function save(value, previous) {
    const body = validatePreset(value)
    const upsert = (rows, record) => [record, ...rows.filter(item => item.id !== record.id)]
    return mutate(async (owner, account) => {
      const saved = readRecord(previous
        ? await updateBattlePreset(owner, account, previous.id, { ...body, revision: previous.revision })
        : await createBattlePreset(owner, account, body))
      return rows => upsert(rows, saved)
    }, rows => {
      if (previous && !rows.some(item => item.id === previous.id && item.revision === previous.revision)) throw conflict('方案已在其他标签页修改，请查看最新版本后重试。')
      if (rows.some(item => item.game === body.game && item.name === body.name && item.id !== previous?.id)) {
        throw conflict('已存在同名练度方案。', 'battle_preset_name_conflict')
      }
      if (!previous && rows.length >= LIMIT) throw conflict(LIMIT_MESSAGE)
      return upsert(rows, { ...body, id: previous?.id || createUuid(), revision: (previous?.revision || 0) + 1, updated_at: new Date().toISOString() })
    })
  }

  function remove(record) {
    const without = rows => rows.filter(item => item.id !== record.id)
    return mutate(async (owner, account) => {
      await deleteBattlePreset(owner, account, record.id)
      return without
    }, without)
  }

  function onStorage(event) {
    if (!cloud.value && (event.key === key.value || event.key === null)) void refresh()
  }
  watch(key, () => {
    scope.value++; records.value = []; writing.value = false
    void refresh()
  }, { immediate: true, flush: 'sync' })
  onMounted(() => window.addEventListener('storage', onStorage))
  onScopeDispose(() => { read++; scope.value++; window.removeEventListener('storage', onStorage) })
  return { records, loading, busy, error, scope, saveDisabledReason, refresh, save, remove }
}

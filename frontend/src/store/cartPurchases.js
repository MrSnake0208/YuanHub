import { computed, onScopeDispose, shallowRef, watch } from 'vue'
import { listLedgerPurchases, setLedgerPurchase } from '../api/ledger.js'

const storageKey = game => `yh_ledger_purchases_${game}`
const recordKey = (id, batch) => JSON.stringify([id, batch])

function indexRecords(rows) {
  if (!Array.isArray(rows)) throw new Error('已购记录格式不正确')
  const index = new Map()
  for (const row of rows) {
    if (!Number.isSafeInteger(row?.content_id) || row.content_id < 1 || typeof row.quota_key !== 'string' ||
        !Number.isInteger(row.purchased_qty) || row.purchased_qty < 1 || row.purchased_qty > 9999) {
      throw new Error('已购记录格式不正确')
    }
    const key = recordKey(row.content_id, row.quota_key)
    if (index.has(key)) throw new Error('已购记录重复')
    index.set(key, row)
  }
  return index
}

function readLocal(game) {
  return indexRecords(JSON.parse(localStorage.getItem(storageKey(game)) ?? '[]'))
}

export function useCartPurchases(scope) {
  const state = shallowRef(null)
  const pending = new Map()
  let generation = 0
  const status = computed(() => !scope.value ? 'unavailable'
    : state.value?.scope === scope.value ? state.value.status : 'loading')
  const inContext = (selected, token) => scope.value === selected && token === generation

  async function reload(display = false) {
    const selected = scope.value
    const token = ++generation
    if (!display || state.value?.scope !== selected) state.value = null
    if (!selected) return
    try {
      const write = pending.get(selected.key)
      if (write) await write.catch(() => {})
      if (!inContext(selected, token)) return
      const records = selected.userId ? indexRecords(await listLedgerPurchases(selected, display ? () => {
        if (inContext(selected, token)) void reload(true)
      } : undefined)) : readLocal(selected.game)
      if (inContext(selected, token)) state.value = { scope: selected, status: 'ready', records }
    } catch {
      if (inContext(selected, token)) state.value = { scope: selected, status: 'error' }
    }
  }

  function quantity(pkg) {
    if (status.value !== 'ready' && status.value !== 'saving') return null
    return state.value.records.get(recordKey(pkg.id, pkg.quotaBatch ?? ''))?.purchased_qty ?? 0
  }

  async function setQuantity(pkg, qty) {
    if (status.value !== 'ready') return false
    const current = state.value
    const selected = current.scope
    const token = generation
    const row = { content_id: pkg.id, quota_key: pkg.quotaBatch ?? '', purchased_qty: qty }
    const key = recordKey(row.content_id, row.quota_key)
    state.value = { ...current, status: 'saving' }
    if (!selected.userId) {
      try {
        const records = readLocal(selected.game)
        if (qty === 0) records.delete(key)
        else records.set(key, row)
        localStorage.setItem(storageKey(selected.game), JSON.stringify([...records.values()]))
        state.value = { ...current, records }
        return true
      } catch {
        state.value = current
        throw new Error('本机已购记录保存失败，请检查浏览器存储')
      }
    }

    const write = setLedgerPurchase(selected, row)
    pending.set(selected.key, write)
    try {
      const saved = await write
      if (!inContext(selected, token)) return false
      if (saved?.content_id !== row.content_id || saved.quota_key !== row.quota_key || saved.purchased_qty !== qty) {
        throw new Error('无法确认已购记录是否保存')
      }
      const records = new Map(current.records)
      if (qty === 0) records.delete(key)
      else records.set(key, saved)
      state.value = { ...current, records }
      return true
    } catch (error) {
      if (!inContext(selected, token)) return false
      state.value = current
      throw error
    } finally {
      pending.delete(selected.key)
    }
  }

  watch(scope, () => reload(true), { immediate: true })
  onScopeDispose(() => { generation++ })
  return { status, reload, quantity, setQuantity }
}

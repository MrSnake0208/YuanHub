import { onScopeDispose, watch } from 'vue'
import { listAccounts } from '../api/accounts.js'
import { useAccountListUpdates } from '../store/accountList.js'
import { activeAccount } from '../store/activeAccount.js'

export function useAccountList(state, identity, { onStart, onError }) {
  let alive = true, accountRead = 0

  async function loadAccounts() {
    if (!alive) return
    const owner = identity.value, version = ++accountRead
    onStart?.()
    if (!owner) return
    const current = () => alive && owner === identity.value && version === accountRead
    state.accountsLoading = true
    try {
      const accounts = await listAccounts(owner)
      if (!current()) return
      activeAccount.syncAccounts(accounts)
      state.accounts = accounts
      if (!accounts.some(item => item.id === activeAccount.id)) activeAccount.set(accounts[0]?.id || '')
    } catch (error) {
      if (current()) onError(error)
    } finally {
      if (current()) state.accountsLoading = false
    }
  }

  useAccountListUpdates(next => { state.accounts = next; activeAccount.syncAccounts(next) })
  watch(identity, () => {
    state.accounts = []
    state.accountsLoading = false
    loadAccounts()
  }, { flush: 'sync', immediate: true })
  onScopeDispose(() => { alive = false })
  return loadAccounts
}

const sortSelector = 'select#sort-filter'
const storagePrefix = 'yuanhub.star-detail-sort:'
const scopes = [
  ['plan-images', '.growth-grid-toolbar'],
  ['plan-table', '.growth-table-filters'],
  ['bag-images', '.bag-grid-filters'],
  ['bag-table', '.bag-table-filters'],
]

function sortScope(select) {
  return scopes.find(([, selector]) => select.closest(selector))?.[0]
}

function hasOption(select, value) {
  return [...select.options].some(option => option.value === value && !option.disabled)
}

export function observeStarDetailSort(root, syncSelect) {
  if (!root) return
  const choices = new Map()
  let activeScope
  let restoring = false
  let pendingSelect
  let rejectedSelect

  function readChoice(scope) {
    if (!choices.has(scope)) {
      try {
        choices.set(scope, localStorage.getItem(storagePrefix + scope))
      } catch {
        choices.set(scope, null)
      }
    }
    return choices.get(scope)
  }

  function restore() {
    const select = root.querySelector(sortSelector)
    const scope = select && !select.disabled ? sortScope(select) : undefined
    const enteringScope = scope !== activeScope
    activeScope = scope
    if (!scope || select === pendingSelect || select === rejectedSelect) return

    const saved = readChoice(scope)
    // The embed can temporarily reset sorting when its filters change.
    const choice = hasOption(select, saved) ? saved : enteringScope ? 'catalog' : null
    if (!hasOption(select, choice) || select.value === choice) return
    restoring = true
    try {
      select.value = choice
      select.dispatchEvent(new Event('change', { bubbles: true }))
      if (select.value !== choice) rejectedSelect = select
      else syncSelect?.(select)
    } finally {
      restoring = false
    }
  }

  function remember(event) {
    const select = event.target
    if (restoring || !select.matches?.(sortSelector) || select.disabled) return
    const scope = sortScope(select)
    const choice = select.value
    if (!scope || !hasOption(select, choice)) return

    // Wait for the embed to accept the change, including its editor and saving guards.
    pendingSelect = select
    queueMicrotask(() => {
      if (pendingSelect === select) pendingSelect = undefined
      if (select.value !== choice) return
      rejectedSelect = undefined
      choices.set(scope, choice)
      try {
        localStorage.setItem(storagePrefix + scope, choice)
      } catch {
        // The in-memory choice still applies while this page is open.
      }
    })
  }

  const observer = new MutationObserver(restore)
  observer.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['disabled'] })
  root.addEventListener('change', remember, true)
  restore()
  return {
    restore() {
      activeScope = undefined
      rejectedSelect = undefined
      restore()
    },
    disconnect() {
      observer.disconnect()
      root.removeEventListener('change', remember, true)
    },
  }
}

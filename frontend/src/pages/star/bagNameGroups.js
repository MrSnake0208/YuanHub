const summarySelector = '.bag-star-regions[data-bag-view="summary"]'
const groupSelector = '.bag-star-region > .bag-name-group'
const headingButtonClass = 'bag-name-group-toggle'
const bulkButtonClass = 'bag-name-toggle-all'

export function observeBagNameGroups(root, closeBagEditor) {
  if (!root) return
  const collapsed = new Set()
  function groupKey(rows, group) {
    const kind = group.parentElement.dataset.bagKind
    const name = group.firstElementChild.firstChild.textContent.trim()
    return `${rows.id}:${kind}:${name}`
  }

  function bulkGroups(rows, groups) {
    if (rows.id !== 'plan-rows') return groups
    const kind = rows.parentElement.dataset.activeKind
    return groups.filter(group => group.parentElement.dataset.bagKind === kind)
  }

  function sync() {
    const rows = root.querySelector(summarySelector)
    if (!rows) return
    const actions = rows.parentElement.querySelector('.bag-inventory-actions')
    const selecting = !actions || actions.classList.contains('is-selecting')
    const groups = [...rows.querySelectorAll(groupSelector)]
    groups.forEach((group, index) => {
      const heading = group.firstElementChild
      const grid = group.querySelector('.bag-card-grid')
      const folded = !selecting && collapsed.has(groupKey(rows, group))
      let button = heading.querySelector(`.${headingButtonClass}`)
      if (!button && !selecting) {
        button = document.createElement('button')
        button.type = 'button'
        button.className = headingButtonClass
        heading.append(button)
      }
      grid.hidden = folded
      if (button) {
        grid.id = `${rows.id}-name-items-${index}`
        button.hidden = selecting
        button.setAttribute('aria-expanded', String(!folded))
        button.setAttribute('aria-controls', grid.id)
        button.setAttribute('aria-label', heading.textContent.trim())
      }
    })

    if (selecting) return
    let bulk = actions.querySelector(`.${bulkButtonClass}`)
    if (!bulk) {
      bulk = document.createElement('button')
      bulk.type = 'button'
      bulk.className = `button button-secondary bag-group-toggle ${bulkButtonClass}`
      bulk.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polyline/></svg><span></span>'
      actions.prepend(bulk)
    }
    const scope = bulkGroups(rows, groups)
    const expand = scope.some(group => collapsed.has(groupKey(rows, group)))
    const label = expand ? '全部展开' : '全部折叠'
    bulk.disabled = !scope.length
    bulk.setAttribute('aria-label', label)
    bulk.title = label
    const text = bulk.querySelector('span')
    if (text.textContent !== label) text.textContent = label
    bulk.querySelector('polyline').setAttribute('points', expand ? '6 9 12 15 18 9' : '6 15 12 9 18 15')
  }

  function toggle(rows, groups) {
    const keys = groups.map(group => groupKey(rows, group))
    const expand = keys.some(key => collapsed.has(key))
    if (!expand && groups.some(group => group.querySelector('.bag-stone.is-selected')) && closeBagEditor?.() === false) return
    for (const key of keys) {
      if (expand) collapsed.delete(key)
      else collapsed.add(key)
    }
    sync()
  }

  function onClick(event) {
    const target = event.target
    const rows = root.querySelector(summarySelector)
    if (!rows || !(target instanceof Element) || event.defaultPrevented) return
    if (rows.parentElement.querySelector('.bag-inventory-actions.is-selecting')) return
    if (target.closest(`.${bulkButtonClass}`)) {
      toggle(rows, bulkGroups(rows, [...rows.querySelectorAll(groupSelector)]))
      return
    }
    const group = target.closest(groupSelector)
    if (!group || !rows.contains(group)) return
    if (!target.closest(`.${headingButtonClass}`)) {
      if (target.closest('button, input, label, a')) return
      if (target.closest('.bag-stone-disc')) {
        if (rows.id === 'current-rows') {
          const card = target.closest('.bag-stone')
          if (!card?.classList.contains('is-long-pressed')) card?.querySelector('[data-bag-edit]')?.click()
        }
        return
      }
    }
    toggle(rows, [group])
  }

  const observer = new MutationObserver(sync)
  observer.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['data-active-kind', 'data-bag-view'] })
  root.addEventListener('click', onClick)
  sync()
  return {
    reset() { collapsed.clear(); sync() },
    disconnect() { observer.disconnect(); root.removeEventListener('click', onClick) },
  }
}

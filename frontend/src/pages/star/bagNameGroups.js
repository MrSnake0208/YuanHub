const summarySelector = '#current-rows[data-bag-view="summary"]'
const groupSelector = '.bag-star-region > .bag-name-group'
const headingButtonClass = 'bag-name-group-toggle'
const bulkButtonClass = 'bag-name-toggle-all'

export function observeBagNameGroups(root, closeBagEditor) {
  if (!root) return
  const collapsed = new Set()
  function groupKey(group) {
    const kind = group.parentElement.dataset.bagKind
    const name = group.firstElementChild.firstChild.textContent.trim()
    return `${kind}:${name}`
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
      const folded = !selecting && collapsed.has(groupKey(group))
      let button = heading.querySelector(`.${headingButtonClass}`)
      if (!button && !selecting) {
        button = document.createElement('button')
        button.type = 'button'
        button.className = headingButtonClass
        heading.append(button)
      }
      grid.hidden = folded
      if (button) {
        grid.id = `bag-name-items-${index}`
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
    const expand = groups.some(group => collapsed.has(groupKey(group)))
    const label = expand ? '全部展开' : '全部折叠'
    bulk.disabled = !groups.length
    bulk.setAttribute('aria-label', label)
    bulk.title = label
    const text = bulk.querySelector('span')
    if (text.textContent !== label) text.textContent = label
    bulk.querySelector('polyline').setAttribute('points', expand ? '6 9 12 15 18 9' : '6 15 12 9 18 15')
  }

  function toggle(groups) {
    const expand = groups.some(group => collapsed.has(groupKey(group)))
    if (!expand && groups.some(group => group.querySelector('.bag-stone.is-selected')) && !closeBagEditor()) return
    for (const group of groups) {
      if (expand) collapsed.delete(groupKey(group))
      else collapsed.add(groupKey(group))
    }
    sync()
  }

  function onClick(event) {
    const target = event.target
    const rows = root.querySelector(summarySelector)
    if (!rows || !(target instanceof Element) || event.defaultPrevented) return
    if (rows.parentElement.querySelector('.bag-inventory-actions.is-selecting')) return
    if (target.closest(`.${bulkButtonClass}`)) {
      toggle([...rows.querySelectorAll(groupSelector)])
      return
    }
    const group = target.closest(groupSelector)
    if (!group || !rows.contains(group)) return
    if (!target.closest(`.${headingButtonClass}`)) {
      if (target.closest('button, input, label, a')) return
      if (target.closest('.bag-stone-disc')) {
        const card = target.closest('.bag-stone')
        if (!card?.classList.contains('is-long-pressed')) card?.querySelector('[data-bag-edit]')?.click()
        return
      }
    }
    toggle([group])
  }

  const observer = new MutationObserver(sync)
  observer.observe(root, { childList: true, subtree: true })
  root.addEventListener('click', onClick)
  sync()
  return {
    reset() { collapsed.clear(); sync() },
    disconnect() { observer.disconnect(); root.removeEventListener('click', onClick) },
  }
}

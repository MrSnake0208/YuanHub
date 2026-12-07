const filterName = '仅看计划'
const compactFilterName = '仅计划'

export function observeGrowthPlanFilter(root) {
  if (!root) return

  function sync() {
    const label = root.querySelector('.growth-filter-view-row .pending-only-toggle')
    if (!label || label.querySelector('.pending-only-label')) return
    const checkbox = label.querySelector('#pending-only')
    const originalText = [...label.childNodes].find(node => node.nodeType === 3 && node.textContent.trim())
    if (!checkbox || !originalText) return

    const full = document.createElement('span')
    full.className = 'pending-only-label'
    full.textContent = filterName
    const compact = document.createElement('span')
    compact.className = 'pending-only-compact'
    compact.textContent = compactFilterName
    compact.setAttribute('aria-hidden', 'true')
    checkbox.setAttribute('aria-label', filterName)
    originalText.replaceWith(full, compact)
  }

  const observer = new MutationObserver(sync)
  observer.observe(root, { childList: true, subtree: true })
  sync()
  return observer
}

const dismissalKey = 'yuanhub:browser-compat:dismissed:v1'
let dismissed

export function getBrowserCompatReport() {
  if (typeof window !== 'undefined') {
    if (import.meta.env?.DEV && new URLSearchParams(window.location.search).get('compat_preview') === 'degraded') {
      return { level: 'degraded', missing: ['preview'], fingerprint: 'preview' }
    }
    if (window.__YUANHUB_BROWSER_COMPAT__) return window.__YUANHUB_BROWSER_COMPAT__
  }
  return { level: 'ok', missing: [], fingerprint: '' }
}

export function isLikelyCompatError(error) {
  const message = String(error?.message ?? error)
  if (error?.status > 0 || error?.code === 'REQUEST_TIMEOUT' || error?.name === 'AbortError' ||
      /Failed to fetch|NetworkError|Load failed|Network request failed/i.test(message)) return false
  return /is not a function|is not defined|structuredClone|hasOwn|findLast|showModal|SyntaxError/i.test(message) ||
    error?.name === 'SyntaxError' ||
    (getBrowserCompatReport().level !== 'ok' && ['TypeError', 'ReferenceError'].includes(error?.name))
}

export function isCompatDismissed(fingerprint) {
  if (dismissed) return dismissed === fingerprint
  for (const storage of ['localStorage', 'sessionStorage']) {
    try {
      if (window[storage].getItem(dismissalKey) === fingerprint) return true
    } catch { /* 继续尝试可用存储。 */ }
  }
  return false
}

export function dismissCompat(fingerprint) {
  dismissed = fingerprint
  for (const storage of ['localStorage', 'sessionStorage']) {
    try {
      window[storage].setItem(dismissalKey, fingerprint)
      return
    } catch { /* 均不可用时只在当前页面记住。 */ }
  }
}

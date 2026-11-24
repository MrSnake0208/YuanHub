import { resolveOperatorPortrait } from './operatorPortrait.js'

const PORTRAIT_TIMEOUT_MS = 8000

async function loadPortrait(src, signal) {
  const image = new Image()
  if (typeof image.decode !== 'function') return ''

  const request = new AbortController()
  let cancel
  const cancelled = new Promise(resolve => {
    cancel = () => {
      request.abort()
      resolve()
    }
  })
  signal.addEventListener('abort', cancel, { once: true })
  const timer = setTimeout(cancel, PORTRAIT_TIMEOUT_MS)
  let url = ''
  let ready = false
  try {
    const fetchAndDecode = async () => {
      const response = await fetch(src, { mode: 'cors', credentials: 'omit', signal: request.signal })
      if (!response.ok) return
      const blob = await response.blob()
      if (request.signal.aborted || !blob.type.startsWith('image/')) return
      url = URL.createObjectURL(blob)
      image.src = url
      await image.decode()
    }
    await Promise.race([fetchAndDecode(), cancelled])
    ready = Boolean(url) && !request.signal.aborted
    return ready ? url : ''
  } catch {
    return ''
  } finally {
    clearTimeout(timer)
    signal.removeEventListener('abort', cancel)
    image.removeAttribute('src')
    if (url && !ready) URL.revokeObjectURL(url)
  }
}

export async function preloadBattlePortraits(operators, catalog, urls, signal) {
  const ids = new Set(operators.map(operator => operator.id).filter(Boolean))
  await Promise.all(Array.from(ids, async id => {
    const entry = catalog.find(item => item.id === id)
    let previousSrc
    for (const candidate of [entry, undefined]) {
      if (signal.aborted) return
      let src
      try { src = resolveOperatorPortrait(id, candidate) }
      catch { continue }
      if (!src || src === previousSrc) continue
      previousSrc = src
      const url = await loadPortrait(src, signal)
      if (!url) continue
      if (signal.aborted) URL.revokeObjectURL(url)
      else urls.set(id, url)
      return
    }
  }))
}

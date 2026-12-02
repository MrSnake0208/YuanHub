const EMBED_MODULE_URL = '/yuanstar-embed/yuanstar-embed.js'
const EMBED_STYLESHEET_URL = '/yuanstar-embed/yuanstar-embed.css'
const EMBED_STYLESHEET_ID = 'yuanstar-embed-styles'
let loadingStylesheet

async function resolveEmbedResources() {
  if (import.meta.env.DEV) {
    const requested = new URLSearchParams(location.search).get('star_bag_preview')
    const preview = requested === '1' ? 'p3b-ui-preview' : 'star-sharing-preview'
    const base = `/.ux/audits/${preview}/`
    const pathFor = (file, hash) => `${base}${file}?v=${hash}`
    try {
      const response = await fetch(base + 'preview-manifest.json', { cache: 'no-store' })
      if (response.ok && response.headers.get('content-type')?.includes('application/json')) {
        const { kind, artifacts } = await response.json()
        const js = artifacts?.['yuanstar-embed.js']
        const css = artifacts?.['yuanstar-embed.css']
        if (kind === 'development-review-only' && /^[a-f0-9]{64}$/.test(js) && /^[a-f0-9]{64}$/.test(css)) {
          return { module: pathFor('yuanstar-embed.js', js), stylesheet: pathFor('yuanstar-embed.css', css) }
        }
      }
    } catch {
      // Dev checkouts may have no locally staged artifacts.
    }
    if (requested === '1' || requested === 'sharing') throw new Error('星石背包预览产物未就绪。')
  }
  return { module: EMBED_MODULE_URL, stylesheet: EMBED_STYLESHEET_URL }
}

function loadStylesheet(href) {
  const current = document.getElementById(EMBED_STYLESHEET_ID)
  if (current?.getAttribute('href') === href) return loadingStylesheet
  current?.remove()
  loadingStylesheet = new Promise((resolve, reject) => {
    const link = document.createElement('link')
    link.id = EMBED_STYLESHEET_ID
    link.rel = 'stylesheet'
    link.href = href
    link.addEventListener('load', resolve, { once: true })
    link.addEventListener('error', () => {
      link.remove()
      reject(new Error('YuanStar 样式资源加载失败。'))
    }, { once: true })
    document.head.append(link)
  })
  return loadingStylesheet
}

export async function loadEmbedModule() {
  const resources = await resolveEmbedResources()
  // An absolute URL avoids the Vite dev import query that bypasses public file serving.
  const moduleUrl = new URL(resources.module, location.origin).href
  const [product] = await Promise.all([
    import(/* @vite-ignore */ moduleUrl),
    loadStylesheet(resources.stylesheet),
  ])
  return product
}

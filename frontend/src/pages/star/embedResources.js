import embedManifest from '../../../docs/yuanstar-embed-manifest.json'

function versionedEmbedResources(base, artifacts) {
  return {
    module: `${base}yuanstar-embed.js?v=${artifacts['yuanstar-embed.js']}`,
    stylesheet: `${base}yuanstar-embed.css?v=${artifacts['yuanstar-embed.css']}`,
  }
}
const EMBED_STYLESHEET_ID = 'yuanstar-embed-styles'
let loadingStylesheet

async function resolveEmbedResources() {
  const requested = import.meta.env.DEV
    ? new URLSearchParams(location.search).get('star_bag_preview')
    : null
  if (requested === '1' || requested === 'sharing') {
    const preview = requested === '1' ? 'p3b-ui-preview' : 'star-sharing-preview'
    const base = `/.ux/audits/${preview}/`
    try {
      const response = await fetch(base + 'preview-manifest.json', { cache: 'no-store' })
      if (response.ok && response.headers.get('content-type')?.includes('application/json')) {
        const { kind, artifacts } = await response.json()
        const js = artifacts?.['yuanstar-embed.js']
        const css = artifacts?.['yuanstar-embed.css']
        if (kind === 'development-review-only' && /^[a-f0-9]{64}$/.test(js) && /^[a-f0-9]{64}$/.test(css)) {
          return versionedEmbedResources(base, artifacts)
        }
      }
    } catch {
      // Dev checkouts may have no locally staged artifacts.
    }
    throw new Error('星石背包预览产物未就绪。')
  }
  return versionedEmbedResources('/yuanstar-embed/', embedManifest)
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

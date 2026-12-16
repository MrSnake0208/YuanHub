import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

// This is separate from the instance feature profile used by existing builds.
function fields(value, allowed) {
  if (!value || typeof value !== 'object' || Array.isArray(value) ||
      Object.keys(value).some(key => !allowed.includes(key))) {
    throw new Error('Invalid YUANHUB_SITE_CONFIG fields')
  }
}

function origin(value, expected, name) {
  if (typeof value !== 'string' || !/^https:\/\/[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+$/.test(value) ||
      new URL(value).origin !== value || value !== expected) {
    throw new Error('Site configuration does not match ' + name)
  }
}

function label(value, key) {
  if (typeof value !== 'string' || value.length > 64 || !value || value !== value.trim() ||
      /[<>&"'%\x00-\x1f\x7f]/.test(value)) throw new Error('Invalid site ' + key)
}

export function resolveSiteConfig(env) {
  const raw = env.YUANHUB_SITE_CONFIG
  if (raw === undefined || raw === '') return null
  let input
  try { input = JSON.parse(raw) } catch { throw new Error('Invalid YUANHUB_SITE_CONFIG JSON') }
  fields(input, ['origin', 'apiOrigin', 'name', 'brand', 'icp', 'police'])
  const { origin: web, apiOrigin, name, brand, icp, police } = input
  origin(web, env.YUANHUB_FRONTEND_URL?.replace(/\/$/, ''), 'YUANHUB_FRONTEND_URL')
  origin(apiOrigin, env.VITE_API_BASE, 'VITE_API_BASE')
  label(name, 'name')
  label(brand, 'brand')
  if (typeof icp !== 'string' || !/^[\u4e00-\u9fff]{1,5}ICP备[0-9]{6,12}号-[1-9][0-9]*$/.test(icp)) {
    throw new Error('Expected the full website ICP number, including its site suffix')
  }
  const site = { origin: web, apiOrigin, name, title: brand + ' ｜ ' + name, icp, icpUrl: 'https://beian.miit.gov.cn/' }
  if (police !== undefined) {
    fields(police, ['number', 'url'])
    const match = typeof police.number === 'string' && /^[\u4e00-\u9fff]{1,6}公网安备 ?([0-9]{14}) ?号$/.exec(police.number)
    if (!match || ![
      'https://beian.mps.gov.cn/#/query/webSearch?code=' + match[1],
      'https://www.beian.gov.cn/portal/registerSystemInfo?recordcode=' + match[1]
    ].includes(police.url)) throw new Error('Expected a matching public security filing number and official URL')
    const icon = readFileSync(new URL('../public/icons/police-beian.png', import.meta.url))
    if (icon.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a') throw new Error('Expected the official filing icon in PNG format')
    site.police = { number: police.number, url: police.url, icon: '/icons/police-beian.png' }
  }
  // Shared with release_gate.py. Reusing a prepared bundle requires the exact reviewed input.
  const revision = createHash('sha256').update(raw).digest('hex')
  return { site, revision }
}

// The HTML title must be present before Vue starts, including for non-JavaScript clients.
export function siteHtml(site) {
  // All text and destinations are validated above. Do not accept HTML snippets from configuration.
  const link = (url, label) => '<a href="' + url + '" rel="noreferrer noopener" target="_blank">' + label + '</a>'
  const police = site.police
    ? link(site.police.url, '<img src="' + site.police.icon + '" width="18" height="18" alt=""> ' + site.police.number)
    : ''
  const fallback = '<noscript><style>#startup-splash{display:none}</style>' +
    '<footer style="text-align:center;line-height:2"><p>' + site.name + ' · 请启用 JavaScript 使用本站工具</p>' +
    link(site.icpUrl, site.icp) + (police ? '<br>' + police : '') + '</footer></noscript>'
  return {
    name: 'yuanhub-site-identity',
    transformIndexHtml(html) {
      const title = /<title>[^<]*<\/title>/
      const apple = /<meta name="apple-mobile-web-app-title" content="[^"]*">/
      if (!title.test(html) || !apple.test(html)) throw new Error('Expected the site title and app name in index.html')
      return html.replace(title, () => '<title>' + site.title + '</title>')
        .replace(apple, () => '<meta name="apple-mobile-web-app-title" content="' + site.name + '">')
        .replace('</body>', () => fallback + '</body>')
    }
  }
}

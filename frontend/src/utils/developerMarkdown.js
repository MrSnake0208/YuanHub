import { developerDocuments, developerFiles, developerPageLinks } from '../data/developerManifest.js'
import { markdownAnchorHash, parseMarkdownDocument } from './markdownDocument.js'

export { headingSlug, markdownText } from './markdownDocument.js'

export function parseDeveloperMarkdown(markdown) {
  return parseMarkdownDocument(markdown, { hideCoverTitle: true })
}

export function resolveDeveloperLink(href, source, assetUrl) {
  const value = String(href || '').replace(/&amp;/g, '&').trim()
  if (!value || /[\u0000-\u001f\u007f\\]/u.test(value) || value.startsWith('//')) return null
  if (value.startsWith('#')) return { href: markdownAnchorHash(value), internal: true }
  let url
  try { url = new URL(value, `https://docs.invalid/${source}`) } catch { return null }
  if (/^https?:\/\//i.test(value)) {
    return { href: url.href, external: true }
  }
  if (url.origin !== 'https://docs.invalid' || url.search) return null
  let path
  try { path = decodeURIComponent(url.pathname) } catch { return null }
  const doc = developerDocuments.find(entry => '/' + entry.source === path || entry.path === path)
  if (doc) return { href: doc.path + markdownAnchorHash(url.hash), internal: true }
  if (developerPageLinks.includes(path)) return { href: path + url.hash, internal: true }
  const file = path.slice(1)
  if (developerFiles.includes(file)) return { href: assetUrl(file), download: file.split('/').pop() }
  return null
}

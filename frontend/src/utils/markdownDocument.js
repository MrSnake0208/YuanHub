import { Lexer } from 'marked'

export function headingSlug(text) {
  return String(text).toLowerCase().replace(/[^\p{L}\p{N}_\s-]/gu, '').trim().replace(/\s+/g, '-') || 'section'
}

export function markdownText(tokens) {
  return tokens.map(token => token.tokens ? markdownText(token.tokens) : token.text || '').join('')
}

export function parseMarkdownDocument(markdown, { hideCoverTitle = false } = {}) {
  const tokens = Lexer.lex(markdown, { gfm: true })
  const headings = []
  const used = new Map()
  for (const token of tokens) {
    if (token.type !== 'heading') continue
    const title = markdownText(token.tokens)
    const slug = headingSlug(title)
    const count = used.get(slug) || 0
    used.set(slug, count + 1)
    token.id = `doc-${slug}${count ? '-' + count : ''}`
    if (token.depth >= 2 && token.depth <= 3) headings.push({ id: token.id, title, depth: token.depth })
  }
  // The shared page header already provides the document's h1.
  if (hideCoverTitle && tokens[0]?.type === 'heading' && tokens[0].depth === 1) tokens[0].coverTitle = true
  return { tokens, headings }
}

export function markdownAnchorHash(hash) {
  if (!hash) return ''
  try {
    const value = decodeURIComponent(hash.slice(1))
    return '#' + encodeURIComponent(value.startsWith('doc-') ? value : 'doc-' + headingSlug(value))
  } catch {
    return ''
  }
}

const imageDimensions = /(?:^|\s)#(\d+)px\s+#(\d+)px\s*$/i

export function markdownImageAlt(value) {
  const text = String(value || '')
  const match = imageDimensions.exec(text)
  if (!match) return { alt: text }
  const width = Number(match[1])
  const height = Number(match[2])
  const alt = text.slice(0, match.index).trim()
  return width > 0 && height > 0 && width <= 4096 && height <= 4096 ? { alt, width, height } : { alt }
}

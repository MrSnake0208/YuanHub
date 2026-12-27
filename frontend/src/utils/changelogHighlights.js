export function changelogHighlights(body, title = '') {
  const lines = []
  const bullets = []
  const marker = /^(?:(?:[-•·]|\d+\.)\s+)+/
  const normalize = text => String(text || '').replace(/\s+/g, ' ').trim()
  const seen = new Set([normalize(title)])
  function visit(node) {
    if (!node || bullets.length >= 3) return
    if (node.type === 'paragraph') {
      const paragraph = (node.content || []).map(child => child.type === 'hardBreak' ? '\n' : child.text || '').join('')
      const parts = paragraph.split('\n')
      const hasList = parts.some(line => marker.test(line.trimStart()))
      for (const line of hasList ? parts : [paragraph]) {
        const raw = normalize(line)
        const text = raw.replace(marker, '')
        if (!text || seen.has(text)) continue
        if (lines.length === 3 && text === raw) continue
        seen.add(text)
        if (lines.length < 3) lines.push(text)
        if (text !== raw) bullets.push(text)
        if (bullets.length === 3) break
      }
    } else if (Array.isArray(node.content)) node.content.forEach(visit)
  }
  visit(body)
  return bullets.length === 3 ? bullets : lines
}

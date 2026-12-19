export function changelogHighlights(body, title = '') {
  const lines = []
  const normalize = text => String(text || '').replace(/\s+/g, ' ').trim()
  const seen = new Set([normalize(title)])
  function visit(node) {
    if (!node || lines.length >= 3) return
    if (node.type === 'paragraph') {
      const text = normalize((node.content || []).map(child => child.type === 'hardBreak' ? ' ' : child.text || '').join(''))
      if (text && !seen.has(text)) { seen.add(text); lines.push(text) }
    } else if (Array.isArray(node.content)) node.content.forEach(visit)
  }
  visit(body)
  return lines
}

import { parseMarkdownDocument } from '@/utils/markdownDocument.js'

// 与 backend/src/main/kotlin/com/lhs/share/hub/service/help/HelpMarkdown.kt 的 qqUnsupportedBlocks 同步。
const QQ_UNSUPPORTED_BLOCKS = {
  code: '代码块',
  html: '原始 HTML'
}

const lineBreaks = text => text.split('\n').length - 1

export function qqIssueLines({ startLine, endLine }) {
  return startLine === endLine ? `第 ${startLine} 行` : `第 ${startLine}–${endLine} 行`
}

export function inspectQqMarkdown(markdown) {
  const source = markdown.replace(/\r\n?/g, '\n')
  const { tokens } = parseMarkdownDocument(source)
  const byToken = new Map()
  const byLocation = new Map()

  function visit(children, text, firstLine) {
    let line = firstLine
    let cursor = 0
    for (const token of children) {
      if (token.type === 'checkbox') continue
      // Marked 提供 raw，没有源码坐标。沿当前位置正向匹配，跳过未生成 token 的引用定义等内容。
      const offset = text.indexOf(token.raw, cursor)
      if (offset >= 0) {
        line += lineBreaks(text.slice(cursor, offset))
        cursor = offset
      }
      const raw = token.raw
      const label = QQ_UNSUPPORTED_BLOCKS[token.type]
      if (label) {
        const startLine = line
        const endLine = line + lineBreaks(raw.trimEnd())
        const key = `${token.type}:${startLine}:${endLine}`
        if (!byLocation.has(key)) byLocation.set(key, { key, token, label, startLine, endLine })
        byToken.set(token, byLocation.get(key))
      }
      if (token.type === 'list') {
        visit(token.items, raw, line)
      } else if (token.type === 'table') {
        for (const cell of token.header) visit(cell.tokens, cell.text, line)
        token.rows.forEach((row, index) => {
          for (const cell of row) visit(cell.tokens, cell.text, line + index + 2)
        })
      } else if (token.tokens?.length) {
        // 引用与列表项的 text 已剥除容器标记，保留正文的相对行号。
        const inner = token.text ?? raw
        const innerStart = raw.indexOf(inner)
        visit(token.tokens, inner, line + lineBreaks(raw.slice(0, Math.max(0, innerStart))))
      }
      line += lineBreaks(raw)
      cursor += raw.length
    }
  }

  visit(tokens, source, 1)
  return { tokens, byToken, issues: [...byLocation.values()] }
}

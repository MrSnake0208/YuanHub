const codePattern = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/
export const isShareCode = code => typeof code === 'string' && codePattern.test(code)
export const isShareVersion = value => typeof value === 'string' && /^"[\w-]{43}\.[\w-]{43}"$/.test(value)

// 原串精确匹配。URL 规范化会吞掉反斜线、相对路径、显式端口等不应接受的输入。
export function parseShareLink(input, fallbackView = 'operator') {
  const value = String(input || '').trim()
  if (isShareCode(value)) return { token: value, view: fallbackView === 'star' ? 'star' : 'operator' }
  const origin = globalThis.location?.origin
  // The prior host is used only to recognise pasted links. No API calls or credentials go there.
  const previous = import.meta.env?.VITE_LEGACY_SHARE_ORIGIN
  const trusted = [origin, previous].find(site => site && site !== 'null' && value.startsWith(site + '/'))
  const path = trusted ? value.slice(trusted.length) : value
  const match = /^\/(operator|star)\/share(?:#code=([^/?#]+)|\/([^/?#]+)(\?view=star)?)$/.exec(path)
  if (!match || (match[4] && match[1] !== 'operator')) return null
  const token = match[2] || match[3]
  return isShareCode(token) ? { token, view: match[4] ? 'star' : match[1] } : null
}

export const shareRoute = ({ view }) => ({ name: view === 'star' ? 'star-share' : 'operator-share' })
export const sharePath = (token, view = 'operator') => isShareCode(token)
  ? '/' + (view === 'star' ? 'star' : 'operator') + '/share#code=' + token : ''

export function cleanSharePath(path) {
  const route = /^\/(operator|star)\/share(?:[/?#]|$)/i.exec(path)
  if (!route) return ''
  return '/' + (parseShareLink(path)?.view || route[1].toLowerCase()) + '/share'
}

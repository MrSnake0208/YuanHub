import { createTimeoutSignal } from './requestTimeout.js'

const cacheKey = 'yuanhub:site-notice:cache'
let startupRequest

function hasText(value) {
  return typeof value === 'string' && value.trim().length > 0
}

function parseTime(value) {
  if (typeof value !== 'string') return NaN
  const match = /^(\d{4}-\d{2}-\d{2})T(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d(?:\.\d+)?)?(?:Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)?$/.exec(value)
  if (!match) return NaN
  // Date.parse 会把 2 月 30 日等越界日期自动进位。
  const date = new Date(match[1])
  if (!Number.isFinite(date.getTime()) || date.toISOString().slice(0, 10) !== match[1]) return NaN
  return Date.parse(value)
}

function safeLink({ label, href }) {
  if (/[\s\\\u0000-\u001f\u007f]/.test(href)) return null
  if (/^\/(?!\/)/.test(href)) return { label, href, external: false }
  if (!/^https:\/\/[^/]/i.test(href)) return null
  try {
    return { label, href: new URL(href).href, external: true }
  } catch {
    return null
  }
}

export function parseSiteNotice(value) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  const { id, text, shortText = text, tone = 'info', dismissible = true, link, startsAt, endsAt } = value
  if (!hasText(id) || !hasText(text) || !hasText(shortText)) return null
  if (!['info', 'warning'].includes(tone) || typeof dismissible !== 'boolean') return null
  if (link !== undefined && (!hasText(link?.label) || !hasText(link?.href))) return null

  const start = startsAt === undefined ? -Infinity : parseTime(startsAt)
  const end = endsAt === undefined ? Infinity : parseTime(endsAt)
  if (!(start < end)) return null
  return { id, text, shortText, tone, dismissible, link: link ? safeLink(link) : null, start, end }
}

export function readCachedSiteNotice() {
  try { return parseSiteNotice(JSON.parse(localStorage.getItem(cacheKey))) } catch { return null }
}

export function preloadSiteNotice() {
  startupRequest = fetchSiteNotice()
}

export function loadSiteNotice() {
  const request = startupRequest ?? fetchSiteNotice()
  startupRequest = undefined
  return request
}

// null 表示已确认没有有效公告，undefined 表示请求失败，沿用上次结果。
async function fetchSiteNotice() {
  const timeout = createTimeoutSignal(5000)
  let raw
  try {
    const response = await fetch('/site-notice.json', {
      cache: 'no-store', credentials: 'omit', signal: timeout.signal
    })
    if (response.ok) raw = await response.json()
    else if (response.status !== 404) return
  } catch (error) {
    if (!(error instanceof SyntaxError)) return
  } finally {
    timeout.cancel()
  }
  const notice = parseSiteNotice(raw)
  try {
    if (notice) localStorage.setItem(cacheKey, JSON.stringify(raw))
    else localStorage.removeItem(cacheKey)
  } catch { /* 存储不可用时仍使用本次结果。 */ }
  return notice
}

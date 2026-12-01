import { API_BASE } from '@/api/request.js'

const mediaPath = /^\/media\/med_[a-f0-9]{16}\.(?:jpe?g|png|webp)$/i
const publicImagePath = /^\/public\/(?:[a-z0-9_-]+\/)*[a-z0-9_.-]+\.(?:jpe?g|png|webp)$/i
const productionMediaOrigins = ['https://hub.maayuan.fun:16666', 'https://api-hub.maayuan.com']

export function resolveHelpImage(href) {
  const value = String(href || '').trim()
  if (!value || /[\u0000-\u001f\u007f\\]/u.test(value) || value.startsWith('//')) return null
  try {
    const origin = window.location.origin
    const apiOrigin = new URL(API_BASE || origin, origin).origin
    const url = new URL(value, origin)
    if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) return null
    if (url.origin === origin && publicImagePath.test(url.pathname)) return url.pathname.slice('/public'.length)
    if (!mediaPath.test(url.pathname)) return null
    const loopback = ['127.0.0.1', 'localhost', '[::1]']
    if (loopback.includes(url.hostname)) {
      if (loopback.includes(window.location.hostname)) return url.href
      // 远程设备通过前端开发代理读取本机后端的媒体。
      if (import.meta.env.DEV) return origin + url.pathname
    }
    if ([origin, apiOrigin, ...productionMediaOrigins].includes(url.origin)) return url.href
    return null
  } catch {
    return null
  }
}

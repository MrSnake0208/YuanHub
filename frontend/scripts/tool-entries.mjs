import { createHash } from 'node:crypto'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

const destinations = Object.freeze({
  maayuan: 'https://maayuan.com/Started/Install.html',
  yuanassist: 'https://dl.yuanassist.online/',
  match: 'https://share.maayuan.com/'
})

export function resolveToolEntries(env, development = false) {
  const profile = env.YUANHUB_INSTANCE_PROFILE
  if (profile !== undefined && profile !== 'controlled') throw new Error('Unknown YUANHUB_INSTANCE_PROFILE')
  if (profile && env.VITE_TOOL_ENTRIES === undefined) throw new Error('Controlled builds require VITE_TOOL_ENTRIES')
  const raw = env.VITE_TOOL_ENTRIES ?? 'downloads,externalNavigation'
  const entries = !raw || raw === 'none' ? [] : raw.split(',')
  if (new Set(entries).size !== entries.length || entries.some(entry => !['downloads', 'externalNavigation'].includes(entry))) {
    throw new Error('Invalid VITE_TOOL_ENTRIES')
  }
  const urls = {}
  if (entries.includes('externalNavigation')) {
    const target = env.VITE_SHARE_URL || destinations.match
    if (target !== destinations.match && !(development && !profile && target === 'http://localhost:3000')) {
      throw new Error('Unapproved VITE_SHARE_URL')
    }
    urls.match = target
    if (entries.includes('downloads')) {
      urls.maayuan = destinations.maayuan
      urls.yuanassist = destinations.yuanassist
    }
  }
  const previous = env.VITE_LEGACY_SHARE_ORIGIN || ''
  if (previous && !/^https:\/\/[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+$/.test(previous)) {
    throw new Error('VITE_LEGACY_SHARE_ORIGIN must be a single canonical HTTPS origin')
  }
  const revision = createHash('sha256').update(JSON.stringify([profile, entries.sort(), urls, previous])).digest('hex').slice(0, 16)
  return { urls, revision }
}

// Include public copies and sourcemaps, which are outside Rollup's JS chunk list.
export function verifyToolEntries(directory, urls) {
  const forbidden = Object.entries(destinations).filter(([name]) => !urls[name])
  if (!forbidden.length) return
  for (const file of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, file.name)
    if (file.isDirectory()) verifyToolEntries(path, urls)
    else if (/\.(js|mjs|html|map|json|css|txt|md|webmanifest)$/i.test(file.name)) {
      const text = readFileSync(path, 'utf8')
      for (const [name, url] of forbidden) {
        if (text.includes(url)) throw new Error(`Disabled tool entry ${name} in ${path}`)
      }
    }
  }
}

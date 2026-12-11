#!/usr/bin/env node
/**
 * Push a rendered release card to one or more Discord release channels.
 *
 *   YUANHUB_DISCORD_RELEASE_WEBHOOK="<url>,<url>" node discord.mjs --card card.png --version 0.6.0 --url <release-url>
 *
 * The webhook URLs are never printed. An unset or empty variable is a no-op success so a
 * release without Discord configured still completes.
 */
import { readFileSync } from 'node:fs'
import { basename } from 'node:path'
import process from 'node:process'

const MIN_DELAY_MS = 2000
const MAX_DELAY_MS = 5000

function parseArgs(argv) {
  const args = { card: '', version: '', url: '' }
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i]
    if (arg === '--card') args.card = argv[++i]
    else if (arg === '--version') args.version = argv[++i]
    else if (arg === '--url') args.url = argv[++i]
    else throw new Error(`未知参数: ${arg}`)
  }
  if (!args.card || !args.version) throw new Error('需要 --card 与 --version')
  return args
}

const sleep = ms => new Promise(done => setTimeout(done, ms))
const randomDelay = () => MIN_DELAY_MS + Math.floor(Math.random() * (MAX_DELAY_MS - MIN_DELAY_MS + 1))

function webhooks() {
  return String(process.env.YUANHUB_DISCORD_RELEASE_WEBHOOK || '')
    .split(',')
    .map(url => url.trim())
    .filter(Boolean)
}

function payload(version, url) {
  const link = url ? `\n${url}` : ''
  return { content: `**YuanHub v${version} 更新**${link}`, allowed_mentions: { parse: [] } }
}

async function send(url, form) {
  const response = await fetch(`${url}?wait=true`, { method: 'POST', body: form })
  if (response.status === 429) {
    const body = await response.json().catch(() => ({}))
    const retryAfter = Number(body.retry_after ?? 1)
    await sleep(Math.max(500, retryAfter * 1000))
    const retried = await fetch(`${url}?wait=true`, { method: 'POST', body: form })
    return retried.ok ? 'ok' : `retry failed: ${retried.status}`
  }
  return response.ok ? 'ok' : `failed: ${response.status}`
}

async function main() {
  const args = parseArgs(process.argv.slice(2))
  const targets = webhooks()
  if (!targets.length) {
    console.log('YUANHUB_DISCORD_RELEASE_WEBHOOK 未设置，跳过 Discord 推送')
    return
  }
  const bytes = readFileSync(args.card)
  const name = basename(args.card) || 'release-card.png'
  const data = payload(args.version, args.url)
  for (const [index, target] of targets.entries()) {
    if (index > 0) await sleep(randomDelay())
    // A fresh FormData per target: a consumed body cannot be sent twice.
    const form = new FormData()
    form.append('payload_json', JSON.stringify(data))
    form.append('files[0]', new Blob([bytes], { type: 'image/png' }), name)
    try {
      console.log(`discord: channel ${index + 1}/${targets.length} -> ${await send(target, form)}`)
    } catch (error) {
      console.log(`discord: channel ${index + 1}/${targets.length} -> error: ${error.message}`)
    }
  }
}

main().catch(error => {
  console.error(error.message || error)
  process.exit(1)
})

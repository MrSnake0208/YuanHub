import { rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { chromium } from 'playwright'

const socket = '/run/calendar/card.sock'
const cards = new Map([
  ['morning', 'card.html'], ['evening', 'card.html'],
  ['first', 'card.html'], ['second', 'card.html'], ['last', 'card.html'],
  ['calendar', 'activities.html'], ['ending', 'activities.html'],
])

async function render(data, template) {
  const browser = await chromium.launch({ executablePath: '/usr/bin/chromium-headless-shell', timeout: 5000 })
  try {
    const page = await browser.newPage({ viewport: { width: 496, height: 960 }, deviceScaleFactor: 2 })
    page.setDefaultTimeout(5000)
    await page.goto(new URL(template, import.meta.url).href)
    await page.evaluate(data => window.draw(data), data)
    await page.evaluate(async () => {
      await document.fonts.ready
      await Promise.all(Array.from(document.images, image => image.decode()))
    })
    const card = page.locator('#card')
    if ((await card.boundingBox()).height > 3000) throw new Error('card too tall')
    return await card.screenshot({ omitBackground: true })
  } finally {
    await browser.close()
  }
}

// Queries can coincide with scheduled messages. Never run two browsers on this host.
let busy = false
const server = createServer({ requestTimeout: 10000 }, async (req, res) => {
  const pools = req.url === '/pools'
  if (req.method !== 'POST' || (!pools && req.url !== '/card')) return res.writeHead(404).end()
  if (busy) return res.writeHead(503).end()
  busy = true
  try {
    let body = ''
    req.setEncoding('utf8')
    for await (const chunk of req) {
      body += chunk
      if (body.length > (pools ? 3 * 1024 * 1024 : 16384)) return res.writeHead(413).end()
    }
    const data = JSON.parse(body)
    const template = pools ? data.slot === 'pools' && 'pools.html' : cards.get(data.slot)
    if (!template || !Array.isArray(data.rows) || data.rows.length > 10) {
      return res.writeHead(400).end()
    }
    const png = await render(data, template)
    res.writeHead(200, { 'Content-Type': 'image/png' }).end(png)
  } catch (error) {
    console.error('Render failed:', error.name, error.message.split('\n')[0].slice(0, 120))
    res.writeHead(500).end()
  } finally {
    busy = false
  }
})
rmSync(socket, { force: true })
server.listen(socket)

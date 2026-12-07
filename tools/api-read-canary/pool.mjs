import http from 'node:http'
import https from 'node:https'
import { isIP } from 'node:net'
import { performance } from 'node:perf_hooks'
import { pathToFileURL } from 'node:url'

const host = 'api-hub.maayuan.top'
const maxConnections = 4
const originBudget = 420
const headerBudget = 230
const bodyIdleBudget = 230
const maxBody = 512 * 1024
const excluded = new Set([
  'connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization',
  'te', 'trailer', 'transfer-encoding', 'upgrade', 'proxy-connection',
])
const requestHeaders = [
  'accept', 'accept-encoding', 'accept-language', 'authorization', 'cache-control',
  'cookie', 'if-match', 'if-modified-since', 'if-none-match', 'if-unmodified-since', 'origin', 'pragma', 'user-agent',
  'x-real-ip', 'x-forwarded-for', 'x-forwarded-host', 'x-forwarded-proto', 'x-request-id',
]
const catalog = /^\/v1\/recruitment\/catalog\?game=(?:%E5%A6%82%E9%B8%A2|%E4%BB%A3%E5%8F%B7%E9%B8%A2)(?:&_rev=[a-z0-9]+-[a-z0-9]+)?$/i
const privateAccount = /^\/v1\/(?:operator\/(?:organization|reserve-workspace)|recruitment\/archive|inventory\/current|achievements\/archive|bonds\/archive)\?account_id=[a-zA-Z0-9_-]{1,128}$/
const privateInventory = /^\/v1\/inventory\/current\?account_id=[a-zA-Z0-9_-]{1,128}&entity_type=(?:item|agent)$/
const privateCatalog = /^\/v1\/(?:achievements|bonds)\/catalog\?game=(?:%E5%A6%82%E9%B8%A2|%E4%BB%A3%E5%8F%B7%E9%B8%A2)$/
const calendar = /^\/v1\/activity-calendar\?(?:game=(?:%E5%A6%82%E9%B8%A2|%E4%BB%A3%E5%8F%B7%E9%B8%A2)&)?from=\d{4}-\d{2}-\d{2}&to=\d{4}-\d{2}-\d{2}(?:&category=(?:ACTIVITY|RECRUITMENT|LOGIN|SHOP|MAINTENANCE|OTHER))?$/
const today = /^\/v1\/today\/preferences\/(?:desktop|mobile)$/

export function eligible(request, privateReads) {
  const h = request.headers
  if (request.method !== 'GET' || h.range || h.upgrade || h['transfer-encoding'] ||
      (h['content-length'] && h['content-length'] !== '0') || /text\/event-stream/i.test(h.accept ?? '') ||
      !/^(?:close|keep-alive)?$/i.test(h.connection ?? '')) return false
  if (catalog.test(request.url)) return !h.authorization && !h.cookie
  return privateReads && /^Bearer [A-Za-z0-9._~-]+$/i.test(h.authorization ?? '') &&
    [privateAccount, privateInventory, privateCatalog, calendar, today].some(route => route.test(request.url))
}

function requestOrigin(origin, agent, path, headers, signal, timing) {
  let stageTimer
  return new Promise((resolve, reject) => {
    const request = https.get({ ...origin, agent, path, headers, signal }, response => {
      if (timing) {
        timing.headers = performance.now()
        clearTimeout(stageTimer)
        stageTimer = setTimeout(() => expire('bodyIdleTimeout'), bodyIdleBudget)
      }
      const body = []
      let size = 0
      response.on('error', reject)
      response.on('data', chunk => {
        if (timing) {
          const received = performance.now()
          timing.firstBody ??= received
          timing.maxBodyIdle = Math.max(timing.maxBodyIdle ?? 0, received - (timing.lastBody ?? timing.headers))
          timing.lastBody = received
          stageTimer.refresh()
        }
        size += chunk.length
        if (size > maxBody) request.destroy(new Error('response too large'))
        else body.push(chunk)
      })
      response.on('end', () => {
        if (!response.complete || response.rawTrailers.length) return reject(new Error('unsupported response framing'))
        resolve({ response, body: Buffer.concat(body, size) })
      })
    })
    request.on('upgrade', (_, socket) => {
      socket.destroy()
      reject(new Error('unexpected upgrade'))
    })
    request.on('error', reject)
    function expire(reason) {
      timing.timeout = reason
      request.destroy(new Error(reason))
    }
    if (timing) stageTimer = setTimeout(() => expire('headerTimeout'), headerBudget)
  }).finally(() => clearTimeout(stageTimer))
}

function configuredOrigin() {
  const address = process.env.YUANHUB_ORIGIN_IP ?? ''
  if (!isIP(address)) throw new Error('YUANHUB_ORIGIN_IP must be an IP address')
  return { host: address, servername: host, port: 443, rejectUnauthorized: true }
}

export function createPool({
  origin = configuredOrigin(),
  privateReads = false,
  allow = request => eligible(request, privateReads),
  probePath = '/version',
  probeHost = host,
  probeLimit = 100,
  observe,
} = {}) {
  const agents = new Set()
  const counters = { fast: 0, origin: 0, empty: 0, saturated: 0, error: 0, probeRejected: 0 }
  const failures = { headerTimeout: 0, bodyTimeout: 0, bodyIdleTimeout: 0, headerError: 0, bodyError: 0, responseError: 0, cancelled: 0 }
  let probing = false
  let closed = false

  const idle = entry => !entry.active &&
    Object.values(entry.agent.freeSockets).some(sockets => sockets.some(socket => !socket.destroyed))
  const discard = entry => {
    agents.delete(entry)
    entry.agent.destroy()
  }

  async function warm() {
    if (closed || probing) return
    for (const entry of agents) if (!entry.active && !idle(entry)) discard(entry)
    if (agents.size >= maxConnections) return
    probing = true
    const agent = new https.Agent({ keepAlive: true, maxSockets: 1, maxFreeSockets: 1, timeout: 25000, maxCachedSessions: 0 })
    const connect = agent.createConnection.bind(agent)
    let connected = false
    agent.createConnection = (options, done) => {
      if (connected) {
        done(new Error('screened socket unavailable'))
        return
      }
      connected = true
      return connect(options, done)
    }
    try {
      const headers = { host: probeHost }
      await requestOrigin(origin, agent, probePath, headers, AbortSignal.timeout(1200))
      if (closed) return
      const start = performance.now()
      const sockets = Object.values(agent.freeSockets).flat()
      if (sockets.length !== 1) throw new Error('no reusable socket')
      const { response } = await requestOrigin(origin, agent, probePath, headers, AbortSignal.timeout(probeLimit))
      const score = performance.now() - start
      if (closed || response.statusCode !== 200 || score > probeLimit ||
          !Object.values(agent.freeSockets).flat().includes(sockets[0])) throw new Error('probe did not qualify')
      agents.add({ agent, score, active: false })
    } catch {
      counters.probeRejected++
    } finally {
      if (![...agents].some(entry => entry.agent === agent)) agent.destroy()
      probing = false
    }
  }

  function bypass(response, reason) {
    counters[reason]++
    response.writeHead(200, { 'X-Accel-Redirect': '@yuanhub_read_origin' }).end()
    if (reason !== 'error') observe?.({ outcome: reason, queueMs: 0 })
  }

  const server = http.createServer({ maxHeaderSize: 8192, requestTimeout: 2000, headersTimeout: 1500 }, async (request, response) => {
    if (request.method === 'GET' && request.url === '/health') {
      const ready = [...agents].filter(idle).length
      response.writeHead(ready ? 200 : 503, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' })
      response.end(JSON.stringify({ ready, active: [...agents].filter(entry => entry.active).length, counters, failures }))
      return
    }
    if (!allow(request)) return bypass(response, 'origin')
    const entry = [...agents].filter(idle).sort((a, b) => a.score - b.score)[0]
    if (!entry) return bypass(response, [...agents].some(item => item.active) ? 'saturated' : 'empty')

    const headers = { host: probeHost }
    for (const key of requestHeaders) if (request.headers[key] !== undefined) headers[key] = request.headers[key]
    entry.active = true
    const cancel = new AbortController()
    const budget = AbortSignal.timeout(originBudget)
    const timing = { start: performance.now() }
    let outcome = 'fast'
    let complete = false
    response.once('close', () => cancel.abort())
    try {
      const { response: upstream, body } = await requestOrigin(
        origin, entry.agent, request.url, headers, AbortSignal.any([cancel.signal, budget]), timing,
      )
      complete = true
      const connection = new Set(String(upstream.headers.connection ?? '').toLowerCase().split(',').map(name => name.trim()))
      const forwarded = {}
      for (const [key, values] of Object.entries(upstream.headersDistinct)) {
        if (!excluded.has(key) && !connection.has(key) && key !== 'x-accel-redirect') forwarded[key] = values
      }
      if (upstream.headers['x-accel-redirect']) throw new Error('unsupported upstream redirect')
      response.writeHead(upstream.statusCode, forwarded).end(body)
      counters.fast++
    } catch {
      outcome = cancel.signal.aborted ? 'cancelled'
        : complete ? 'responseError'
          : timing.timeout ?? `${timing.headers === undefined ? 'header' : 'body'}${budget.aborted ? 'Timeout' : 'Error'}`
      failures[outcome]++
      discard(entry)
      if (!response.destroyed && !response.headersSent) bypass(response, 'error')
    } finally {
      entry.active = false
      observe?.({
        outcome, queueMs: 0,
        headersMs: timing.headers === undefined ? null : Math.round(timing.headers - timing.start),
        firstBodyMs: timing.firstBody === undefined ? null : Math.round(timing.firstBody - timing.start),
        maxBodyIdleMs: timing.headers === undefined ? null : Math.round(Math.max(timing.maxBodyIdle ?? 0, performance.now() - (timing.lastBody ?? timing.headers))),
        elapsedMs: Math.round(performance.now() - timing.start),
      })
    }
  })
  server.maxConnections = 32
  server.keepAliveTimeout = 1000

  return {
    server, warm,
    close() {
      closed = true
      for (const entry of agents) discard(entry)
      server.close()
    },
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const pool = createPool({ privateReads: process.env.YUANHUB_PRIVATE_READS === '1' })
  const timer = setInterval(() => void pool.warm(), 1500)
  pool.server.listen(18786, '127.0.0.1', () => void pool.warm())
  process.once('SIGTERM', () => {
    clearInterval(timer)
    pool.close()
  })
}

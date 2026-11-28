import https from 'node:https'
import { readFileSync } from 'node:fs'
import { createPool, eligible } from './pool.mjs'

const ca = readFileSync('cert.pem')
const origin = { host: '127.0.0.1', port: 18787, servername: 'localhost', ca }
const counts = {}
if (process.argv[2] === 'origin') https.createServer({ cert: ca, key: readFileSync('key.pem') }, (req, res) => {
  if (req.url === '/version') return res.end('probe')
  const path = new URL(req.url, 'https://localhost')
  const mode = path.searchParams.get('mode')
  const fast = req.headers['x-forwarded-proto'] === 'https'
  if (req.url === '/counts') return res.end(JSON.stringify(counts))
  if (req.method === 'POST') counts[req.url] = (counts[req.url] ?? 0) + 1
  if (fast && mode === 'timeout') return
  if (fast && req.headers.authorization === 'Bearer fixture-timeout') return
  if (fast && mode === 'body-stall') return res.writeHead(200, { 'Content-Length': '100' }).write('partial')
  if (fast && mode === 'truncate') {
    res.writeHead(200, { 'Content-Length': '100' }).write('partial')
    return setTimeout(() => res.destroy(), 15)
  }
  if (fast && (mode === 'progress' || mode === 'total')) {
    res.writeHead(200, { 'X-Fixture-Route': 'fast' }).write('a')
    setTimeout(() => res.write('b'), 125)
    setTimeout(() => res.write('c'), 250)
    return setTimeout(() => res.end('d'), mode === 'progress' ? 375 : 500)
  }
  const status = path.searchParams.get('account_id') === 'fixture-B' && req.headers.authorization === 'Bearer fixture-A'
    ? 403 : Number(path.searchParams.get('status') ?? '200')
  const send = () => {
    res.writeHead(status, {
      'Cache-Control': 'private, no-store',
      'Set-Cookie': ['fixture=a; HttpOnly', 'fixture2=b; Secure'],
      'X-Fixture-Route': fast ? 'fast' : 'origin',
    }).end(JSON.stringify({ method: req.method, url: req.url, authorization: req.headers.authorization, cookie: req.headers.cookie }))
  }
  if (fast && mode === 'load') setTimeout(send, 190)
  else send()
}).listen(18787, '127.0.0.1')

const pool = createPool({
  origin, probeHost: 'localhost',
  allow: req => eligible(req, true) || (req.method === 'GET' && req.url.startsWith('/fixture?')),
})
function listen() {
  pool.server.listen(18786, '127.0.0.1')
  if (process.argv[2] !== 'empty') {
    void pool.warm()
    setInterval(() => void pool.warm(), 100)
  }
}
if (!['down', 'origin'].includes(process.argv[2])) listen()
if (process.argv[2] === 'down') {
  const http = await import('node:http')
  http.createServer(() => {}).listen(18786, '127.0.0.1')
}

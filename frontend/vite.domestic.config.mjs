import { readFileSync, realpathSync } from 'node:fs'
import { createServer } from 'node:http'
import { isIPv4 } from 'node:net'
import { resolve, sep } from 'node:path'
import { parseEnv } from 'node:util'
import { defineConfig } from 'vite'
import { Marked } from 'marked'
import normalConfig, { buildDevServerConfig } from './vite.config.js'
import { resolveSiteConfig, siteHtml } from './scripts/site-config.mjs'

const drafts = { terms: '/_domestic/terms', privacy: '/_domestic/privacy' }
const root = realpathSync(resolve('..'))

function privateFile(path, suffix) {
  const file = realpathSync(resolve(root, path))
  if (!file.startsWith(root + sep) || !file.endsWith(suffix) || file.startsWith(resolve('public') + sep)) {
    throw new Error('预览文件必须位于当前工作树的非公开目录')
  }
  return file
}

// Render only the two configured documents. No embedded HTML, remote images, or executable links.
const markdown = new Marked({
  renderer: {
    html() { return '' },
    image() { return '' },
    link({ tokens }) { return this.parser.parseInline(tokens) }
  }
})

function draftPage(key, name, source) {
  const title = key === 'terms' ? '用户服务协议' : '隐私政策'
  return `<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>${title} · 本机预览 ｜ ${name}</title>
<style>
  *{box-sizing:border-box}
  body{margin:0;background:#fffdf6;color:#493b2c;font:16px/1.85 system-ui,sans-serif;overflow-wrap:anywhere}
  main,nav{max-width:48rem;margin:auto;padding-inline:clamp(16px,4vw,32px)}
  header{border-bottom:1px solid #e5d9c7;background:#faf3e5}
  nav{display:flex;flex-wrap:wrap;align-items:center;gap:0 20px;padding-block:8px}
  nav a{display:inline-flex;align-items:center;color:#6f451a;text-underline-offset:4px;min-height:44px;font-size:14px}
  nav a[aria-current]{font-weight:700;text-decoration:none}
  main{padding-block:28px 56px}
  h1,h2{line-height:1.45;font-family:serif;text-wrap:balance}
  h1{margin:0 0 16px;font-size:clamp(23px,4vw,31px)}
  h2{margin:2rem 0 10px;font-size:21px}
  blockquote{margin:0;border-left:4px solid #dbb365;padding:1px 15px;background:#faf3e5;font-size:14px}
  table{border-collapse:collapse;table-layout:fixed;width:100%;font-size:15px;line-height:1.65}
  td,th{border:1px solid #e5d9c7;padding:10px;vertical-align:top;text-align:left}
  th,td:first-child{background:#faf3e5;font-weight:600}
  th:first-child{width:26%}
  ul{padding-left:1.4em}
</style></head>
<body><header><nav aria-label="文档导航">
<a href="/">返回首页</a>
<a href="${drafts.terms}"${key === 'terms' ? ' aria-current="page"' : ''}>用户服务协议</a>
<a href="${drafts.privacy}"${key === 'privacy' ? ' aria-current="page"' : ''}>隐私政策</a>
</nav></header><main>${markdown.parse(source)}</main></body></html>`
}

function tailscaleListener(ip, port) {
  if (ip === undefined) return null
  const [first, second] = isIPv4(ip) ? ip.split('.').map(Number) : []
  if (first !== 100 || second < 64 || second > 127) {
    throw new Error('tailscaleIp 必须是本机的 Tailscale IPv4 地址（100.64.0.0/10）')
  }
  const authority = `${ip}:${port}`
  return {
    name: 'yuanhub-domestic-tailscale',
    apply: 'serve',
    configureServer(server) {
      const main = server.httpServer
      // Reuse the same Vite middleware, API proxy and HMR on one additional interface.
      const listener = createServer((req, res) => {
        if (req.headers.host !== authority) return res.writeHead(403).end()
        server.middlewares(req, res)
      })
      listener.on('upgrade', (req, socket, head) => {
        if (req.headers.host !== authority || !main.emit('upgrade', req, socket, head)) socket.destroy()
      })
      // On config reload Vite creates the replacement server before closing the old one.
      main.once('listening', () => {
        listener.listen({ host: ip, port, exclusive: true }, () => {
          server.config.logger.info(`  ➜  国内站预览（Tailscale） http://${authority}/`)
        })
      })
      main.once('close', () => {
        listener.close()
        listener.closeAllConnections()
      })
    }
  }
}

function draftReader(files, name, port) {
  const documents = new Map(Object.entries(drafts).map(([key, url]) => [url, { key, file: privateFile(files[key], '.md') }]))
  return {
    name: 'yuanhub-local-drafts',
    apply: 'serve',
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        if (!req.url?.startsWith('/_domestic/')) return next()
        res.setHeader('Cache-Control', 'no-store')
        res.setHeader('Referrer-Policy', 'no-referrer')
        res.setHeader('Cross-Origin-Resource-Policy', 'same-origin')
        res.setHeader('X-Robots-Tag', 'noindex, nofollow')
        res.setHeader('Content-Security-Policy', "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")
        const doc = documents.get(req.url)
        if (!doc || !['GET', 'HEAD'].includes(req.method) ||
            ![`${req.socket.localAddress}:${port}`, `localhost:${port}`].includes(req.headers.host)) {
          res.writeHead(404).end()
          return
        }
        try {
          const page = draftPage(doc.key, name, readFileSync(doc.file, 'utf8'))
          res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
          res.end(req.method === 'HEAD' ? undefined : page)
        } catch {
          res.writeHead(503, { 'Content-Type': 'text/plain; charset=utf-8' })
          res.end('暂时无法读取本机审阅稿，请核对预览配置和原文件。')
        }
      })
    }
  }
}

export default defineConfig(context => {
  if (context.command !== 'serve' || context.isPreview || context.mode !== 'domestic' ||
      !/^http:\/\/127\.0\.0\.1:\d+$/.test(process.env.YUANHUB_DEV_API_TARGET) ||
      process.env.VITE_API_BASE !== '' || process.env.YUANHUB_SITE_CONFIG !== '') {
    throw new Error('请从当前工作树运行 ./dev.sh domestic')
  }
  const files = JSON.parse(readFileSync(resolve(root, '.dev/domestic-preview.json'), 'utf8'))
  const values = parseEnv(readFileSync(privateFile(files.site, '.env'), 'utf8'))
  // Only validate the candidate origins. Never load this file into the Vite process environment.
  const identity = resolveSiteConfig({
    YUANHUB_SITE_CONFIG: values.YUANHUB_SITE_CONFIG,
    YUANHUB_FRONTEND_URL: values.YUANHUB_FRONTEND_URL,
    VITE_API_BASE: values.YUANHUB_FRONTEND_API_BASE
  })
  if (!identity) throw new Error('本机候选文件缺少 YUANHUB_SITE_CONFIG')
  const { name, title, icp, icpUrl, police } = identity.site
  const site = { name, title, icp, icpUrl, police, drafts }
  const base = normalConfig(context)
  const server = buildDevServerConfig('domestic', process.env)
  return {
    ...base,
    envDir: false,
    cacheDir: 'node_modules/.vite-domestic',
    plugins: [...base.plugins, siteHtml(site), tailscaleListener(files.tailscaleIp, server.port), draftReader(files, name, server.port)],
    define: { ...base.define, __YUANHUB_SITE__: JSON.stringify(site), 'import.meta.env.VITE_API_BASE': '""' },
    server: {
      ...server,
      host: '127.0.0.1', strictPort: true, cors: false,
      allowedHosts: ['127.0.0.1', 'localhost', files.tailscaleIp].filter(Boolean),
      fs: { allow: [process.cwd(), resolve(root, 'backend/src/main/resources/star/wear-restrictions.json')] }
    }
  }
})

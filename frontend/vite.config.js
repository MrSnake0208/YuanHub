import { defineConfig, loadEnv, normalizePath, searchForWorkspaceRoot } from 'vite'
import vue from '@vitejs/plugin-vue'
import { VitePWA } from 'vite-plugin-pwa'
import { fileURLToPath, URL } from 'node:url'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { resolveToolEntries, verifyToolEntries } from './scripts/tool-entries.mjs'
import { resolveSiteConfig, siteHtml } from './scripts/site-config.mjs'
import { ocrModelCdn } from './scripts/ocr-model-cdn.mjs'

const DEFAULT_TUNNEL_HOST = 'hubf.maayuan.fun'
const DEFAULT_DEV_API_TARGET = 'http://127.0.0.1:8080'
const UNKNOWN_BUILD_VALUE = 'unknown'

/**
 * 正式构建使用发布参数；VERSION 保留为日常本地构建默认值。
 */
export function readProductVersion(root = process.cwd()) {
  if (process.env.YUANHUB_VERSION) {
    if (!/^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?$/.test(process.env.YUANHUB_VERSION)) {
      throw new Error('Invalid YUANHUB_VERSION')
    }
    return process.env.YUANHUB_VERSION
  }
  try {
    return readFileSync(resolve(root, 'VERSION'), 'utf8').trim() || UNKNOWN_BUILD_VALUE
  } catch (error) {
    return UNKNOWN_BUILD_VALUE
  }
}

/**
 * 当前前端 commit。无 Git 环境（源码压缩包、浅克隆等）时降级为 unknown。
 */
export function readFrontendCommit(root = process.cwd()) {
  try {
    const sha = execFileSync('git', ['rev-parse', 'HEAD'], {
      cwd: root,
      stdio: ['ignore', 'pipe', 'ignore']
    })
      .toString()
      .trim()
    return sha || UNKNOWN_BUILD_VALUE
  } catch (error) {
    return UNKNOWN_BUILD_VALUE
  }
}

/** 注入到前端的构建信息，字段名与 src/config/buildInfo.js 保持一致。 */
export function collectBuildInfo(root = process.cwd(), now = new Date()) {
  return {
    productVersion: readProductVersion(root),
    frontendCommit: readFrontendCommit(root),
    buildTime: now.toISOString()
  }
}

export function buildDevServerConfig(mode, env = {}) {
  const isTunnel = mode === 'tunnel'
  const isAgentTest = env.YUANHUB_AGENT_TEST === 'true'
  if (isAgentTest && isTunnel) throw new Error('Agent test environment cannot use tunnel mode')
  const tunnelHost = env.YUANHUB_TUNNEL_HOST || DEFAULT_TUNNEL_HOST
  const apiTarget = isTunnel
    ? env.YUANHUB_TUNNEL_API_TARGET || env.YUANHUB_DEV_API_TARGET || DEFAULT_DEV_API_TARGET
    : env.YUANHUB_DEV_API_TARGET || DEFAULT_DEV_API_TARGET

  const config = {
    port: Number(env.YUANHUB_FRONTEND_PORT || 5173),
    host: isTunnel || isAgentTest ? '127.0.0.1' : env.YUANHUB_FRONTEND_PORT ? '0.0.0.0' : true,
    allowedHosts: isAgentTest ? ['127.0.0.1'] : Array.from(new Set([DEFAULT_TUNNEL_HOST, tunnelHost].filter(Boolean))),
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        fileURLToPath(new URL('../backend/src/main/resources/star/wear-restrictions.json', import.meta.url))
      ]
    },
    ...(isAgentTest || env.YUANHUB_FRONTEND_PORT ? { strictPort: true } : {})
  }

  const proxyTarget = {
    target: apiTarget,
    changeOrigin: true,
    configure(proxy) {
      // 浏览器对同源 POST 也会携带 Origin；如果原样转发到公网 API，
      // 后端会把 localhost / Tunnel 来源判为无效 CORS 请求并返回 403。
      // 开发代理是服务端到服务端转发，因此在发往上游前移除 Origin。
      proxy.on('proxyReq', (proxyReq) => {
        proxyReq.removeHeader('origin')
      })
    }
  }
  config.proxy = {
    '/v1': proxyTarget,
    '/documents/': proxyTarget,
    '/user': {
      ...proxyTarget,
      bypass(req) {
        // 账号页与 legacy API 共用前缀，页面导航须交给 SPA 回退。
        if (req.method === 'GET' && req.url?.split('?')[0] === '/user/profile' && req.headers.accept?.includes('text/html')) return req.url
      }
    },
    '/hub': proxyTarget,
    '/open-api': proxyTarget,
    '/media': proxyTarget,
    '/avatar': proxyTarget,
    '/xinzhi': proxyTarget,
    '/portrait/': {
      ...proxyTarget,
      rewrite: path => path.replace(/^\/portrait\//, '/portraits/')
    },
    '/portraits': proxyTarget,
    '/ready': proxyTarget,
    '/version': proxyTarget
  }

  return config
}

// 只沿入口已有的静态依赖收集，避免把懒加载页面、专用组件或整套图标并入首屏。
function startupModules({ getModuleIds, getModuleInfo }) {
  const src = normalizePath(fileURLToPath(new URL('./src', import.meta.url))) + '/'
  const pending = new Set([...getModuleIds()].filter(id => getModuleInfo(id).isEntry))
  const core = new Set()
  const icons = new Set()
  let lucide
  for (const id of pending) {
    const info = getModuleInfo(id)
    for (const dependency of info.importedIds) {
      if (dependency.startsWith(src + 'pages/')) continue
      if (dependency.startsWith(src) || dependency.startsWith('\0vite/') || dependency === '\0plugin-vue:export-helper') {
        pending.add(dependency)
      }
      if (dependency.endsWith('/@lucide/vue/dist/esm/lucide-vue.mjs')) lucide = dependency
    }
    // 路由表包含页面文件名，必须与引用它的启动代码一起留在入口。
    if (!info.isEntry && id !== src + 'main.js' && id !== src + 'App.vue' && !id.startsWith(src + 'router/')) {
      core.add(id)
    }
  }
  // Lucide 通过别名转出图标。只纳入启动组件实际导入的图标，否则公共块会回引入口。
  if (lucide) {
    for (const importer of getModuleInfo(lucide).importers) {
      if (!pending.has(importer)) continue
      for (const node of getModuleInfo(importer).ast.body) {
        if (node.type !== 'ImportDeclaration' || node.source.value !== '@lucide/vue') continue
        for (const specifier of node.specifiers) {
          if (specifier.type === 'ImportSpecifier') icons.add(specifier.imported.name)
        }
      }
    }
    for (const [source, names] of Object.entries(getModuleInfo(lucide).exportedBindings)) {
      if (names.some(name => icons.has(name))) core.add(normalizePath(resolve(dirname(lucide), source)))
    }
  }
  return core
}

export default defineConfig(({ mode, command }) => {
  const env = loadEnv(mode, process.cwd(), '')
  const { urls, revision } = resolveToolEntries(env, command === 'serve')
  const identity = mode === 'android' ? null : resolveSiteConfig(env)
  const site = identity?.site
  const pageBuildInfo = collectBuildInfo()
  const buildInfo = { ...pageBuildInfo, toolEntriesRevision: revision, toolEntries: Object.keys(urls) }
  if (identity) buildInfo.siteRevision = identity.revision
  const cacheRevision = identity ? revision + '-' + identity.revision.slice(0, 16) : revision
  const cacheName = 'yuanhub-page-assets-' + cacheRevision
  const cleanup = 'tool-cache-' + cacheRevision + '.js'
  const startupAssets = new Set()
  let coreModules

  return {
    plugins: [
      vue(),
      site && siteHtml(site),
      {
        name: 'yuanhub-build-info',
        transformIndexHtml(html) {
          if (mode === 'android') return html
          const marker = '<script type="application/json" id="yuanhub-build-info">'
          if (!html.includes(marker)) throw new Error('Missing build info in index.html')
          // JSON 数据块仍由 HTML 解析器识别结束标签，转义尖括号防止提前闭合。
          const json = JSON.stringify(pageBuildInfo).replace(/</g, '\\u003c').replace(/>/g, '\\u003e')
          return html.replace(marker, () => marker + json)
        },
        writeBundle(_, bundle) {
          startupAssets.clear()
          function includeChunk(name) {
            const chunk = bundle[name]
            if (chunk?.type !== 'chunk' || startupAssets.has(name)) return
            startupAssets.add(name)
            for (const css of chunk.viteMetadata.importedCss) startupAssets.add(css)
            chunk.imports.forEach(includeChunk)
          }
          for (const chunk of Object.values(bundle)) {
            if (chunk.type === 'chunk' && chunk.isEntry) includeChunk(chunk.fileName)
          }
        },
        generateBundle() {
          this.emitFile({
            type: 'asset', fileName: cleanup,
            source: `self.addEventListener('activate', event => event.waitUntil(caches.keys().then(keys => Promise.all(keys
              .filter(key => (key === 'yuanhub-page-assets' || key.startsWith('yuanhub-page-assets-')) && key !== '${cacheName}')
              .map(key => caches.delete(key))))))`
          })
          this.emitFile({ type: 'asset', fileName: 'build-info.json', source: JSON.stringify(buildInfo) })
        }
      },
      ocrModelCdn(),
      VitePWA({
        disable: mode === 'android',
        // 不让旧 Service Worker 长时间等待用户手动确认更新。
        // 这里不接入 virtual:pwa-register 的自动 reload，因此不会在用户编辑表单时强制刷新页面；
        // 新 worker 会立即激活并接管，下一次导航自然进入最新构建。
        registerType: 'autoUpdate',
        // 注册代码直接内联到 index.html，避免再引入一个固定文件名的 registerSW.js 缓存点。
        injectRegister: 'inline',
        includeAssets: [
          'pwa/apple-touch-icon.webp',
          'pwa/icon-192.webp',
          'pwa/icon-512.webp',
          'pwa/icon-maskable-512.webp'
        ],
        manifest: {
          id: '/',
          name: site?.title || 'YuanHub · 鸢鸢相抱',
          short_name: site?.name || 'YuanHub',
          description: '代号鸢 / 如鸢礼包计算、库存清点与密探工具。',
          lang: 'zh-CN',
          start_url: '/',
          scope: '/',
          display: 'standalone',
          background_color: '#F6EDD0',
          theme_color: '#F6EDD0',
          icons: [
            {
              src: '/pwa/icon-192.webp',
              sizes: '192x192',
              type: 'image/webp',
              purpose: 'any'
            },
            {
              src: '/pwa/icon-512.webp',
              sizes: '512x512',
              type: 'image/webp',
              purpose: 'any'
            },
            {
              src: '/pwa/icon-maskable-512.webp',
              sizes: '512x512',
              type: 'image/webp',
              purpose: 'maskable'
            }
          ]
        },
        // 只预缓存入口及其静态依赖的 JS / CSS，不缓存 index.html。
        // HTML 导航始终走网络，避免旧 worker 把旧 index.html 再次送回浏览器造成版本回退。
        // 业务 API、账户数据、OCR 模型和大批静态资料图仍不进入 Workbox 缓存。
        workbox: {
          importScripts: [cleanup],
          globPatterns: ['assets/*.{js,css}'],
          manifestTransforms: [entries => ({
            manifest: entries.filter(entry => startupAssets.has(entry.url)),
            warnings: []
          })],
          runtimeCaching: [{
            urlPattern: ({ sameOrigin, url }) => sameOrigin && /^\/assets\/[^/]+-[\w-]{8}\.(js|css)$/.test(url.pathname),
            handler: 'CacheFirst',
            options: {
              cacheName,
              expiration: { maxEntries: 300, purgeOnQuotaError: true },
              plugins: [{
                cacheWillUpdate: async ({ response }) => response.status === 200 &&
                  /javascript|text\/css/i.test(response.headers.get('Content-Type') || '') ? response : null
              }]
            }
          }],
          cleanupOutdatedCaches: true,
          navigateFallback: null,
          clientsClaim: true,
          skipWaiting: true
        }
      }),
      {
        name: 'yuanhub-check-tool-entries',
        apply: 'build',
        enforce: 'post',
        writeBundle(options) { verifyToolEntries(options.dir, urls) }
      }
    ],
    resolve: {
      alias: {
        '@': fileURLToPath(new URL('./src', import.meta.url))
      }
    },
    build: {
      rollupOptions: {
        output: {
          onlyExplicitManualChunks: true,
          manualChunks(id, graph) {
            if (/\/node_modules\/(?:vue|vue-router|pinia|@vue\/[^/]+)\//.test(id)) return 'vendor-vue'
            // 只提取图标的公共渲染逻辑，各页专用图标仍由 Rollup 按需拆分。
            if (/\/node_modules\/@lucide\/vue\/dist\/esm\/(?!icons\/|lucide-vue\.mjs)/.test(id)) return 'vendor-lucide'
            coreModules ??= startupModules(graph)
            if (coreModules.has(id)) return 'app-core'
          }
        }
      }
    },
    // Android 继续使用构建常量，不依赖 Web 站点的 HTML 注入。
    define: {
      ...(mode === 'android' && { 'import.meta.env.VITE_API_BASE': JSON.stringify(env.VITE_API_BASE || 'https://api-hub.maayuan.com') }),
      'import.meta.env.VITE_SHARE_URL': JSON.stringify(urls.match || ''),
      __YUANHUB_SITE__: JSON.stringify(site || null),
      __YUANHUB_TOOL_ENTRIES__: JSON.stringify(urls),
      __YUANHUB_BUILD_INFO__: JSON.stringify(mode === 'android' ? pageBuildInfo : null)
    },
    server: buildDevServerConfig(mode, env)
  }
})

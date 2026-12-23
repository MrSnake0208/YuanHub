// 冷启动 Loading Feedback（P1）回归测试。
//
// 目标：即使网络慢，用户也能看到「正在启动」而不是只剩背景色；同时
// 快速启动不闪 Loading，首屏一旦就绪立即移除，且永不遮挡已渲染页面。
import test from 'node:test'
import assert from 'node:assert/strict'
import { runInNewContext } from 'node:vm'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { STARTUP_SPLASH_ID, removeStartupSplash, watchStartupReadiness } from '../src/utils/startupFeedback.js'

function readSource(path) {
  return readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8')
}

function fakeDocument() {
  const nodes = new Map()
  return {
    add(id) {
      const parent = {
        removeChild(child) {
          if (child.parentNode === parent) child.parentNode = null
          nodes.delete(id)
        }
      }
      const node = { id, parentNode: parent }
      nodes.set(id, node)
      return node
    },
    getElementById(id) { return nodes.get(id) || null },
    has(id) { return nodes.has(id) }
  }
}

function fakeRouter() {
  const handlers = []
  let resolveReady = null
  const ready = new Promise(function (resolve) { resolveReady = resolve })
  return {
    handlers,
    resolveReady,
    afterEach(handler) {
      handlers.push(handler)
      return function () {
        const index = handlers.indexOf(handler)
        if (index >= 0) handlers.splice(index, 1)
      }
    },
    isReady() { return ready },
    afterEachCount() { return handlers.length },
    emitAfterEach(failure) { handlers.slice().forEach(function (handler) { handler({ path: '/' }, {}, failure) }) }
  }
}

test('removeStartupSplash 幂等，缺失节点或无 document 时不抛错', function () {
  const doc = fakeDocument()
  assert.equal(removeStartupSplash(doc), false)
  assert.equal(removeStartupSplash(null), false)

  doc.add(STARTUP_SPLASH_ID)
  assert.equal(removeStartupSplash(doc), true)
  assert.equal(doc.has(STARTUP_SPLASH_ID), false)
  assert.equal(removeStartupSplash(doc), false)
})

test('首次挂载在 afterEach 同步调用栈退出后执行一次', async function () {
  const router = fakeRouter()
  let mounts = 0
  const dispose = watchStartupReadiness(router, fakeDocument(), () => { mounts++ })
  router.emitAfterEach()
  assert.equal(mounts, 0)
  router.resolveReady()
  await Promise.resolve()
  assert.equal(mounts, 1)
  dispose()
})

test('首次挂载完成后立即移除启动反馈（不遮挡已渲染页面）', async function () {
  const doc = fakeDocument()
  doc.add(STARTUP_SPLASH_ID)
  const router = fakeRouter()
  let mounted = false
  const dispose = watchStartupReadiness(router, doc, () => {
    assert.ok(doc.has(STARTUP_SPLASH_ID))
    mounted = true
  })

  assert.equal(doc.has(STARTUP_SPLASH_ID), true, '导航完成前保留启动反馈')
  assert.equal(mounted, false)
  router.emitAfterEach()
  await Promise.resolve()
  assert.equal(mounted, true)
  assert.equal(doc.has(STARTUP_SPLASH_ID), false, '首次挂载后必须立即移除')
  dispose()
})

test('首次导航被守卫中止时保留启动反馈，而不是回到空白背景', async function () {
  const doc = fakeDocument()
  doc.add(STARTUP_SPLASH_ID)
  const router = fakeRouter()
  const dispose = watchStartupReadiness(router, doc)

  router.emitAfterEach(new Error('navigation aborted'))
  await Promise.resolve()
  assert.equal(doc.has(STARTUP_SPLASH_ID), true)
  router.emitAfterEach()
  await Promise.resolve()
  assert.equal(doc.has(STARTUP_SPLASH_ID), false)
  dispose()
})

test('isReady 兜底结束反馈，且重复结束不会重复移除', async function () {
  const doc = fakeDocument()
  doc.add(STARTUP_SPLASH_ID)
  const router = fakeRouter()
  const dispose = watchStartupReadiness(router, doc)

  router.resolveReady()
  await Promise.resolve()
  await Promise.resolve()
  assert.equal(doc.has(STARTUP_SPLASH_ID), false)
  // 已经结束后再来一次 afterEach 不应影响任何状态（节点早已移除）
  router.emitAfterEach()
  assert.equal(doc.has(STARTUP_SPLASH_ID), false)
  dispose()
})

test('dispose 之后不再响应导航事件或执行已排队的挂载', async function () {
  const doc = fakeDocument()
  doc.add(STARTUP_SPLASH_ID)
  const router = fakeRouter()
  let mounted = false
  const dispose = watchStartupReadiness(router, doc, () => { mounted = true })
  expectNoHandlers(router, 1)
  router.emitAfterEach()
  dispose()
  await Promise.resolve()
  expectNoHandlers(router, 0)
  assert.equal(mounted, false)
  assert.equal(doc.has(STARTUP_SPLASH_ID), true)
})

function expectNoHandlers(router, expected) {
  assert.equal(router.afterEachCount(), expected)
}

test('分享入口在启动恢复前转换旧链接，保留新链接与隐私标记', () => {
  const html = readSource('../index.html')
  const match = /<script id="share-entry">([\s\S]*?)<\/script>/.exec(html)
  assert.ok(match.index < html.indexOf('<script id="startup-recovery">'))
  const code = '9e20a90e-7205-41bf-abd7-3e860e367bfa'
  for (const [path, clean] of [
    ['/operator/share/' + code, '/operator/share#code=' + code],
    ['/operator/share/' + code + '?view=star', '/star/share#code=' + code],
    ['/star/share#code=' + code, null],
    ['/star/share/' + code, '/star/share#code=' + code],
    ['/operator/share#code=' + code, null],
    ['/STAR/share/' + code, '/star/share'],
    ['/operator/share?code=' + code, '/operator/share'],
    ['/inventory', null],
    ['/star/share?__yh_boot=retry-123', null]
  ]) {
    const calls = []
    const meta = {}
    const window = {}
    runInNewContext(match[1], {
      location: new URL(path, 'https://example.com'), window,
      history: { replaceState: (...args) => calls.push(args) },
      document: { createElement: () => ({}), head: { append: item => { meta[item.name] = item.content } } }
    })
    assert.deepEqual(calls, clean ? [[null, '', clean]] : [])
    if (path !== '/inventory') {
      assert.equal(meta.referrer, 'no-referrer')
      assert.equal(meta.robots, 'noindex,nofollow,noarchive,nosnippet')
    }
    assert.equal(window.takeShareEntry, undefined)
  }
})

test('index.html 内置的启动反馈自带延迟出现，且默认不可见 / 不拦截点击', function () {
  const html = readSource('../index.html')
  assert.match(html, /id="startup-splash"/)
  assert.match(html, /role="status"/)
  assert.match(html, /正在加载…/)
  // 延迟出现（400ms 级）——快速启动不会闪一下 Loading
  assert.match(html, /animation:startup-splash-in \.3s ease-out \.4s both/)
  // 初始不可见 + 不拦截交互 + 不高于应用浮层
  assert.match(html, /#startup-splash\{[^}]*opacity:0/)
  assert.match(html, /#startup-splash\{[^}]*pointer-events:none/)
  assert.match(html, /#startup-splash\{[^}]*z-index:5/)
  // 无背景色：直接落在 body 的纸张背景与吉祥物纹理上，避免看起来像另一屏
  assert.doesNotMatch(html, /#startup-splash\{[^}]*background-color/)
  // 减少动态效果时保留延迟但不做位移/扫光
  assert.match(html, /prefers-reduced-motion:reduce/)
  assert.match(html, /startup-splash-reveal 1ms linear \.4s forwards/)
})

test('字体改为非阻塞加载，不再拖住首次绘制', function () {
  const html = readSource('../index.html')
  assert.match(html, /rel="preconnect" href="https:\/\/gstatic\.loli\.net" crossorigin/)
  assert.match(html, /media="print" onload="this\.media='all'"/)
  assert.match(html, /<noscript>[\s\S]*fonts\.loli\.net[\s\S]*<\/noscript>/)
})

test('首屏默认声明浅色，主题初始化在样式加载前接管用户偏好', function () {
  const html = readSource('../index.html')
  const declaration = '<meta name="color-scheme" content="only light">'
  assert.ok(html.includes(declaration))
  assert.ok(html.indexOf(declaration) < html.indexOf('<link'))
  assert.ok(html.indexOf(declaration) < html.indexOf('<style'))
  assert.ok(html.indexOf('id="theme-init"') < html.indexOf('<link'))
  assert.match(readSource('../src/styles/main.css'), /:root\s*\{[^}]*color-scheme:\s*only light\s*;/)
})

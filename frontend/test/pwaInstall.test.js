import test from 'node:test'
import assert from 'node:assert/strict'
import { detectAndroid, detectIos, detectSafari } from '../src/utils/pwaInstall.js'

const autoSuppressedKey = 'yuanhub:pwa-install-auto-suppressed:v1'
const sessionCancelledKey = 'yuanhub:pwa-install-native-cancelled:v1'

test('detects Android mobile browsers', function () {
  const nav = { userAgent: 'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Chrome/140 Mobile Safari/537.36', platform: 'Linux armv8l', maxTouchPoints: 5 }
  assert.equal(detectAndroid(nav), true)
  assert.equal(detectIos(nav), false)
})

test('detects iPhone Safari separately from Chromium iOS', function () {
  const safari = { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 Version/18.6 Mobile/15E148 Safari/604.1', platform: 'iPhone', maxTouchPoints: 5 }
  const chrome = { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 CriOS/140.0.0 Mobile/15E148 Safari/604.1', platform: 'iPhone', maxTouchPoints: 5 }
  assert.equal(detectIos(safari), true)
  assert.equal(detectSafari(safari), true)
  assert.equal(detectIos(chrome), true)
  assert.equal(detectSafari(chrome), false)
})

test('recognizes iPad desktop-style user agent through touch capability', function () {
  const nav = { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15) AppleWebKit/605.1.15 Version/18.6 Safari/605.1.15', platform: 'MacIntel', maxTouchPoints: 5 }
  assert.equal(detectIos(nav), true)
})

function createStorage() {
  const values = new Map()
  return {
    getItem(key) { return values.get(key) ?? null },
    setItem(key, value) { values.set(key, String(value)) },
    removeItem(key) { values.delete(key) }
  }
}

let moduleId = 0
async function installBrowser(t, { ua = 'Android Mobile', mobile = true, standalone = false, storage = createStorage(), session = createStorage() } = {}) {
  const listeners = new Map()
  const media = new Map()
  const nav = { userAgent: ua, standalone: false }
  const browser = {
    navigator: nav,
    matchMedia(query) {
      if (!media.has(query)) media.set(query, {
        matches: query === '(display-mode: standalone)' ? standalone : mobile,
        listeners: new Set(),
        addEventListener(type, handler) { if (type === 'change') this.listeners.add(handler) },
        setMatches(matches) {
          this.matches = matches
          for (const handler of this.listeners) handler({ matches })
        }
      })
      return media.get(query)
    },
    addEventListener(type, handler) {
      if (!listeners.has(type)) listeners.set(type, new Set())
      listeners.get(type).add(handler)
    }
  }
  const originals = new Map()
  for (const [name, value] of Object.entries({ window: browser, navigator: nav, localStorage: storage, sessionStorage: session })) {
    originals.set(name, Object.getOwnPropertyDescriptor(globalThis, name))
    Object.defineProperty(globalThis, name, { configurable: true, writable: true, value })
  }
  t.after(() => {
    for (const [name, descriptor] of originals) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor)
      else delete globalThis[name]
    }
  })
  function fire(type, event = {}) {
    for (const handler of listeners.get(type) || []) handler(event)
  }
  function offer(outcome = 'accepted', prompt = async () => {}) {
    const event = { preventDefault() {}, prompt, userChoice: Promise.resolve({ outcome }) }
    fire('beforeinstallprompt', event)
    return event
  }
  async function reload() {
    // A new page/module instance with the same browser storage, not a partial state reset.
    listeners.clear()
    for (const item of media.values()) item.listeners.clear()
    const install = await import(`../src/utils/pwaInstall.js?regression=${++moduleId}`)
    install.initPwaInstall()
    return install
  }
  return { install: await reload(), reload, fire, offer, storage, session, browser, listeners }
}

test('acceptance waits for installation; reload does not infer an installation', async t => {
  const context = await installBrowser(t)
  context.offer()
  assert.deepEqual(await context.install.requestPwaInstall(), { outcome: 'accepted' })
  assert.equal(context.install.pwaInstallState.standalone, false)
  assert.equal(context.install.pwaInstallState.installed, false)
  assert.equal(context.install.pwaInstallState.phase, 'waiting-for-install')
  const reloaded = await context.reload()
  context.offer()
  assert.equal(reloaded.pwaInstallState.installed, false, 'preference is not a current installation fact')
  assert.equal(reloaded.pwaInstallState.standalone, false)
  assert.equal(context.storage.getItem(autoSuppressedKey), null)
  assert.equal(reloaded.pwaInstallState.phase, 'ready')
  assert.equal(reloaded.pwaInstallState.installable, true)
})

for (const ua of ['Android Mobile', 'iPhone Safari']) {
  test(`${ua} needs an event with a callable native prompt`, async t => {
    const { install, fire } = await installBrowser(t, { ua })
    assert.equal(install.pwaInstallState.installable, false)
    fire('beforeinstallprompt', { preventDefault() {} })
    assert.equal(install.pwaInstallState.installable, false, 'event must have a callable prompt')
  })
}

test('appinstalled persists promotion preference without forging the current display mode', async t => {
  const context = await installBrowser(t)
  context.offer()
  context.fire('appinstalled')
  assert.equal(context.install.pwaInstallState.installed, true)
  assert.equal(context.install.pwaInstallState.standalone, false)
  assert.equal(context.install.pwaInstallState.installable, false)
  assert.equal(context.storage.getItem(autoSuppressedKey), '1')
  const reloaded = await context.reload()
  context.offer()
  assert.equal(reloaded.pwaInstallState.installable, true)
  assert.equal(reloaded.pwaInstallState.installed, false)
})

test('standalone initialization and display-mode changes save the preference', async t => {
  const context = await installBrowser(t, { standalone: true })
  const { install, browser, storage } = context
  assert.equal(install.pwaInstallState.standalone, true)
  assert.equal(storage.getItem(autoSuppressedKey), '1')
  browser.matchMedia('(display-mode: standalone)').setMatches(false)
  assert.equal(install.pwaInstallState.standalone, false)
  storage.removeItem(autoSuppressedKey)
  browser.matchMedia('(display-mode: standalone)').setMatches(true)
  assert.equal(storage.getItem(autoSuppressedKey), '1')
})

test('iOS navigator.standalone also saves the preference', async t => {
  const context = await installBrowser(t, { ua: 'iPhone Safari' })
  context.browser.navigator.standalone = true
  const install = await context.reload()
  assert.equal(install.pwaInstallState.standalone, true)
  assert.equal(context.storage.getItem(autoSuppressedKey), '1')
})

test('stored suppression leaves a new event available for manual reinstallation', async t => {
  const storage = createStorage()
  storage.setItem('yuanhub:pwa-install-auto-suppressed:v1', '1')
  storage.setItem('unrelated:user-data', 'keep')
  const { install, offer } = await installBrowser(t, { storage })
  assert.equal(install.pwaInstallState.installed, false)
  assert.equal(install.pwaInstallState.standalone, false)
  let calls = 0
  offer('accepted', async () => { calls += 1 })
  assert.equal(install.pwaInstallState.installable, true)
  assert.equal((await install.requestPwaInstall()).outcome, 'accepted')
  assert.equal(calls, 1)
  assert.equal(storage.getItem('unrelated:user-data'), 'keep')
})

test('native cancellation survives reload in the same session, but not a new session', async t => {
  const context = await installBrowser(t)
  context.offer('dismissed')
  await context.install.requestPwaInstall()
  assert.equal(context.storage.getItem(autoSuppressedKey), null)
  assert.equal(context.session.getItem(sessionCancelledKey), '1')
  const reloaded = await context.reload()
  context.offer()
  assert.equal(reloaded.pwaInstallState.installable, true)
  assert.equal(context.session.getItem(sessionCancelledKey), '1')
  globalThis.sessionStorage = createStorage()
  await context.reload()
  assert.equal(sessionStorage.getItem(sessionCancelledKey), null)
})

for (const outcome of ['failed', 'unavailable']) {
  test(`${outcome} reports a distinct manual-install state without claiming installation`, async t => {
    const { install, offer, storage } = await installBrowser(t)
    if (outcome === 'failed') offer('dismissed', async () => { throw new Error('shortcut permission denied') })
    assert.equal((await install.requestPwaInstall()).outcome, outcome)
    assert.equal(install.pwaInstallState.phase, outcome === 'failed' ? 'failed' : 'manual')
    assert.equal(install.pwaInstallState.installed, false)
    assert.equal(storage.getItem(autoSuppressedKey), null)
  })
}

for (const failure of ['object', 'read', 'write']) {
  test(`storage ${failure} failure does not block native installation`, async t => {
    const context = await installBrowser(t)
    if (failure === 'object') {
      for (const name of ['localStorage', 'sessionStorage']) Object.defineProperty(globalThis, name, {
        configurable: true, get() { throw new Error('storage unavailable') }
      })
    } else {
      for (const storage of [context.storage, context.session]) {
        const methods = failure === 'read' ? ['getItem'] : ['setItem', 'removeItem']
        for (const method of methods) storage[method] = () => { throw new Error('storage unavailable') }
      }
    }
    const install = await context.reload()
    context.offer('dismissed')
    assert.equal((await install.requestPwaInstall()).outcome, 'dismissed')
    context.offer('accepted')
    assert.equal((await install.requestPwaInstall()).outcome, 'accepted')
    assert.equal(install.pwaInstallState.standalone, false)
    context.fire('appinstalled')
    assert.equal(install.pwaInstallState.installed, true)
    assert.equal(install.pwaInstallState.standalone, false)
  })
}

test('appinstalled before userChoice settles is not overwritten by late cancellation', async t => {
  const { install, fire, session } = await installBrowser(t)
  let choose
  fire('beforeinstallprompt', { prompt: async () => {}, userChoice: new Promise(resolve => { choose = resolve }) })
  const pending = install.requestPwaInstall()
  fire('appinstalled')
  choose({ outcome: 'dismissed' })
  await pending
  assert.equal(session.getItem(sessionCancelledKey), null)
  assert.equal(install.pwaInstallState.installed, true)
  assert.equal(install.pwaInstallState.phase, 'installed')
})

test('dismissed remains retryable with a fresh native event; only failed requests need troubleshooting', async t => {
  const { install, offer } = await installBrowser(t)
  offer('dismissed')
  await install.requestPwaInstall()
  assert.equal(install.pwaInstallState.phase, 'dismissed')
  offer('accepted', () => { throw new Error('native failure') })
  await install.requestPwaInstall()
  assert.equal(install.pwaInstallState.phase, 'failed')
  offer('accepted')
  await install.requestPwaInstall()
  assert.equal(install.pwaInstallState.phase, 'waiting-for-install')
  assert.equal(install.pwaInstallState.installed, false)
})

test('manual browser guidance chooses real iOS/Chrome/Firefox branches and does not invent unknown menus', async t => {
  const { install } = await installBrowser(t)
  assert.match(install.getPwaInstallGuidance({ userAgent: 'iPhone Safari' }), /Safari.*分享.*添加到主屏幕/)
  assert.match(install.getPwaInstallGuidance({ userAgent: 'iPhone CriOS Safari' }), /请在 Safari/)
  assert.match(install.getPwaInstallGuidance({ userAgent: 'Android Chrome Mobile' }), /Chrome/)
  assert.match(install.getPwaInstallGuidance({ userAgent: 'Android Firefox Mobile' }), /Firefox/)
  assert.match(install.getPwaInstallGuidance({ userAgent: 'Unknown Browser' }), /尚未识别/)
})

test('a fresh native event during a pending request is preserved for a real retry', async t => {
  const { install, offer } = await installBrowser(t)
  let resolvePrompt
  offer('dismissed', () => new Promise(resolve => { resolvePrompt = resolve }))
  const pending = install.requestPwaInstall()
  let retries = 0
  offer('accepted', async () => { retries++ })
  resolvePrompt()
  await pending
  assert.equal(install.pwaInstallState.installable, true)
  assert.equal((await install.requestPwaInstall()).outcome, 'accepted')
  assert.equal(retries, 1)
  assert.equal(install.pwaInstallState.installed, false)
})
